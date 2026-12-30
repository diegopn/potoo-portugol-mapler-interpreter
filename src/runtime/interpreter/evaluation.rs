use super::*;
use crate::Diagnostic;
use crate::ast::{Expression, ExpressionKind};
use std::cmp::Ordering;

impl<'a> Interpreter<'a> {
    pub(super) fn expression(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Integer(value) => Ok(Value::Integer(*value)),
            ExpressionKind::Real(value) => Ok(Value::Real(*value)),
            ExpressionKind::String(value) => Ok(Value::Chain(value.clone())),
            ExpressionKind::Logical(value) => Ok(Value::Logical(*value)),
            ExpressionKind::Identifier(name) => self.read_value(name, None, expression),
            ExpressionKind::Index { name, index } => {
                let value = self.expression(index)?;
                let index = self.integer(value, expression)?;
                self.read_value(name, Some(index), expression)
            }
            ExpressionKind::Unary { operator, operand } => {
                let value = self.expression(operand)?;
                match (operator.as_str(), value) {
                    ("-", Value::Integer(value)) => {
                        value.checked_neg().map(Value::Integer).ok_or_else(|| {
                            runtime_error(expression.line, expression.column, "estouro de inteiro")
                        })
                    }
                    ("-", Value::Real(value)) => self.finite_real(-value, expression),
                    ("nao", Value::Logical(value)) => Ok(Value::Logical(!value)),
                    ("-", _) => Err(runtime_error(
                        expression.line,
                        expression.column,
                        "o sinal '-' exige um número",
                    )),
                    _ => Err(runtime_error(
                        expression.line,
                        expression.column,
                        "'nao' exige um valor lógico",
                    )),
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.expression(left)?;
                if operator == "e" && left == Value::Logical(false) {
                    return Ok(Value::Logical(false));
                }
                if operator == "ou" && left == Value::Logical(true) {
                    return Ok(Value::Logical(true));
                }
                let right = self.expression(right)?;
                self.binary(left, operator, right, expression)
            }
        }
    }

    fn binary(
        &self,
        left: Value,
        operator: &str,
        right: Value,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        let error = || {
            runtime_error(
                expression.line,
                expression.column,
                "tipos incompatíveis na operação",
            )
        };
        match (operator, left, right) {
            ("+", Value::Integer(left), Value::Integer(right)) => {
                left.checked_add(right).map(Value::Integer).ok_or_else(|| {
                    runtime_error(expression.line, expression.column, "estouro de inteiro")
                })
            }
            ("-", Value::Integer(left), Value::Integer(right)) => {
                left.checked_sub(right).map(Value::Integer).ok_or_else(|| {
                    runtime_error(expression.line, expression.column, "estouro de inteiro")
                })
            }
            ("*", Value::Integer(left), Value::Integer(right)) => {
                left.checked_mul(right).map(Value::Integer).ok_or_else(|| {
                    runtime_error(expression.line, expression.column, "estouro de inteiro")
                })
            }
            ("/", Value::Integer(_), Value::Integer(0)) => Err(runtime_error(
                expression.line,
                expression.column,
                "divisão por zero",
            )),
            ("/", Value::Integer(left), Value::Integer(right)) => {
                left.checked_div(right).map(Value::Integer).ok_or_else(|| {
                    runtime_error(expression.line, expression.column, "estouro de inteiro")
                })
            }
            (operator @ ("+" | "-" | "*" | "/"), left, right) => {
                let (Some(left), Some(right)) = (as_real(left), as_real(right)) else {
                    return Err(error());
                };
                if operator == "/" && right == 0.0 {
                    return Err(runtime_error(
                        expression.line,
                        expression.column,
                        "divisão por zero",
                    ));
                }
                let value = match operator {
                    "+" => left + right,
                    "-" => left - right,
                    "*" => left * right,
                    "/" => left / right,
                    _ => unreachable!(),
                };
                if value.is_finite() {
                    Ok(Value::Real(value))
                } else {
                    Err(runtime_error(
                        expression.line,
                        expression.column,
                        "resultado real fora do intervalo permitido",
                    ))
                }
            }
            ("e", Value::Logical(left), Value::Logical(right)) => Ok(Value::Logical(left && right)),
            ("ou", Value::Logical(left), Value::Logical(right)) => {
                Ok(Value::Logical(left || right))
            }
            (operator @ ("=" | "<>"), Value::Logical(left), Value::Logical(right)) => {
                Ok(Value::Logical((left == right) == (operator == "=")))
            }
            (operator @ ("=" | "<>"), Value::Character(left), Value::Character(right)) => {
                Ok(Value::Logical((left == right) == (operator == "=")))
            }
            (operator @ ("=" | "<>"), Value::Character(character), Value::Chain(text))
            | (operator @ ("=" | "<>"), Value::Chain(text), Value::Character(character)) => {
                let mut characters = text.chars();
                let Some(other) = characters.next() else {
                    return Err(error());
                };
                if characters.next().is_some() {
                    return Err(error());
                }
                Ok(Value::Logical((character == other) == (operator == "=")))
            }
            (operator @ ("=" | "<>"), Value::Chain(left), Value::Chain(right)) => {
                Ok(Value::Logical((left == right) == (operator == "=")))
            }
            (operator @ ("=" | "<>"), left, right) => {
                let ordering = compare_numeric(&left, &right).ok_or_else(error)?;
                Ok(Value::Logical(
                    (ordering == Ordering::Equal) == (operator == "="),
                ))
            }
            ("<" | "<=" | ">" | ">=", left, right) => {
                let ordering = compare_numeric(&left, &right).ok_or_else(error)?;
                Ok(Value::Logical(match operator {
                    "<" => ordering == Ordering::Less,
                    "<=" => ordering != Ordering::Greater,
                    ">" => ordering == Ordering::Greater,
                    ">=" => ordering != Ordering::Less,
                    _ => unreachable!(),
                }))
            }
            _ => Err(error()),
        }
    }

    fn finite_real(&self, value: f64, expression: &Expression) -> Result<Value, Diagnostic> {
        if value.is_finite() {
            Ok(Value::Real(value))
        } else {
            Err(runtime_error(
                expression.line,
                expression.column,
                "resultado real fora do intervalo permitido",
            ))
        }
    }
}
