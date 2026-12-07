use super::*;
use crate::ast::Statement;

impl<'a> Interpreter<'a> {
    pub(super) fn call_module(
        &mut self,
        name: &str,
        statement: &Statement,
    ) -> Result<Flow, Diagnostic> {
        if self.call_depth >= self.options.max_call_depth {
            return Err(runtime_error(
                statement.line,
                statement.column,
                "módulos chamados recursivamente excedem o limite de chamadas",
            ));
        }
        let body = self.modules.get(name).cloned().ok_or_else(|| {
            runtime_error(statement.line, statement.column, "módulo sem definição")
        })?;
        self.call_depth += 1;
        let result = self.statements(&body);
        self.call_depth -= 1;
        result
    }
}
