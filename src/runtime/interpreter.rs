use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{Program, Statement};
use crate::{Diagnostic, ExecutionOptions, RuntimeIo};

mod control_flow;
mod debugging;
mod evaluation;
mod execution;
mod io;
mod model;
mod modules;
mod support;
mod variables;

use model::{Flow, Value, VariableState};
use support::{as_real, compare_numeric, parse_input, runtime_error};
use variables::initialize_variables;

pub(crate) struct Interpreter<'a> {
    program_statements: Vec<Statement>,
    variables: HashMap<String, VariableState>,
    modules: HashMap<String, Rc<Vec<Statement>>>,
    output_line: String,
    io: &'a mut dyn RuntimeIo,
    options: ExecutionOptions,
    steps: u64,
    output_bytes: usize,
    call_depth: usize,
    debugging: bool,
    step_next: bool,
    stopped: bool,
}

impl<'a> Interpreter<'a> {
    pub(crate) fn new(
        program: Program,
        io: &'a mut dyn RuntimeIo,
        options: ExecutionOptions,
    ) -> Result<Self, Diagnostic> {
        let program_statements = program.statements;
        let variables = initialize_variables(program.variables, options.max_variable_slots)?;

        let modules = program
            .modules
            .into_iter()
            .map(|module| (module.name, Rc::new(module.statements)))
            .collect();
        Ok(Self {
            program_statements,
            variables,
            modules,
            output_line: String::new(),
            io,
            options,
            steps: 0,
            output_bytes: 0,
            call_depth: 0,
            debugging: false,
            step_next: false,
            stopped: false,
        })
    }

    pub(crate) fn execute(mut self) -> Result<(), Vec<Diagnostic>> {
        self.debugging = self.io.is_debugging();
        let statements = std::mem::take(&mut self.program_statements);
        match self.statements(&statements) {
            Ok(Flow::Normal | Flow::Stop) => Ok(()),
            Err(diagnostic) => Err(vec![diagnostic]),
        }
    }
}
