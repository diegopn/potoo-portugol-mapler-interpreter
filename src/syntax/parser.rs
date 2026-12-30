macro_rules! language_keywords {
    ($($name:ident = $word:literal),+ $(,)?) => {
        pub(crate) mod keyword {
            $(pub(crate) const $name: &str = $word;)+
        }

        /// Words used by the Mapler parser in their language contexts.
        pub const LANGUAGE_KEYWORDS: &[&str] = &[$($word),+];
    };
}

language_keywords! {
    ATE = "ate",
    CADEIA = "cadeia",
    CARACTERE = "caractere",
    DE = "de",
    E = "e",
    ENQUANTO = "enquanto",
    ENTAO = "entao",
    ESCREVER = "escrever",
    FACA = "faca",
    FALSO = "falso",
    FIM = "fim",
    INICIO = "inicio",
    INTEIRO = "inteiro",
    LER = "ler",
    LOGICO = "logico",
    MODULO = "modulo",
    NAO = "nao",
    OU = "ou",
    PARA = "para",
    PASSO = "passo",
    REAL = "real",
    REPITA = "repita",
    SE = "se",
    SENAO = "senao",
    VARIAVEIS = "variaveis",
    VERDADEIRO = "verdadeiro",
    VETOR = "vetor",
}

/// Whether this output command appends a line break.
pub fn editor_output_line_break(name: &str) -> Option<bool> {
    name.eq_ignore_ascii_case(keyword::ESCREVER).then_some(true)
}

use crate::ast::{
    Expression, ExpressionKind, Module, ModuleDeclaration, Program, Statement, StatementKind, Type,
    VariableDeclaration, VectorBounds,
};
use crate::lexer::{self, Token, TokenKind};
use crate::{Diagnostic, DiagnosticKind};

pub(crate) fn parse(
    source: &str,
    max_depth: usize,
    max_string_bytes: usize,
) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lexer::lex(source, max_string_bytes).map_err(|diagnostic| vec![diagnostic])?;
    Parser {
        tokens,
        index: 0,
        max_depth,
        expression_nesting: 0,
        expression_operations: 0,
        debug_closers: None,
    }
    .program()
    .map_err(|diagnostic| vec![diagnostic])
}

pub(crate) fn complete_debug_prefix(
    source: &str,
    max_depth: usize,
    max_string_bytes: usize,
) -> Option<String> {
    let mut parser = Parser {
        tokens: lexer::lex(source, max_string_bytes).ok()?,
        index: 0,
        max_depth,
        expression_nesting: 0,
        expression_operations: 0,
        debug_closers: Some(Vec::new()),
    };
    parser.program().ok()?;
    let closers = parser.debug_closers?;
    let completed = if closers.is_empty() {
        source.to_owned()
    } else {
        format!("{source}\n{}", closers.join("\n"))
    };
    parse(&completed, max_depth, max_string_bytes).ok()?;
    Some(completed)
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    max_depth: usize,
    expression_nesting: usize,
    expression_operations: usize,
    debug_closers: Option<Vec<&'static str>>,
}

impl Parser {
    fn program(&mut self) -> Result<Program, Diagnostic> {
        self.expect_word(keyword::VARIAVEIS)?;
        let mut variables = Vec::new();
        let mut module_declarations = Vec::new();
        while !self.at_word(keyword::INICIO) {
            if self.at_end() {
                return Err(self.error("esperado 'inicio' após as declarações"));
            }
            self.declaration(&mut variables, &mut module_declarations)?;
        }

        self.expect_word(keyword::INICIO)?;
        let statements = self.statements_until(&[keyword::FIM], 0)?;
        if self.at_end()
            && let Some(closers) = &mut self.debug_closers
        {
            closers.push("fim.");
        } else {
            self.expect_word(keyword::FIM)?;
            self.consume_symbol(".");
        }

        let mut modules = Vec::new();
        while !self.at_end() {
            let start = self.current().clone();
            self.expect_word(keyword::MODULO)?;
            let name = self.identifier()?;
            self.consume_symbol(";");
            let body = self.statements_until(&[keyword::FIM], 0)?;
            self.expect_word(keyword::FIM)?;
            self.expect_word(keyword::MODULO)?;
            self.expect_symbol(";")?;
            modules.push(Module {
                name,
                statements: body,
                line: start.line,
                column: start.column,
            });
        }

        Ok(Program {
            variables,
            module_declarations,
            statements,
            modules,
        })
    }

