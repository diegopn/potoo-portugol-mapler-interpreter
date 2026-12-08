use super::*;
use crate::ast::{Statement, StatementKind};

impl<'a> Interpreter<'a> {
    pub(super) fn statements(&mut self, statements: &[Statement]) -> Result<Flow, Diagnostic> {
        for statement in statements {
            if matches!(self.statement(statement)?, Flow::Stop) {
                return Ok(Flow::Stop);
            }
        }
        Ok(Flow::Normal)
    }

    pub(super) fn statement(&mut self, statement: &Statement) -> Result<Flow, Diagnostic> {
        if self.before_statement(statement)? {
            return Ok(Flow::Stop);
        }

        match &statement.kind {
            StatementKind::Write(expressions) => self.write_statement(expressions, statement),
            StatementKind::Read(target) => self.read_statement(target, statement),
            StatementKind::Assign { target, value } => {
                let value = self.expression(value)?;
                self.assign(target, value)?;
                Ok(Flow::Normal)
            }
            StatementKind::If {
                condition,
                then_branch,
                else_branch,
            } => self.if_statement(condition, then_branch, else_branch),
            StatementKind::While { condition, body } => {
                self.while_statement(condition, body, statement)
            }
            StatementKind::Repeat { condition, body } => {
                self.repeat_statement(condition, body, statement)
            }
            StatementKind::For {
                variable,
                start,
                end,
                step,
                body,
            } => self.for_statement(variable, start, end, step, body, statement),
            StatementKind::CallModule(name) => self.call_module(name, statement),
        }
    }
}
