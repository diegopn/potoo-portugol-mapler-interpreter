use super::*;
use crate::InputPrompt;
use crate::ast::{Expression, ExpressionKind, Statement};

impl<'a> Interpreter<'a> {
    pub(super) fn write_statement(
        &mut self,
        expressions: &[Expression],
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let mut line = std::mem::take(&mut self.output_line);
        line.clear();
        for expression in expressions {
            let value;
            let display;
            let text = match &expression.kind {
                ExpressionKind::String(text) => text.as_str(),
                _ => {
                    value = self.expression(expression)?;
                    display = value.display();
                    display.as_ref()
                }
            };
            let output_limit_error = || {
                runtime_error(
                    statement.line,
                    statement.column,
                    "a saída excedeu o limite permitido",
                )
            };
            let line_bytes = line
                .len()
                .checked_add(text.len())
                .and_then(|bytes| bytes.checked_add(1))
                .ok_or_else(output_limit_error)?;
            let output_bytes = self
                .output_bytes
                .checked_add(line_bytes)
                .ok_or_else(output_limit_error)?;
            if output_bytes > self.options.max_output_bytes {
                return Err(output_limit_error());
            }
            line.push_str(text);
        }
        line.push('\n');
        let result = self.write(&line, statement.line, statement.column);
        line.clear();
        self.output_line = line;
        result?;
        Ok(Flow::Normal)
    }

    pub(super) fn read_statement(
        &mut self,
        target: &Expression,
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let (name, data_type) = self.input_target(target)?;
        let prompt = InputPrompt {
            variable_name: name,
            data_type,
        };
        let input = self
            .io
            .read_line(&prompt)
            .map_err(|message| runtime_error(statement.line, statement.column, &message))?;
        if input.len() > self.options.max_string_bytes {
            return Err(runtime_error(
                statement.line,
                statement.column,
                "a entrada excede o limite de texto permitido",
            ));
        }
        let value = parse_input(&input, prompt.data_type)
            .map_err(|message| runtime_error(statement.line, statement.column, &message))?;
        self.assign(target, value)?;
        Ok(Flow::Normal)
    }
}