    fn declaration(
        &mut self,
        variables: &mut Vec<VariableDeclaration>,
        modules: &mut Vec<ModuleDeclaration>,
    ) -> Result<(), Diagnostic> {
        let start = self.current().clone();
        let mut names = vec![self.identifier()?];
        while self.consume_symbol(",") {
            names.push(self.identifier()?);
        }
        self.expect_symbol(":")?;

        if self.consume_word(keyword::MODULO) {
            self.expect_symbol(";")?;
            modules.extend(names.into_iter().map(|name| ModuleDeclaration {
                name,
                line: start.line,
                column: start.column,
            }));
            return Ok(());
        }

        let vector = if self.consume_word(keyword::VETOR) {
            self.expect_symbol("[")?;
            let lower = self.integer_constant("limite inferior do vetor")?;
            self.expect_symbol("..")?;
            let upper = self.integer_constant("limite superior do vetor")?;
            self.expect_symbol("]")?;
            self.expect_word(keyword::DE)?;
            if lower > upper {
                return Err(self.error("o limite inicial do vetor não pode superar o final"));
            }
            Some(VectorBounds { lower, upper })
        } else {
            None
        };
        let data_type = self.data_type()?;
        self.expect_symbol(";")?;
        variables.extend(names.into_iter().map(|name| VariableDeclaration {
            name,
            data_type,
            vector,
            line: start.line,
            column: start.column,
        }));
        Ok(())
    }

    fn data_type(&mut self) -> Result<Type, Diagnostic> {
        let token = self.current().clone();
        let TokenKind::Word(name) = token.kind else {
            return Err(self.error("esperado um tipo de dado"));
        };
        let data_type = match name.to_ascii_lowercase().as_str() {
            keyword::INTEIRO => Type::Integer,
            keyword::REAL => Type::Real,
            keyword::LOGICO => Type::Logical,
            keyword::CADEIA => Type::Chain,
            keyword::CARACTERE => Type::Character,
            _ => return Err(self.error("tipo de dado Mapler desconhecido")),
        };
        self.advance();
        Ok(data_type)
    }

    fn statements_until(
        &mut self,
        terminators: &[&str],
        depth: usize,
    ) -> Result<Vec<Statement>, Diagnostic> {
        if depth > self.max_depth {
            return Err(self.error("blocos aninhados excedem o limite de análise"));
        }
        let mut statements = Vec::new();
        loop {
            if terminators.iter().any(|word| self.at_word(word)) {
                return Ok(statements);
            }
            if self.at_end() {
                return if self.debug_closers.is_some() {
                    Ok(statements)
                } else {
                    Err(self.error("bloco não finalizado"))
                };
            }
            statements.push(self.statement(depth)?);
        }
    }

    fn statement(&mut self, depth: usize) -> Result<Statement, Diagnostic> {
        let start = self.current().clone();
        let kind = if self.consume_word(keyword::ESCREVER) {
            let mut values = vec![self.expression(0, depth + 1)?];
            while self.consume_symbol(",") {
                values.push(self.expression(0, depth + 1)?);
            }
            self.expect_symbol(";")?;
            StatementKind::Write(values)
        } else if self.consume_word(keyword::LER) {
            let target = self.target(depth + 1)?;
            self.expect_symbol(";")?;
            StatementKind::Read(target)
        } else if self.consume_word(keyword::SE) {
            let condition = self.expression(0, depth + 1)?;
            self.expect_word(keyword::ENTAO)?;
            let then_branch = self.statements_until(&[keyword::SENAO, keyword::FIM], depth + 1)?;
            let else_branch = if self.consume_word(keyword::SENAO) {
                self.statements_until(&[keyword::FIM], depth + 1)?
            } else {
                Vec::new()
            };
            if self.at_end()
                && let Some(closers) = &mut self.debug_closers
            {
                closers.push("fim se;");
            } else {
                self.end_block(keyword::SE)?;
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            }
        } else if self.consume_word(keyword::ENQUANTO) {
            let condition = self.expression(0, depth + 1)?;
            self.expect_word(keyword::FACA)?;
            let body = self.statements_until(&[keyword::FIM], depth + 1)?;
            self.end_block(keyword::ENQUANTO)?;
            StatementKind::While { condition, body }
        } else if self.consume_word(keyword::REPITA) {
            let body = self.statements_until(&[keyword::ATE], depth + 1)?;
            self.expect_word(keyword::ATE)?;
            let condition = self.expression(0, depth + 1)?;
            self.expect_symbol(";")?;
            StatementKind::Repeat { condition, body }
        } else if self.consume_word(keyword::PARA) {
            let variable = self.identifier()?;
            self.expect_word(keyword::DE)?;
            let start_value = self.expression(0, depth + 1)?;
            self.expect_word(keyword::ATE)?;
            let end_value = self.expression(0, depth + 1)?;
            self.expect_word(keyword::PASSO)?;
            let step = self.expression(0, depth + 1)?;
            self.expect_word(keyword::FACA)?;
            let body = self.statements_until(&[keyword::FIM], depth + 1)?;
            self.end_block(keyword::PARA)?;
            StatementKind::For {
                variable,
                start: start_value,
                end: end_value,
                step,
                body,
            }
        } else {
            self.assignment_or_module_call(depth + 1)?
        };
        Ok(Statement {
            kind,
            line: start.line,
            column: start.column,
        })
    }

