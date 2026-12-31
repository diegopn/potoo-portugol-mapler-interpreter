use crate::{Diagnostic, DiagnosticKind};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
    Word(String),
    Integer(i64),
    IntegerMinMagnitude,
    Real(f64),
    String(String),
    Symbol(&'static str),
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
    pub start: usize,
    pub end: usize,
}

pub(crate) fn lex(source: &str, max_string_bytes: usize) -> Result<Vec<Token>, Diagnostic> {
    Lexer {
        source,
        index: 0,
        line: 1,
        column: 1,
        max_string_bytes,
        regions: None,
        cancelled: None,
    }
    .lex()
}

struct Lexer<'a> {
    source: &'a str,
    index: usize,
    line: usize,
    column: usize,
    max_string_bytes: usize,
    regions: Option<crate::editor::EditorRegions<'a>>,
    cancelled: Option<&'a dyn Fn() -> bool>,
}

pub(crate) fn editor_regions(
    source: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<crate::SourceRegion>> {
    let mut lexer = Lexer {
        source,
        index: 0,
        line: 1,
        column: 1,
        max_string_bytes: usize::MAX,
        regions: Some(crate::editor::EditorRegions::new(cancelled)),
        cancelled: None,
    };
    while lexer.peek().is_some() && !lexer.cancelled() {
        let before = lexer.index;
        if lexer.lex().is_ok() {
            break;
        }
        if lexer.index == before && lexer.peek().is_some() {
            lexer.advance();
        }
    }
    lexer.regions?.finish(source)
}

pub(crate) fn editor_tokens(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<Token>> {
    let mut lexer = Lexer {
        source,
        index: 0,
        line: 1,
        column: 1,
        max_string_bytes: usize::MAX,
        regions: None,
        cancelled: Some(cancelled),
    };
    let tokens = lexer.lex_recover(true).ok()?;
    (!cancelled()).then_some(tokens)
}

impl Lexer<'_> {
    fn cancelled(&self) -> bool {
        self.cancelled.is_some_and(|cancelled| cancelled())
            || self
                .regions
                .as_ref()
                .is_some_and(|regions| regions.cancelled())
    }

    fn record_region(&mut self, start: usize, literal: bool, closed: bool) {
        if let Some(regions) = &mut self.regions {
            regions.record(start, self.index, literal, closed);
        }
    }

    fn lex(&mut self) -> Result<Vec<Token>, Diagnostic> {
        self.lex_recover(false)
    }

    fn lex_recover(&mut self, recover: bool) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        while let Some(character) = self.peek() {
            if self.cancelled() {
                break;
            }
            if matches!(character, ' ' | '\t') {
                self.skip_horizontal_whitespace();
                continue;
            }
            if character.is_whitespace() {
                self.advance();
                continue;
            }
            if character == '/' && self.peek_next() == Some('/') {
                let start = self.index;
                while !matches!(self.peek(), None | Some('\n')) && !self.cancelled() {
                    self.advance();
                }
                self.record_region(start, false, false);
                continue;
            }

            let line = self.line;
            let column = self.column;
            let start = self.index;
            let kind = if character.is_alphabetic() || character == '_' {
                Ok(self.word())
            } else if character.is_ascii_digit() {
                self.number(line, column)
            } else if character == '"' {
                let result = self.string(line, column);
                self.record_region(start, true, result.is_ok());
                result
            } else {
                self.symbol(line, column)
            };
            let kind = match kind {
                Ok(kind) => kind,
                Err(_) if recover => continue,
                Err(error) => return Err(error),
            };
            if self.regions.is_none()
                && (self.cancelled.is_none()
                    || matches!(
                        &kind,
                        TokenKind::Word(_)
                            | TokenKind::Integer(_)
                            | TokenKind::IntegerMinMagnitude
                            | TokenKind::Real(_)
                    ))
            {
                tokens.push(Token {
                    kind,
                    line,
                    column,
                    start,
                    end: self.index,
                });
            }
        }
        if self.regions.is_none() && self.cancelled.is_none() {
            tokens.push(Token {
                kind: TokenKind::End,
                line: self.line,
                column: self.column,
                start: self.index,
                end: self.index,
            });
        }
        Ok(tokens)
    }

    fn word(&mut self) -> TokenKind {
        let start = self.index;
        while !self.cancelled()
            && self
                .peek()
                .is_some_and(|character| character.is_alphanumeric() || character == '_')
        {
            self.advance();
        }
        // Editor scans use source ranges instead of owned words.
        TokenKind::Word(if self.regions.is_some() || self.cancelled.is_some() {
            String::new()
        } else {
            self.source[start..self.index].to_owned()
        })
    }

    fn number(&mut self, line: usize, column: usize) -> Result<TokenKind, Diagnostic> {
        let start = self.index;
        while !self.cancelled()
            && self
                .peek()
                .is_some_and(|character| character.is_ascii_digit())
        {
            self.advance();
        }
        let real = self.peek() == Some('.')
            && self
                .peek_next()
                .is_some_and(|character| character.is_ascii_digit());
        if real {
            self.advance();
            while !self.cancelled()
                && self
                    .peek()
                    .is_some_and(|character| character.is_ascii_digit())
            {
                self.advance();
            }
        }
        let text = &self.source[start..self.index];
        if real {
            let value = text.parse::<f64>().map_err(|_| {
                Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "literal real inválido",
                    line,
                    column,
                )
            })?;
            if !value.is_finite() {
                return Err(Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "literal real fora do intervalo permitido",
                    line,
                    column,
                ));
            }
            Ok(TokenKind::Real(value))
        } else {
            if text == "9223372036854775808" {
                return Ok(TokenKind::IntegerMinMagnitude);
            }
            text.parse::<i64>().map(TokenKind::Integer).map_err(|_| {
                Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "literal inteiro fora do intervalo permitido",
                    line,
                    column,
                )
            })
        }
    }

    fn string(&mut self, line: usize, column: usize) -> Result<TokenKind, Diagnostic> {
        self.advance();
        let mut value = String::new();
        loop {
            if self.cancelled() {
                return Err(Diagnostic::new(
                    DiagnosticKind::Lexical,
                    "análise cancelada",
                    line,
                    column,
                ));
            }
            match self.peek() {
                Some('"') => {
                    self.advance();
                    return Ok(TokenKind::String(value));
                }
                Some('\n' | '\r') | None => {
                    return Err(Diagnostic::new(
                        DiagnosticKind::Lexical,
                        "texto sem aspas de fechamento",
                        line,
                        column,
                    ));
                }
                Some(character) => {
                    if value
                        .len()
                        .checked_add(character.len_utf8())
                        .is_none_or(|length| length > self.max_string_bytes)
                    {
                        return Err(Diagnostic::new(
                            DiagnosticKind::Lexical,
                            "texto excede o limite permitido",
                            line,
                            column,
                        ));
                    }
                    self.advance();
                    if self.regions.is_none() && self.cancelled.is_none() {
                        value.push(character);
                    }
                }
            }
        }
    }

    fn symbol(&mut self, line: usize, column: usize) -> Result<TokenKind, Diagnostic> {
        let first = self.advance().unwrap_or_default();
        let second = self.peek();
        let token = match (first, second) {
            ('<', Some('-')) => {
                self.advance();
                "<-"
            }
            ('<', Some('>')) => {
                self.advance();
                "<>"
            }
            ('<', Some('=')) => {
                self.advance();
                "<="
            }
            ('>', Some('=')) | ('=', Some('>')) => {
                self.advance();
                ">="
            }
            ('.', Some('.')) => {
                self.advance();
                ".."
            }
            ('+', _) => "+",
            ('-', _) => "-",
            ('*', _) => "*",
            ('/', _) => "/",
            ('=', _) => "=",
            ('<', _) => "<",
            ('>', _) => ">",
            ('(', _) => "(",
            (')', _) => ")",
            ('[', _) => "[",
            (']', _) => "]",
            (',', _) => ",",
            (':', _) => ":",
            (';', _) => ";",
            ('.', _) => ".",
            _ => {
                return Err(Diagnostic::new(
                    DiagnosticKind::Lexical,
                    format!("símbolo inesperado '{first}'"),
                    line,
                    column,
                ));
            }
        };
        Ok(TokenKind::Symbol(token))
    }

    fn skip_horizontal_whitespace(&mut self) {
        let remaining = &self.source[self.index..];
        let skipped = remaining
            .bytes()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();
        self.index += skipped;
        self.column += skipped;
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.index..)?.chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        self.source.get(self.index..)?.chars().nth(1)
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.index += character.len_utf8();
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(character)
    }
}

#[cfg(test)]
mod tests {
    use super::lex;

    #[test]
    fn unicode_source_columns_count_characters() {
        let tokens = lex("ação 42", 32).expect("the source should tokenize");

        assert_eq!(tokens[0].column, 1);
        assert_eq!(tokens[1].column, 6);
        assert_eq!(tokens.last().expect("EOF token should exist").column, 8);
    }
}
