use potoo_mapler_interpreter::declared_identifiers;

#[test]
fn names_come_from_parsed_declarations_not_comments_or_literals() {
    let source = r#"// variaveis falsa: inteiro;
variaveis
  a, b: inteiro; valores: vetor [1..3] de real;
  mostrar: modulo;
inicio
  ler a;
  escrever b;
  mostrar;
fim.
modulo mostrar;
  escrever "nome: cadeia;";
fim modulo;
"#;
    assert_eq!(
        declared_identifiers(source),
        ["a", "b", "valores", "mostrar"]
    );
}

#[test]
fn retains_finished_declarations_during_edits() {
    assert_eq!(
        declared_identifiers("variaveis\nx, y: inteiro;\nz: "),
        ["x", "y"]
    );
    assert_eq!(
        declared_identifiers("variaveis\nx: inteiro;\ninicio\nescrever"),
        ["x"]
    );
    assert!(declared_identifiers("inicio\nescrever \"variaveis\";\nfim.").is_empty());
}

#[test]
fn preserves_unicode_and_module_declarations() {
    assert_eq!(
        declared_identifiers("variaveis\nação: inteiro;\nrotina: modulo;\ninicio\n"),
        ["ação", "rotina"]
    );
}
