use potoo_mapler_interpreter::{complete_debug_prefix, parse};

#[test]
fn closes_only_safe_scopes_and_rechecks_the_result() {
    let prefix = "variaveis\ninicio\n se verdadeiro entao\n escrever \"antes\";";
    assert!(parse(prefix).is_err());
    let completed = complete_debug_prefix(prefix).expect("conditional and main can be closed");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}

#[test]
fn rejects_open_loops_routines_and_expressions() {
    for prefix in [
        "variaveis\ninicio\n enquanto verdadeiro faca\n escrever \"x\";",
        "variaveis i: inteiro;\ninicio\n para i de 1 ate 2 passo 1 faca\n escrever \"x\";",
        "variaveis\ninicio\n repita\n escrever \"x\";",
        "variaveis m: modulo;\ninicio\nm;\nfim.\nmodulo m;\nescrever \"x\";",
        "variaveis\ninicio\n escrever (1 +",
        "variaveis\ninicio\n escrever \"x\"; @",
    ] {
        assert!(complete_debug_prefix(prefix).is_none(), "{prefix}");
    }
}

#[test]
fn keeps_completed_loops_without_synthesizing_a_loop_end() {
    let prefix = "variaveis\ninicio\n enquanto falso faca\n escrever \"x\";\n fim enquanto;\n escrever \"y\";";
    let completed = complete_debug_prefix(prefix).expect("completed loop is valid");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}
