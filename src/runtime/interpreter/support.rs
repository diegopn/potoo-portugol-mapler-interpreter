use super::Value;
use crate::{DataType, Diagnostic, DiagnosticKind};
use std::cmp::Ordering;

pub(super) fn parse_input(input: &str, data_type: DataType) -> Result<Value, String> {
    match data_type {
        DataType::Integer => input
            .trim()
            .parse::<i64>()
            .map(Value::Integer)
            .map_err(|_| "esperado um valor inteiro".to_owned()),
        DataType::Real => input
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Value::Real)
            .ok_or_else(|| "esperado um valor real".to_owned()),
        DataType::Logical => match input.trim() {
            "verdadeiro" => Ok(Value::Logical(true)),
            "falso" => Ok(Value::Logical(false)),
            _ => Err("esperado 'verdadeiro' ou 'falso'".to_owned()),
        },
        DataType::Chain => Ok(Value::Chain(input.to_owned())),
        DataType::Character => {
            let mut characters = input.chars();
            let Some(character) = characters.next() else {
                return Err("esperado um único caractere".to_owned());
            };
            if characters.next().is_some() {
                Err("esperado um único caractere".to_owned())
            } else {
                Ok(Value::Character(character))
            }
        }
    }
}

pub(super) fn as_real(value: Value) -> Option<f64> {
    match value {
        Value::Integer(value) => Some(value as f64),
        Value::Real(value) => Some(value),
        _ => None,
    }
}

pub(super) fn compare_numeric(left: &Value, right: &Value) -> Option<Ordering> {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => Some(left.cmp(right)),
        (Value::Real(left), Value::Real(right)) => left.partial_cmp(right),
        (Value::Integer(left), Value::Real(right)) => Some(compare_integer_real(*left, *right)),
        (Value::Real(left), Value::Integer(right)) => {
            Some(compare_integer_real(*right, *left).reverse())
        }
        _ => None,
    }
}

fn compare_integer_real(integer: i64, real: f64) -> Ordering {
    if real < i64::MIN as f64 {
        return Ordering::Greater;
    }
    if real >= -(i64::MIN as f64) {
        return Ordering::Less;
    }
    let truncated = real as i64;
    match integer.cmp(&truncated) {
        Ordering::Equal if real > truncated as f64 => Ordering::Less,
        Ordering::Equal if real < truncated as f64 => Ordering::Greater,
        ordering => ordering,
    }
}

pub(super) fn runtime_error(line: usize, column: usize, message: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticKind::Runtime, message, line, column)
}