    fn assignment_or_module_call(&mut self, depth: usize) -> Result<StatementKind, Diagnostic> {
        let (name, token) = self.identifier_with_token()?;
        let target = if self.consume_symbol("[") {
            let index = self.expression(0, depth + 1)?;
            self.expect_symbol("]")?;
            Expression {
                kind: ExpressionKind::Index {
                    name: name.clone(),
                    index: Box::new(index),
                },
                line: token.line,
                column: token.column,
            }
        } else {
            Expression {
                kind: ExpressionKind::Identifier(name.clone()),
                line: token.line,
                column: token.column,
            }
        };

        if self.consume_symbol(crate::ASSIGNMENT_OPERATOR) {
            let value = self.expression(0, depth + 1)?;
            self.expect_symbol(";")?;
            Ok(StatementKind::Assign { target, value })
        } else if matches!(target.kind, ExpressionKind::Identifier(_)) && self.consume_symbol(";") {
            Ok(StatementKind::CallModule(name))
        } else {
            Err(self.error("esperado '<-' ou uma chamada de módulo"))
        }
    }

    fn target(&mut self, depth: usize) -> Result<Expression, Diagnostic> {
        let (name, token) = self.identifier_with_token()?;
        if self.consume_symbol("[") {
            let index = self.expression(0, depth + 1)?;
            self.expect_symbol("]")?;
            Ok(Expression {
                kind: ExpressionKind::Index {
                    name,
                    index: Box::new(index),
                },
                line: token.line,
                column: token.column,
            })
        } else {
            Ok(Expression {
                kind: ExpressionKind::Identifier(name),
                line: token.line,
                column: token.column,
            })
        }
    }

    fn end_block(&mut self, name: &str) -> Result<(), Diagnostic> {
        self.expect_word(keyword::FIM)?;
        self.expect_word(name)?;
        self.expect_symbol(";")
    }

    fn expression(&mut self, minimum: u8, depth: usize) -> Result<Expression, Diagnostic> {
        if self.expression_nesting == 0 {
            self.expression_operations = 0;
        }
        self.expression_nesting += 1;
        let result = self.expression_inner(minimum, depth);
        self.expression_nesting -= 1;
        result
    }

