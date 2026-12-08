use super::*;
use crate::ast::{Expression, ExpressionKind, Statement, Type, VariableDeclaration};
use crate::{DataType, Diagnostic};
use std::collections::HashMap;

pub(super) fn initialize_variables(
    declarations: Vec<VariableDeclaration>,
    max_variable_slots: usize,
) -> Result<HashMap<String, VariableState>, Diagnostic> {
    let mut variables = HashMap::new();
    let mut variable_slots = 0usize;

    for declaration in declarations {
        let length = match declaration.vector {
            Some(bounds) => usize::try_from(
                bounds
                    .upper
                    .checked_sub(bounds.lower)
                    .and_then(|length| length.checked_add(1))
                    .ok_or_else(|| {
                        runtime_error(
                            declaration.line,
                            declaration.column,
                            "tamanho do vetor fora do intervalo permitido",
                        )
                    })?,
            )
            .map_err(|_| {
                runtime_error(
                    declaration.line,
                    declaration.column,
                    "tamanho do vetor fora do intervalo permitido",
                )
            })?,
            None => 1,
        };

        variable_slots = variable_slots.checked_add(length).ok_or_else(|| {
            runtime_error(
                declaration.line,
                declaration.column,
                "o programa excede o limite de variáveis",
            )
        })?;
        if variable_slots > max_variable_slots {
            return Err(runtime_error(
                declaration.line,
                declaration.column,
                &format!(
                    "o programa excede o limite de {} posições de variável",
                    max_variable_slots
                ),
            ));
        }

        variables.insert(
            declaration.name.clone(),
            VariableState {
                declaration,
                values: vec![None; length],
            },
        );
    }

    Ok(variables)
}

impl<'a> Interpreter<'a> {
    pub(super) fn input_target(
        &mut self,
        target: &Expression,
    ) -> Result<(String, DataType), Diagnostic> {
        let name = match &target.kind {
            ExpressionKind::Identifier(name) => name.clone(),
            ExpressionKind::Index { name, index } => {
                let value = self.expression(index)?;
                let index = self.integer(value, target)?;
                let _ = self.slot_index(name, Some(index), target)?;
                name.clone()
            }
            _ => {
                return Err(runtime_error(
                    target.line,
                    target.column,
                    "esperada uma variável para leitura",
                ));
            }
        };
        let state = self
            .variables
            .get(&name)
            .ok_or_else(|| runtime_error(target.line, target.column, "variável não declarada"))?;
        if state.declaration.vector.is_some()
            && matches!(target.kind, ExpressionKind::Identifier(_))
        {
            return Err(runtime_error(
                target.line,
                target.column,
                "o vetor precisa ser acessado por um índice",
            ));
        }
        let data_type = match state.declaration.data_type {
            Type::Integer => DataType::Integer,
            Type::Real => DataType::Real,
            Type::Logical => DataType::Logical,
            Type::Chain => DataType::Chain,
            Type::Character => DataType::Character,
        };
        Ok((name, data_type))
    }

    pub(super) fn assign(&mut self, target: &Expression, value: Value) -> Result<(), Diagnostic> {
        let (name, index) = match &target.kind {
            ExpressionKind::Identifier(name) => (name.clone(), None),
            ExpressionKind::Index { name, index } => {
                let value = self.expression(index)?;
                (name.clone(), Some(self.integer(value, target)?))
            }
            _ => {
                return Err(runtime_error(
                    target.line,
                    target.column,
                    "esperada uma variável para atribuição",
                ));
            }
        };
        let slot = self.slot_index(&name, index, target)?;
        let state = self
            .variables
            .get_mut(&name)
            .ok_or_else(|| runtime_error(target.line, target.column, "variável não declarada"))?;
        let value = match (state.declaration.data_type, value) {
            (Type::Character, Value::Chain(text)) => {
                let mut characters = text.chars();
                let Some(character) = characters.next() else {
                    return Err(runtime_error(
                        target.line,
                        target.column,
                        "caractere precisa conter exatamente um caractere",
                    ));
                };
                if characters.next().is_some() {
                    return Err(runtime_error(
                        target.line,
                        target.column,
                        "caractere precisa conter exatamente um caractere",
                    ));
                }
                Value::Character(character)
            }
            (expected, value) if expected == value.data_type() => value,
            _ => {
                return Err(runtime_error(
                    target.line,
                    target.column,
                    "o valor não corresponde ao tipo da variável",
                ));
            }
        };
        state.values[slot] = Some(value);
        Ok(())
    }

    pub(super) fn assign_named(
        &mut self,
        name: &str,
        value: Value,
        statement: &Statement,
    ) -> Result<(), Diagnostic> {
        let state = self.variables.get_mut(name).ok_or_else(|| {
            runtime_error(
                statement.line,
                statement.column,
                "variável de controle não declarada",
            )
        })?;
        if state.declaration.vector.is_some() || state.declaration.data_type != value.data_type() {
            return Err(runtime_error(
                statement.line,
                statement.column,
                "a variável de controle do 'para' precisa ser inteira",
            ));
        }
        state.values[0] = Some(value);
        Ok(())
    }

    pub(super) fn read_value(
        &self,
        name: &str,
        index: Option<i64>,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        let slot = self.slot_index(name, index, expression)?;
        self.variables
            .get(name)
            .and_then(|state| state.values.get(slot))
            .and_then(Clone::clone)
            .ok_or_else(|| {
                runtime_error(
                    expression.line,
                    expression.column,
                    "variável ainda não inicializada",
                )
            })
    }

    pub(super) fn slot_index(
        &self,
        name: &str,
        index: Option<i64>,
        expression: &Expression,
    ) -> Result<usize, Diagnostic> {
        let state = self.variables.get(name).ok_or_else(|| {
            runtime_error(expression.line, expression.column, "variável não declarada")
        })?;
        match (state.declaration.vector, index) {
            (None, None) => Ok(0),
            (None, Some(_)) => Err(runtime_error(
                expression.line,
                expression.column,
                "a variável não foi declarada como vetor",
            )),
            (Some(_), None) => Err(runtime_error(
                expression.line,
                expression.column,
                "o vetor precisa ser acessado por um índice",
            )),
            (Some(bounds), Some(index)) if index < bounds.lower || index > bounds.upper => {
                Err(runtime_error(
                    expression.line,
                    expression.column,
                    "índice fora dos limites do vetor",
                ))
            }
            (Some(bounds), Some(index)) => usize::try_from(index - bounds.lower).map_err(|_| {
                runtime_error(
                    expression.line,
                    expression.column,
                    "índice de vetor inválido",
                )
            }),
        }
    }

    pub(super) fn integer(&self, value: Value, expression: &Expression) -> Result<i64, Diagnostic> {
        match value {
            Value::Integer(value) => Ok(value),
            _ => Err(runtime_error(
                expression.line,
                expression.column,
                "o índice do vetor precisa ser inteiro",
            )),
        }
    }
}
