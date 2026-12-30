use crate::ast::{
    Expression, ExpressionKind, Program, Statement, StatementKind, Type, VariableDeclaration,
};
use crate::parser::keyword;
use crate::{Diagnostic, inspect_call, parse, statement_range};

/// A construct identified by the native parser for source presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

/// An inclusive array dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDimension {
    pub lower_bound: Option<i64>,
    pub upper_bound: Option<i64>,
}

/// A declaration or parameter in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSymbol {
    pub name: String,
    pub type_name: String,
    pub is_constant: bool,
    pub by_reference: bool,
    pub dimensions: Vec<EditorDimension>,
    pub initializer: Option<String>,
}

/// A call or input target and its original arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLineCall {
    pub receiver: Option<String>,
    pub member: String,
    pub arguments: Vec<String>,
    pub library: Option<String>,
}

/// Native syntax facts for a physical source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLine {
    pub line: usize,
    pub column: usize,
    pub construct: EditorConstruct,
    pub name: Option<String>,
    pub return_type: Option<String>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorLineCall>,
}

/// Recovered source inspection. An incomplete result retains the diagnostics
/// found before recovery stalled or reached its limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorAnalysis {
    pub line: Option<EditorLine>,
    pub diagnostics: Vec<Diagnostic>,
    pub complete: bool,
}

const MAX_RECOVERY_MASKS: usize = 64;

