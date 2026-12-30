use potoo_mapler_interpreter::inspect_call;

#[test]
fn reads_preserve_index_expressions_and_unicode_columns() {
    let source = " // ação\n  ler notas[índice + 1]; // comentário\n  mostrar;";
    let read = inspect_call(source, 2, 3).unwrap();
    assert_eq!(read.member, "ler");
    assert_eq!(read.arguments, ["notas[índice + 1]"]);
    let call = inspect_call(source, 3, 3).unwrap();
    assert_eq!(call.member, "mostrar");
    assert!(call.arguments.is_empty());
}

#[test]
fn ignores_non_calls_and_invalid_targets() {
    assert!(inspect_call("escrever x;", 1, 1).is_none());
    assert!(inspect_call("ler ;", 1, 1).is_none());
    assert!(inspect_call("ler x;", 0, 1).is_none());
}