    fn expression_inner(&mut self, minimum: u8, depth: usize) -> Result<Expression, Diagnostic> {
        if depth > self.max_depth.min(128) {
            return Err(self.error("expressão aninhada excede o limite de análise"));
        }
        let token = self.current().clone();
        let mut left = match token.kind.clone() {
            TokenKind::Integer(value) => {
                self.advance();
                Expression {
                    kind: ExpressionKind::Integer(value),
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Real(value) => {
                self.advance();
                Expression {
                    kind: ExpressionKind::Real(value),
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::String(value) => {
                self.advance();
                Expression {
                    kind: ExpressionKind::String(value),
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Word(word)
                if word.eq_ignore_ascii_case(keyword::VERDADEIRO)
                    || word.eq_ignore_ascii_case(keyword::FALSO) =>
            {
                self.advance();
                Expression {
                    kind: ExpressionKind::Logical(word.eq_ignore_ascii_case(keyword::VERDADEIRO)),
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Word(word) if word.eq_ignore_ascii_case(keyword::NAO) => {
                self.advance();
                let operand = self.expression(6, depth + 1)?;
                Expression {
                    kind: ExpressionKind::Unary {
                        operator: keyword::NAO.to_owned(),
                        operand: Box::new(operand),
                    },
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Symbol("-") => {
                self.advance();
                if self.current().kind == TokenKind::IntegerMinMagnitude {
                    self.advance();
                    return Ok(Expression {
                        kind: ExpressionKind::Integer(i64::MIN),
                        line: token.line,
                        column: token.column,
                    });
                }
                let operand = self.expression(6, depth + 1)?;
                Expression {
                    kind: ExpressionKind::Unary {
                        operator: "-".to_owned(),
                        operand: Box::new(operand),
                    },
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Symbol("(") => {
                self.advance();
                let expression = self.expression(0, depth + 1)?;
                self.expect_symbol(")")?;
                expression
            }
            TokenKind::Word(name) => {
                self.advance();
                if self.consume_symbol("[") {
                    let index = self.expression(0, depth + 1)?;
                    self.expect_symbol("]")?;
                    Expression {
                        kind: ExpressionKind::Index {
                            name,
                            index: Box::new(index),
                        },
                        line: token.line,
                        column: token.column,
                    }
                } else {
                    Expression {
                        kind: ExpressionKind::Identifier(name),
                        line: token.line,
                        column: token.column,
                    }
                }
            }
            _ => return Err(self.error("esperada uma expressão")),
        };

        loop {
            let Some((operator, precedence)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum {
                break;
            }
            if self.expression_operations >= self.max_depth.min(128) {
                return Err(self.error("expressão excede o limite de operações"));
            }
            self.expression_operations += 1;
            self.advance();
            if matches!(self.current().kind, TokenKind::Symbol("+" | "-")) {
                return Err(self.error("use parênteses ao aplicar sinal após um operador binário, por exemplo 3 + (-2)"));
            }
            let right = self.expression(precedence + 1, depth + 1)?;
            left = Expression {
                line: left.line,
                column: left.column,
                kind: ExpressionKind::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
            };
        }
        Ok(left)
    }

    fn binary_operator(&self) -> Option<(String, u8)> {
        let (operator, precedence) = match &self.current().kind {
            TokenKind::Word(word) if word.eq_ignore_ascii_case(keyword::OU) => (keyword::OU, 1),
            TokenKind::Word(word) if word.eq_ignore_ascii_case(keyword::E) => (keyword::E, 2),
            TokenKind::Symbol("=") => ("=", 3),
            TokenKind::Symbol("<>") => ("<>", 3),
            TokenKind::Symbol("<") => ("<", 3),
            TokenKind::Symbol("<=") => ("<=", 3),
            TokenKind::Symbol(">") => (">", 3),
            TokenKind::Symbol(">=") => (">=", 3),
            TokenKind::Symbol("+") => ("+", 4),
            TokenKind::Symbol("-") => ("-", 4),
            TokenKind::Symbol("*") => ("*", 5),
            TokenKind::Symbol("/") => ("/", 5),
            _ => return None,
        };
        Some((operator.to_owned(), precedence))
    }

    fn integer_constant(&mut self, description: &str) -> Result<i64, Diagnostic> {
        let token = self.current().clone();
        if let TokenKind::Integer(value) = token.kind {
            self.advance();
            Ok(value)
        } else {
            Err(self.error(&format!("esperado {description} inteiro")))
        }
    }

    fn identifier(&mut self) -> Result<String, Diagnostic> {
        self.identifier_with_token().map(|(name, _)| name)
    }

    fn identifier_with_token(&mut self) -> Result<(String, Token), Diagnostic> {
        let token = self.current().clone();
        if let TokenKind::Word(name) = token.kind.clone() {
            self.advance();
            Ok((name, token))
        } else {
            Err(self.error("esperado um identificador"))
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), Diagnostic> {
        if self.consume_word(word) {
            Ok(())
        } else {
            Err(self.error(&format!("esperado '{word}'")))
        }
    }

    fn expect_symbol(&mut self, symbol: &'static str) -> Result<(), Diagnostic> {
        if self.consume_symbol(symbol) {
            Ok(())
        } else {
            Err(self.error(&format!("esperado '{symbol}'")))
        }
    }

    fn consume_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume_symbol(&mut self, symbol: &'static str) -> bool {
        if matches!(self.current().kind, TokenKind::Symbol(current) if current == symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Word(current) if current.eq_ignore_ascii_case(word))
    }

    fn at_end(&self) -> bool {
        matches!(self.current().kind, TokenKind::End)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !self.at_end() {
            self.index += 1;
        }
        token
    }

    fn error(&self, message: &str) -> Diagnostic {
        let token = self.current();
        Diagnostic::new(DiagnosticKind::Syntax, message, token.line, token.column)
    }
}

/// A module call or input target, preserving the source spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub member: String,
    pub arguments: Vec<String>,
}

/// Inspects a statement with the same parser used for execution.
pub fn inspect_call(source: &str, line: usize, column: usize) -> Option<EditorCall> {
    let raw = source.lines().nth(line.checked_sub(1)?)?;
    let tokens = lexer::lex(raw, usize::MAX).ok()?;
    let index = tokens.iter().position(|token| token.column == column)?;
    let mut parser = Parser {
        tokens,
        index,
        max_depth: 64,
        expression_nesting: 0,
        expression_operations: 0,
        debug_closers: None,
    };
    let statement = parser.statement(0).ok()?;
    let byte_at = |column: usize| {
        raw.char_indices()
            .nth(column.checked_sub(1)?)
            .map(|(byte, _)| byte)
            .or_else(|| (column == raw.chars().count() + 1).then_some(raw.len()))
    };
    match statement.kind {
        StatementKind::Read(target) => {
            let start = byte_at(target.column)?;
            let semicolon = parser.tokens.get(parser.index.checked_sub(1)?)?;
            let end = byte_at(semicolon.column)?;
            Some(EditorCall {
                member: "ler".to_owned(),
                arguments: vec![raw.get(start..end)?.trim().to_owned()],
            })
        }
        StatementKind::CallModule(member) => Some(EditorCall {
            member,
            arguments: Vec::new(),
        }),
        _ => None,
    }
}

pub(crate) fn inspect_condition_line(source: &str) -> Option<(bool, usize)> {
    let tokens = lexer::lex(source, usize::MAX).ok()?;
    let mut parser = Parser {
        tokens,
        index: 0,
        max_depth: 128,
        expression_nesting: 0,
        expression_operations: 0,
        debug_closers: None,
    };
    if !parser.consume_word(keyword::SE) {
        return None;
    }
    let condition = parser.expression(0, 0).ok()?;
    if !parser.consume_word(keyword::ENTAO) {
        return None;
    }
    if let ExpressionKind::Logical(value) = condition.kind {
        Some((value, condition.column))
    } else {
        None
    }
}

/// Source-spelled expression and target for a teaching view of a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// Byte range of the first integer literal in `text`.
    pub integer_range: Option<std::ops::Range<usize>>,
}

/// Inspects the statement starting at a one-based character position. Uses
/// the execution parser for expressions and targets without executing them.
/// Incomplete headers may return a value when their expression is complete.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let raw = source.lines().nth(line.checked_sub(1)?)?;
    let byte_at = |column: usize| {
        raw.char_indices()
            .nth(column.checked_sub(1)?)
            .map(|(byte, _)| byte)
            .or_else(|| (column == raw.chars().count() + 1).then_some(raw.len()))
    };
    // A lexical error in another statement on this line must not hide the
    // selected statement. Recover only at an apparent statement boundary and
    // never inside a literal or comment.
    let mut truncated = false;
    let tokens = match lexer::lex(raw, usize::MAX) {
        Ok(tokens) => tokens,
        Err(_) => {
            let start = byte_at(column)?;
            let prefix = raw[..start].trim_end();
            if !prefix.is_empty() && !prefix.ends_with(';') {
                return None;
            }
            let regions = crate::editor_regions(raw, &|| false)?;
            if regions
                .iter()
                .any(|region| region.range.contains(&column.saturating_sub(1)))
            {
                return None;
            }
            let suffix = &raw[start..];
            let mut tokens = match lexer::lex(suffix, usize::MAX) {
                Ok(tokens) => tokens,
                Err(error) => {
                    let stop = suffix.char_indices().nth(error.column.checked_sub(1)?)?.0;
                    if stop == 0 {
                        return None;
                    }
                    truncated = true;
                    lexer::lex(&suffix[..stop], usize::MAX).ok()?
                }
            };
            for token in &mut tokens {
                token.column += column - 1;
            }
            tokens
        }
    };
    let index = tokens.iter().position(|token| token.column == column)?;
    let mut parser = Parser {
        tokens,
        index,
        max_depth: 64,
        expression_nesting: 0,
        expression_operations: 0,
        debug_closers: None,
    };
    let text_between = |start: usize, end: usize| {
        let value = raw.get(start..end)?.trim();
        (!value.is_empty()).then(|| value.to_owned())
    };
    // A comment can follow an expression without a semicolon in an
    // unfinished statement. Do not include it in the displayed text.
    let mut end = raw.len();
    if let Some(regions) = crate::editor_regions(raw, &|| false) {
        if let Some(comment) = regions
            .iter()
            .find(|region| region.kind == crate::SourceRegionKind::Comment)
        {
            end = byte_at(comment.range.start + 1)?;
        }
    }
    let position = |parser: &Parser| byte_at(parser.current().column).unwrap_or(end).min(end);
    let result = |text: Option<String>, target| {
        let integer_range = text.as_deref().and_then(first_integer);
        Some(EditorExpression {
            text,
            target,
            integer_range,
        })
    };
    if parser.consume_word(keyword::ESCREVER) {
        let start = position(&parser);
        parser.expression(0, 0).ok()?;
        while parser.consume_symbol(",") {
            parser.expression(0, 0).ok()?;
        }
        if (truncated && parser.at_end())
            || (!parser.at_end() && !matches!(parser.current().kind, TokenKind::Symbol(";")))
        {
            return None;
        }
        return result(text_between(start, position(&parser)), None);
    }
    if parser.consume_word(keyword::LER) {
        let start = position(&parser);
        parser.target(0).ok()?;
        if (truncated && parser.at_end())
            || (!parser.at_end() && !matches!(parser.current().kind, TokenKind::Symbol(";")))
        {
            return None;
        }
        return result(None, text_between(start, position(&parser)));
    }
    let marker = if parser.consume_word(keyword::SE) {
        Some(keyword::ENTAO)
    } else if parser.consume_word(keyword::ENQUANTO) {
        Some(keyword::FACA)
    } else {
        None
    };
    if let Some(marker) = marker {
        let start = position(&parser);
        parser.expression(0, 0).ok()?;
        if parser.at_end() {
            if truncated {
                return None;
            }
            if parser.tokens.get(parser.index.saturating_sub(1)).is_some_and(
                |token| matches!(&token.kind, TokenKind::Word(word) if word.eq_ignore_ascii_case(marker))
            ) {
                return None;
            }
        } else if !parser.at_word(marker) {
            return None;
        }
        return result(text_between(start, position(&parser)), None);
    }
    if parser.consume_word(keyword::PARA) {
        let start = position(&parser);
        parser.identifier().ok()?;
        parser.expect_word(keyword::DE).ok()?;
        parser.expression(0, 0).ok()?;
        parser.expect_word(keyword::ATE).ok()?;
        parser.expression(0, 0).ok()?;
        parser.expect_word(keyword::PASSO).ok()?;
        parser.expression(0, 0).ok()?;
        if (truncated && parser.at_end()) || (!parser.at_end() && !parser.at_word(keyword::FACA)) {
            return None;
        }
        return result(text_between(start, position(&parser)), None);
    }
    if parser.consume_word(keyword::ATE) {
        let start = position(&parser);
        parser.expression(0, 0).ok()?;
        if (truncated && parser.at_end())
            || (!parser.at_end() && !matches!(parser.current().kind, TokenKind::Symbol(";")))
        {
            return None;
        }
        return result(text_between(start, position(&parser)), None);
    }
    let target_start = position(&parser);
    parser.target(0).ok()?;
    let target_end = position(&parser);
    parser.expect_symbol(crate::ASSIGNMENT_OPERATOR).ok()?;
    let start = position(&parser);
    parser.expression(0, 0).ok()?;
    if (truncated && parser.at_end())
        || (!parser.at_end() && !matches!(parser.current().kind, TokenKind::Symbol(";")))
    {
        return None;
    }
    result(
        text_between(start, position(&parser)),
        text_between(target_start, target_end),
    )
}

fn first_integer(source: &str) -> Option<std::ops::Range<usize>> {
    let tokens = lexer::lex(source, usize::MAX).ok()?;
    let token = tokens
        .iter()
        .find(|token| matches!(token.kind, TokenKind::Integer(_)))?;
    let start = source.char_indices().nth(token.column.checked_sub(1)?)?.0;
    let length = source[start..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    (length != 0).then_some(start..start + length)
}
