use std::collections::HashMap;

use crate::ast::{Expression, ExpressionKind, Statement, StatementKind, VectorBounds};

/// A statically known array index outside its declared bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantIndexViolation {
    pub name: String,
    pub index: i64,
    pub lower_bound: i64,
    pub upper_bound: i64,
    pub line: usize,
    pub column: usize,
}

fn integer(expression: &Expression) -> Option<i64> {
    match &expression.kind {
        ExpressionKind::Integer(value) => Some(*value),
        ExpressionKind::Unary { operator, operand } if operator == "-" => {
            integer(operand)?.checked_neg()
        }
        _ => None,
    }
}

fn expression(
    item: &Expression,
    bounds: &HashMap<&str, Option<VectorBounds>>,
    result: &mut Vec<ConstantIndexViolation>,
) {
    match &item.kind {
        ExpressionKind::Index { name, index } => {
            if let (Some(Some(bound)), Some(value)) = (bounds.get(name.as_str()), integer(index))
                && !(bound.lower..=bound.upper).contains(&value)
            {
                result.push(ConstantIndexViolation {
                    name: name.clone(),
                    index: value,
                    lower_bound: bound.lower,
                    upper_bound: bound.upper,
                    line: item.line,
                    column: item.column,
                });
            }
            expression(index, bounds, result);
        }
        ExpressionKind::Unary { operand, .. } => expression(operand, bounds, result),
        ExpressionKind::Binary { left, right, .. } => {
            expression(left, bounds, result);
            expression(right, bounds, result);
        }
        _ => {}
    }
}

fn statements(
    items: &[Statement],
    bounds: &HashMap<&str, Option<VectorBounds>>,
    result: &mut Vec<ConstantIndexViolation>,
) {
    for item in items {
        match &item.kind {
            StatementKind::Write(values) => {
                for value in values {
                    expression(value, bounds, result);
                }
            }
            StatementKind::Read(target) => expression(target, bounds, result),
            StatementKind::Assign { target, value } => {
                expression(target, bounds, result);
                expression(value, bounds, result);
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                expression(condition, bounds, result);
                statements(then_branch, bounds, result);
                statements(else_branch, bounds, result);
            }
            StatementKind::While { condition, body }
            | StatementKind::Repeat { condition, body } => {
                expression(condition, bounds, result);
                statements(body, bounds, result);
            }
            StatementKind::For {
                start,
                end,
                step,
                body,
                ..
            } => {
                expression(start, bounds, result);
                expression(end, bounds, result);
                expression(step, bounds, result);
                statements(body, bounds, result);
            }
            StatementKind::CallModule(_) => {}
        }
    }
}

/// Reports only literal integer accesses to unambiguously declared vectors.
/// Invalid source and dynamic indices do not produce speculative findings.
pub fn constant_index_violations(source: &str) -> Vec<ConstantIndexViolation> {
    let Ok(program) = crate::parse(source) else {
        return Vec::new();
    };
    let mut bounds = HashMap::new();
    for variable in &program.variables {
        bounds
            .entry(variable.name.as_str())
            .and_modify(|bound| *bound = None)
            .or_insert(variable.vector);
    }
    let mut result = Vec::new();
    statements(&program.statements, &bounds, &mut result);
    for module in &program.modules {
        statements(&module.statements, &bounds, &mut result);
    }
    result.sort_by_key(|item| (item.line, item.column));
    result
}
