use std::collections::VecDeque;

use potoo_mapler_interpreter::{
    ControlAction, DiagnosticKind, ExecutionEvent, ExecutionOptions, InputPrompt, PauseReason,
    RuntimeIo, execute, execute_with_options,
};

#[derive(Default)]
struct TestIo {
    input: VecDeque<String>,
    output: String,
}

impl RuntimeIo for TestIo {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _prompt: &InputPrompt) -> Result<String, String> {
        self.input
            .pop_front()
            .ok_or_else(|| "no test input".to_owned())
    }
}

#[test]
fn executes_documented_mapler_vectors_loops_conditionals_and_modules() {
    let source = r#"
variaveis
    limite, soma, i: inteiro;
    valores: vetor [1..3] de inteiro;
    verificar: modulo;
inicio
    ler limite;
    soma <- 0;
    para i de 1 ate limite passo 1 faca
        valores[i] <- i;
        soma <- soma + valores[i];
    fim para;
    verificar;
fim.

modulo verificar;
    se soma = 6 entao
        escrever "Soma correta";
    senao
        escrever "Soma incorreta";
    fim se;
fim modulo;
"#;
    let mut io = TestIo {
        input: ["3".to_owned()].into(),
        ..TestIo::default()
    };

    execute(source, &mut io).expect("official Mapler constructs should execute");

    assert_eq!(io.output, "Soma correta\n");
}

#[test]
fn compares_chain_values_in_documented_conditionals() {
    let source = r#"
variaveis
    senha, senha_correta: cadeia;
inicio
    senha <- "12345";
    senha_correta <- "12345";
    se senha = senha_correta entao
        escrever "Senha correta!";
    senao
        escrever "Senha incorreta!";
    fim se;
fim.
"#;
    let mut io = TestIo::default();

    execute(source, &mut io).expect("Mapler compares chain values with '='");

    assert_eq!(io.output, "Senha correta!\n");
}

#[test]
fn rejects_string_literals_over_the_configured_limit() {
    let source = r#"
variaveis
    texto: cadeia;
inicio
    texto <- "ab";
fim
"#;
    let mut io = TestIo::default();
    let options = ExecutionOptions {
        max_string_bytes: 1,
        ..ExecutionOptions::default()
    };

    let errors = execute_with_options(source, &mut io, options).unwrap_err();

    assert_eq!(errors[0].kind, DiagnosticKind::Lexical);
}

#[test]
fn checks_output_limit_before_evaluating_later_values() {
    let source = r#"
variaveis
    nao_inicializada: inteiro;
inicio
    escrever "texto longo", nao_inicializada;
fim
"#;
    let mut io = TestIo::default();
    let options = ExecutionOptions {
        max_output_bytes: 1,
        ..ExecutionOptions::default()
    };

    let errors = execute_with_options(source, &mut io, options).unwrap_err();

    assert!(errors[0].message.contains("saída excedeu"));
    assert!(io.output.is_empty());
}

#[test]
fn reports_lexical_syntax_and_type_errors() {
    let mut io = TestIo::default();
    let lexical = execute("@", &mut io).unwrap_err();
    let syntax = execute("variaveis inicio escrever 1;", &mut io).unwrap_err();
    let type_error =
        execute("variaveis valor: real; inicio valor <- 2 + 2; fim", &mut io).unwrap_err();

    assert_eq!(lexical[0].kind, DiagnosticKind::Lexical);
    assert_eq!(syntax[0].kind, DiagnosticKind::Syntax);
    assert_eq!(type_error[0].kind, DiagnosticKind::Type);
}

#[test]
fn reports_vector_bounds_and_division_errors_at_runtime() {
    let mut io = TestIo::default();
    let bounds = execute(
        "variaveis valores: vetor [1..2] de inteiro; inicio escrever valores[3]; fim",
        &mut io,
    )
    .unwrap_err();
    let division = execute(
        "variaveis quociente: inteiro; inicio quociente <- 1 / 0; fim",
        &mut io,
    )
    .unwrap_err();

    assert_eq!(bounds[0].kind, DiagnosticKind::Runtime);
    assert!(bounds[0].message.contains("índice fora dos limites"));
    assert_eq!(division[0].kind, DiagnosticKind::Runtime);
    assert!(division[0].message.contains("divisão por zero"));
}

#[test]
fn executes_documented_while_and_repeat_conditions() {
    let source = r#"
variaveis
    i: inteiro;
inicio
    i <- 1;
    enquanto i <= 2 faca
        escrever i;
        i <- i + 1;
    fim enquanto;
    i <- 1;
    repita
        escrever i;
        i <- i + 1;
    ate (i <= 2);
fim
"#;
    let mut io = TestIo::default();

    execute(source, &mut io).expect("documented loop forms should execute");

    assert_eq!(io.output, "1\n2\n1\n2\n");
}