/// Inspect a line, recovering from unrelated malformed statements using the
/// same parser and statement boundaries as execution. Returns None on cancellation.
pub fn editor_analysis(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<EditorAnalysis> {
    if cancelled() {
        return None;
    }
    if line == 0 || line > source.split('\n').count() {
        return Some(EditorAnalysis {
            line: None,
            diagnostics: Vec::new(),
            complete: true,
        });
    }
    let mut candidate = std::borrow::Cow::Borrowed(source);
    let mut diagnostics = Vec::new();
    let mut masks = 0;
    loop {
        if cancelled() {
            return None;
        }
        match parse(&candidate) {
            Ok(program) => {
                let analysis = if diagnostics
                    .iter()
                    .any(|diagnostic: &Diagnostic| diagnostic.line == line)
                {
                    None
                } else {
                    program_line(&program, line, source)
                };
                return (!cancelled()).then_some(EditorAnalysis {
                    line: analysis,
                    diagnostics,
                    complete: true,
                });
            }
            Err(errors) => {
                let Some(diagnostic) = errors.into_iter().next() else {
                    return Some(EditorAnalysis {
                        line: None,
                        diagnostics,
                        complete: false,
                    });
                };
                let position = (diagnostic.line, diagnostic.column);
                diagnostics.push(diagnostic);
                if masks == MAX_RECOVERY_MASKS {
                    return Some(EditorAnalysis {
                        line: None,
                        diagnostics,
                        complete: false,
                    });
                }
                let Some(range) = statement_range(&candidate, position.0, position.1) else {
                    return Some(EditorAnalysis {
                        line: None,
                        diagnostics,
                        complete: false,
                    });
                };
                let mut masked = String::with_capacity(candidate.len());
                for (offset, character) in candidate.char_indices() {
                    if range.contains(&offset) && !matches!(character, '\n' | '\r' | '\t') {
                        masked.push(' ');
                    } else {
                        masked.push(character);
                    }
                }
                if masked == candidate.as_ref() {
                    return Some(EditorAnalysis {
                        line: None,
                        diagnostics,
                        complete: false,
                    });
                }
                candidate = std::borrow::Cow::Owned(masked);
                masks += 1;
            }
        }
    }
}

fn program_line(program: &Program, line: usize, source: &str) -> Option<EditorLine> {
    if let Some(variable) = program
        .variables
        .iter()
        .find(|variable| variable.line == line)
    {
        return Some(EditorLine {
            line,
            column: variable.column,
            construct: EditorConstruct::VariableDeclaration,
            name: None,
            return_type: None,
            parameters: Vec::new(),
            variables: program
                .variables
                .iter()
                .filter(|variable| variable.line == line)
                .map(symbol)
                .collect(),
            call: None,
        });
    }
    if let Some(module) = program.modules.iter().find(|module| module.line == line) {
        return Some(EditorLine {
            line,
            column: module.column,
            construct: EditorConstruct::Procedure,
            name: Some(module.name.clone()),
            return_type: None,
            parameters: Vec::new(),
            variables: Vec::new(),
            call: None,
        });
    }
    for module in &program.modules {
        if let Some(analysis) = statement_line(&module.statements, line, source) {
            return Some(analysis);
        }
    }
    statement_line(&program.statements, line, source)
}

fn statement_line(statements: &[Statement], line: usize, source: &str) -> Option<EditorLine> {
    for statement in statements {
        if statement.line == line {
            let (construct, name) = match &statement.kind {
                StatementKind::Write(_) => {
                    (EditorConstruct::Output, Some(keyword::ESCREVER.to_owned()))
                }
                StatementKind::Read(_) => (EditorConstruct::Input, Some(keyword::LER.to_owned())),
                StatementKind::Assign { target, .. } => {
                    (EditorConstruct::Assignment, expression_name(target))
                }
                StatementKind::If { .. } => {
                    (EditorConstruct::Decision, Some(keyword::SE.to_owned()))
                }
                StatementKind::While { .. } => {
                    (EditorConstruct::Loop, Some(keyword::ENQUANTO.to_owned()))
                }
                StatementKind::Repeat { .. } => {
                    (EditorConstruct::Loop, Some(keyword::REPITA.to_owned()))
                }
                StatementKind::For { .. } => {
                    (EditorConstruct::Loop, Some(keyword::PARA.to_owned()))
                }
                StatementKind::CallModule(name) => (EditorConstruct::Call, Some(name.clone())),
            };
            let call = if matches!(construct, EditorConstruct::Call | EditorConstruct::Input) {
                inspect_call(source, line, statement.column)
                    .map(|call| EditorLineCall {
                        receiver: None,
                        member: call.member,
                        arguments: call.arguments,
                        library: None,
                    })
                    .or_else(|| {
                        if construct == EditorConstruct::Call {
                            name.clone().map(|member| EditorLineCall {
                                receiver: None,
                                member,
                                arguments: Vec::new(),
                                library: None,
                            })
                        } else {
                            None
                        }
                    })
            } else {
                None
            };
            return Some(EditorLine {
                line,
                column: statement.column,
                construct,
                name,
                return_type: None,
                parameters: Vec::new(),
                variables: Vec::new(),
                call,
            });
        }
        let nested = match &statement.kind {
            StatementKind::If {
                then_branch,
                else_branch,
                ..
            } => statement_line(then_branch, line, source)
                .or_else(|| statement_line(else_branch, line, source)),
            StatementKind::While { body, .. }
            | StatementKind::Repeat { body, .. }
            | StatementKind::For { body, .. } => statement_line(body, line, source),
            _ => None,
        };
        if nested.is_some() {
            return nested;
        }
    }
    None
}

fn expression_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Identifier(name) | ExpressionKind::Index { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn symbol(variable: &VariableDeclaration) -> EditorSymbol {
    let type_name = match variable.data_type {
        Type::Integer => keyword::INTEIRO,
        Type::Real => keyword::REAL,
        Type::Logical => keyword::LOGICO,
        Type::Chain => keyword::CADEIA,
        Type::Character => keyword::CARACTERE,
    }
    .to_owned();
    EditorSymbol {
        name: variable.name.clone(),
        type_name,
        is_constant: false,
        by_reference: false,
        dimensions: variable
            .vector
            .map(|bounds| {
                vec![EditorDimension {
                    lower_bound: Some(bounds.lower),
                    upper_bound: Some(bounds.upper),
                }]
            })
            .unwrap_or_default(),
        initializer: None,
    }
}
