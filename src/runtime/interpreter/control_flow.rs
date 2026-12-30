use super::*;
use crate::ast::{Expression, Statement};

impl<'a> Interpreter<'a> {
    pub(super) fn if_statement(
        &mut self,
        condition: &Expression,
        then_branch: &[Statement],
        else_branch: &[Statement],
    ) -> Result<Flow, Diagnostic> {
        match self.logical_condition(condition)? {
            true => self.statements(then_branch),
            false => self.statements(else_branch),
        }
    }

    pub(super) fn while_statement(
        &mut self,
        condition: &Expression,
        body: &[Statement],
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let mut revisiting = false;
        loop {
            if self.loop_tick(statement, revisiting)? {
                return Ok(Flow::Stop);
            }
            revisiting = true;
            if !self.logical_condition(condition)? {
                return Ok(Flow::Normal);
            }
            if matches!(self.statements(body)?, Flow::Stop) {
                return Ok(Flow::Stop);
            }
        }
    }

    pub(super) fn repeat_statement(
        &mut self,
        condition: &Expression,
        body: &[Statement],
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let mut revisiting = false;
        loop {
            if self.loop_tick(statement, revisiting)? {
                return Ok(Flow::Stop);
            }
            revisiting = true;
            if matches!(self.statements(body)?, Flow::Stop) {
                return Ok(Flow::Stop);
            }
            // Mapler repeats while the condition after `ate` is true.
            if !self.logical_condition(condition)? {
                return Ok(Flow::Normal);
            }
        }
    }

    pub(super) fn for_statement(
        &mut self,
        variable: &str,
        start: &Expression,
        end: &Expression,
        step: &Expression,
        body: &[Statement],
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let Value::Integer(mut current) = self.expression(start)? else {
            return Err(runtime_error(
                start.line,
                start.column,
                "o início do 'para' precisa ser inteiro",
            ));
        };
        let Value::Integer(end) = self.expression(end)? else {
            return Err(runtime_error(
                end.line,
                end.column,
                "o final do 'para' precisa ser inteiro",
            ));
        };
        let Value::Integer(step) = self.expression(step)? else {
            return Err(runtime_error(
                step.line,
                step.column,
                "o passo do 'para' precisa ser inteiro",
            ));
        };
        if step == 0 || (step < 0 && current <= end) {
            return Err(runtime_error(
                statement.line,
                statement.column,
                "o passo do 'para' precisa ser positivo",
            ));
        }
        self.assign_named(variable, Value::Integer(current), statement)?;
        let mut revisiting = false;
        while current <= end {
            if self.loop_tick(statement, revisiting)? {
                return Ok(Flow::Stop);
            }
            revisiting = true;
            if matches!(self.statements(body)?, Flow::Stop) {
                return Ok(Flow::Stop);
            }
            let Some(Value::Integer(control)) = self
                .variables
                .get(variable)
                .and_then(|state| state.values.first())
                .and_then(Option::as_ref)
            else {
                return Err(runtime_error(
                    statement.line,
                    statement.column,
                    "a variável de controle do 'para' precisa ser inteira",
                ));
            };
            let Some(next) = control.checked_add(step) else {
                break;
            };
            current = next;
            if current <= end {
                self.assign_named(variable, Value::Integer(current), statement)?;
            }
        }
        Ok(Flow::Normal)
    }

    fn logical_condition(&mut self, expression: &Expression) -> Result<bool, Diagnostic> {
        match self.expression(expression)? {
            Value::Logical(value) => Ok(value),
            _ => Err(runtime_error(
                expression.line,
                expression.column,
                "a condição precisa ser lógica",
            )),
        }
    }
}