#[test]
fn enforces_step_variable_and_parse_limits() {
    let mut io = TestIo::default();
    let step = execute_with_options(
        "variaveis inicio escrever 1; fim",
        &mut io,
        ExecutionOptions {
            max_steps: 0,
            ..ExecutionOptions::default()
        },
    )
    .unwrap_err();
    let variables = execute_with_options(
        "variaveis a, b: inteiro; inicio fim",
        &mut io,
        ExecutionOptions {
            max_variable_slots: 1,
            ..ExecutionOptions::default()
        },
    )
    .unwrap_err();
    let parse_depth = execute_with_options(
        "variaveis inicio se verdadeiro entao fim se; fim",
        &mut io,
        ExecutionOptions {
            max_parse_depth: 0,
            ..ExecutionOptions::default()
        },
    )
    .unwrap_err();

    assert_eq!(step[0].kind, DiagnosticKind::Runtime);
    assert_eq!(variables[0].kind, DiagnosticKind::Runtime);
    assert_eq!(parse_depth[0].kind, DiagnosticKind::Syntax);
}

#[derive(Default)]
struct DebugIo {
    output: String,
    events: Vec<ExecutionEvent>,
    actions: VecDeque<ControlAction>,
}

impl RuntimeIo for DebugIo {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _prompt: &InputPrompt) -> Result<String, String> {
        Err("no test input".to_owned())
    }

    fn is_debugging(&self) -> bool {
        true
    }

    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        self.events.push(event.clone());
        Ok(self.actions.pop_front().unwrap_or(ControlAction::Continue))
    }
}

#[test]
fn debugger_receives_statement_snapshots_and_step_actions() {
    let source = "variaveis\n    x: inteiro;\ninicio\n    x <- 1;\n    escrever x;\nfim\n";
    let mut io = DebugIo {
        actions: [ControlAction::Step, ControlAction::Continue].into(),
        ..DebugIo::default()
    };

    execute(source, &mut io).expect("debugger actions should continue execution");

    assert_eq!(io.output, "1\n");
    assert_eq!(io.events.len(), 2);
    assert_eq!(io.events[0].location.line, 4);
    assert_eq!(io.events[0].pause_reason, Some(PauseReason::Debug));
    assert_eq!(io.events[1].location.line, 5);
    assert_eq!(io.events[1].pause_reason, Some(PauseReason::Step));
}

#[test]
fn debugger_preserves_global_values_and_locations_across_module_calls() {
    let source = "variaveis\n x: inteiro;\n i: inteiro;\n atualizar: modulo;\ninicio\n x <- 0;\n para i de 1 ate 2 passo 1 faca\n  atualizar;\n fim para;\n escrever x;\nfim.\nmodulo atualizar;\n x <- x + i;\nfim modulo;";
    let mut normal = TestIo::default();
    execute(source, &mut normal).unwrap();
    let mut debug = DebugIo {
        actions: std::iter::repeat_n(ControlAction::Step, 32).collect(),
        ..DebugIo::default()
    };
    execute(source, &mut debug).unwrap();
    assert_eq!(normal.output, "3\n");
    assert_eq!(debug.output, normal.output);
    let value = |event: &ExecutionEvent, name: &str| {
        event
            .variables
            .iter()
            .find(|variable| variable.name == name)
            .unwrap()
            .value
            .clone()
    };
    let calls: Vec<_> = debug
        .events
        .iter()
        .filter(|event| event.location.line == 13)
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        (value(calls[0], "x"), value(calls[0], "i")),
        ("0".into(), "1".into())
    );
    assert_eq!(
        (value(calls[1], "x"), value(calls[1], "i")),
        ("1".into(), "2".into())
    );
    let after = debug
        .events
        .iter()
        .find(|event| event.location.line == 10)
        .unwrap();
    assert_eq!(value(after, "x"), "3");
    assert_eq!(after.location.column, 2);
}

#[derive(Default)]
struct StopPollingIo {
    polls: usize,
    events: usize,
    debugging: bool,
}

impl RuntimeIo for StopPollingIo {
    fn write(&mut self, _: &str) {}
    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".into())
    }
    fn should_stop(&mut self) -> bool {
        self.polls += 1;
        self.polls >= 8
    }
    fn is_debugging(&self) -> bool {
        self.debugging
    }
    fn on_execution_event(&mut self, _: &ExecutionEvent) -> Result<ControlAction, String> {
        self.events += 1;
        Ok(ControlAction::Step)
    }
}

