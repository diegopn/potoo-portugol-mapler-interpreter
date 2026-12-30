use super::*;
use crate::ast::Statement;
use crate::{ControlAction, ExecutionEvent, PauseReason, SourceLocation, VariableSnapshot};

impl<'a> Interpreter<'a> {
    pub(super) fn before_statement(&mut self, statement: &Statement) -> Result<bool, Diagnostic> {
        if self.stopped {
            return Ok(true);
        }
        self.tick(statement.line, statement.column)?;
        if self.io.should_stop() {
            self.stopped = true;
            return Ok(true);
        }
        self.debug_statement(statement)
    }

    fn debug_statement(&mut self, statement: &Statement) -> Result<bool, Diagnostic> {
        if self.debugging || self.step_next {
            let pause_reason = Some(if self.step_next {
                PauseReason::Step
            } else {
                PauseReason::Debug
            });
            let event = ExecutionEvent {
                location: SourceLocation {
                    line: statement.line,
                    column: statement.column,
                },
                variables: self.variable_snapshots(),
                pause_reason,
            };
            match self
                .io
                .on_execution_event(&event)
                .map_err(|message| runtime_error(statement.line, statement.column, &message))?
            {
                ControlAction::Continue => {
                    self.debugging = false;
                    self.step_next = false;
                }
                ControlAction::Step => {
                    self.debugging = true;
                    self.step_next = true;
                }
                ControlAction::Stop => {
                    self.stopped = true;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn loop_tick(
        &mut self,
        statement: &Statement,
        revisiting: bool,
    ) -> Result<bool, Diagnostic> {
        if self.stopped || self.io.should_stop() {
            self.stopped = true;
            return Ok(true);
        }
        self.tick(statement.line, statement.column)?;
        if revisiting {
            self.debug_statement(statement)
        } else {
            Ok(false)
        }
    }

    fn tick(&mut self, line: usize, column: usize) -> Result<(), Diagnostic> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.options.max_steps {
            return Err(runtime_error(
                line,
                column,
                "o programa excedeu o limite de execução",
            ));
        }
        Ok(())
    }

    pub(super) fn write(
        &mut self,
        text: &str,
        line: usize,
        column: usize,
    ) -> Result<(), Diagnostic> {
        self.output_bytes = self
            .output_bytes
            .checked_add(text.len())
            .ok_or_else(|| runtime_error(line, column, "a saída excedeu o limite permitido"))?;
        if self.output_bytes > self.options.max_output_bytes {
            return Err(runtime_error(
                line,
                column,
                "a saída excedeu o limite permitido",
            ));
        }
        self.io.write(text);
        Ok(())
    }

    fn variable_snapshots(&self) -> Vec<VariableSnapshot> {
        self.variables
            .values()
            .map(|state| {
                let value = match state.declaration.vector {
                    None => state.values[0]
                        .as_ref()
                        .map(|value| value.display().into_owned())
                        .unwrap_or_else(|| "<não inicializada>".to_owned()),
                    Some(bounds) => state
                        .values
                        .iter()
                        .enumerate()
                        .map(|(offset, value)| {
                            let index = bounds.lower + offset as i64;
                            format!(
                                "{index}:{}",
                                value
                                    .as_ref()
                                    .map(|value| value.display().into_owned())
                                    .unwrap_or_else(|| "<não inicializado>".to_owned())
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                VariableSnapshot {
                    name: state.declaration.name.clone(),
                    value: if state.declaration.vector.is_some() {
                        format!("[{value}]")
                    } else {
                        value
                    },
                }
            })
            .collect()
    }
}
