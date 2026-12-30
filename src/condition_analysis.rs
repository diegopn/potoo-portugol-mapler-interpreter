use crate::ast::{ExpressionKind, Statement, StatementKind};

/// A decision whose condition is a boolean literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantCondition {
    pub value: bool,
    pub line: usize,
    pub column: usize,
}

fn statements(items: &[Statement], result: &mut Vec<ConstantCondition>) {
    for item in items {
        match &item.kind {
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                if let ExpressionKind::Logical(value) = condition.kind {
                    result.push(ConstantCondition {
                        value,
                        line: condition.line,
                        column: condition.column,
                    });
                }
                statements(then_branch, result);
                statements(else_branch, result);
            }
            StatementKind::While { body, .. }
            | StatementKind::Repeat { body, .. }
            | StatementKind::For { body, .. } => statements(body, result),
            _ => {}
        }
    }
}

/// Finds direct boolean conditions. In incomplete source, independently
/// parse physical IF headers with the same expression parser.
pub fn constant_conditions(source: &str) -> Vec<ConstantCondition> {
    let mut result = Vec::new();
    if let Ok(program) = crate::parse(source) {
        statements(&program.statements, &mut result);
        for module in &program.modules {
            statements(&module.statements, &mut result);
        }
    } else {
        for (index, line) in source.lines().enumerate() {
            if let Some((value, column)) = crate::parser::inspect_condition_line(line) {
                result.push(ConstantCondition {
                    value,
                    line: index + 1,
                    column,
                });
            }
        }
    }
    result.sort_by_key(|item| (item.line, item.column));
    result
}