#[test]
fn stops_empty_loops_without_io_and_keeps_stepping() {
    for source in [
        "variaveis inicio enquanto verdadeiro faca fim enquanto; fim",
        "variaveis inicio repita ate (verdadeiro); fim",
        "variaveis i: inteiro; inicio para i de 1 ate 100 passo 1 faca fim para; fim",
    ] {
        for debugging in [false, true] {
            let mut io = StopPollingIo {
                debugging,
                ..StopPollingIo::default()
            };
            execute(source, &mut io).unwrap();
            assert_eq!(io.polls, 8);
            if debugging {
                assert!(io.events > 1, "loop must offer subsequent steps: {source}");
            } else {
                assert_eq!(io.events, 0);
            }
        }
    }
}

#[test]
fn debugger_can_stop_on_a_loop_revisit_without_output() {
    let mut io = DebugIo {
        actions: [
            ControlAction::Step,
            ControlAction::Step,
            ControlAction::Stop,
        ]
        .into(),
        ..DebugIo::default()
    };
    execute(
        "variaveis inicio enquanto verdadeiro faca fim enquanto; fim",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.events.len(), 3);
    assert!(
        io.events
            .iter()
            .all(|event| event.location == io.events[0].location)
    );
    assert_eq!(io.events[0].pause_reason, Some(PauseReason::Debug));
    assert_eq!(io.events[1].pause_reason, Some(PauseReason::Step));
    assert!(io.output.is_empty());
}

#[test]
fn rejects_long_flat_expressions_before_building_a_deep_tree() {
    let source = format!("variaveis inicio escrever 1{}; fim", " + 1".repeat(20_000));
    assert!(execute(&source, &mut TestIo::default()).is_err());
}

#[test]
fn integer_boundaries_are_checked() {
    let mut io = TestIo::default();
    execute(
        "variaveis inicio escrever -9223372036854775808; escrever 9223372036854775807; fim",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.output, "-9223372036854775808\n9223372036854775807\n");
    for literal in ["9223372036854775808", "-9223372036854775809"] {
        let source = format!("variaveis inicio escrever {literal}; fim");
        assert!(execute(&source, &mut TestIo::default()).is_err());
    }
}

#[test]
fn vector_bounds_require_unsigned_literals() {
    for bounds in ["-1..1", "0..-1", "-3..-1", "+1..3", "1..+3"] {
        let source = format!("variaveis v: vetor [{bounds}] de inteiro; inicio fim");
        let errors = execute(&source, &mut TestIo::default()).unwrap_err();
        assert_eq!(errors[0].kind, DiagnosticKind::Syntax, "{bounds}");
    }

    let mut io = TestIo::default();
    execute(
        "variaveis v: vetor [0..0] de inteiro; inicio v[0] <- -1; escrever v[0]; fim",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.output, "-1\n");

    let errors = execute(
        "variaveis v: vetor [1..3] de inteiro; inicio escrever v[-1]; fim",
        &mut io,
    )
    .unwrap_err();
    assert_eq!(errors[0].kind, DiagnosticKind::Runtime);
    assert!(errors[0].message.contains("índice fora dos limites"));
}

#[test]
fn integer_division_truncates_toward_zero() {
    let mut io = TestIo::default();
    execute(
        "variaveis inicio escrever 5 / 2; escrever -5 / 2; escrever -5.0 / 2.0; fim.",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.output, "2\n-2\n-2.5\n");
}

#[test]
fn descending_range_skips_the_body() {
    let mut io = TestIo::default();
    execute(
        "variaveis i: inteiro; inicio para i de 3 ate 1 passo -1 faca escrever i; fim para; escrever 9; fim.",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.output, "9\n");
}

#[test]
fn nonpositive_steps_are_rejected_when_the_range_could_execute() {
    for step in ["-1", "0"] {
        let mut io = TestIo::default();
        let source = format!(
            "variaveis i: inteiro; inicio para i de 1 ate 3 passo {step} faca escrever i; fim para; fim."
        );
        let errors = execute(&source, &mut io).unwrap_err();
        assert!(
            errors[0]
                .message
                .contains("passo do 'para' precisa ser positivo")
        );
        assert!(io.output.is_empty());
    }
}

#[test]
fn writes_literals_and_expressions_in_order_at_the_byte_limit() {
    let source = r#"variaveis x: inteiro; inicio x <- 7; escrever "ação", x + 1, "!"; fim."#;
    let mut io = TestIo::default();
    let options = ExecutionOptions {
        max_output_bytes: "ação8!\n".len(),
        ..ExecutionOptions::default()
    };
    execute_with_options(source, &mut io, options).unwrap();
    assert_eq!(io.output, "ação8!\n");

    let mut io = TestIo::default();
    let options = ExecutionOptions {
        max_output_bytes: "ação8!\n".len() - 1,
        ..ExecutionOptions::default()
    };
    let errors = execute_with_options(source, &mut io, options).unwrap_err();
    assert!(errors[0].message.contains("saída excedeu"));
    assert!(io.output.is_empty());
}
