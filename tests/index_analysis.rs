use potoo_mapler_interpreter::constant_index_violations;

#[test]
fn finds_only_proven_out_of_bounds_accesses_in_nested_statements() {
    let source = "variaveis\n  dados: vetor [2..4] de inteiro;\n  i: inteiro;\ninicio\n  escrever dados[0], dados[5], dados[i], dados[2 + 1];\n  se verdadeiro entao\n    dados[-1] <- dados[3];\n  fim se;\nfim.";
    let findings = constant_index_violations(source);
    assert_eq!(findings.len(), 3);
    assert_eq!(
        (
            findings[0].name.as_str(),
            findings[0].index,
            findings[0].line,
            findings[0].column
        ),
        ("dados", 0, 5, 12)
    );
    assert_eq!(
        (
            findings[1].index,
            findings[1].lower_bound,
            findings[1].upper_bound
        ),
        (5, 2, 4)
    );
    assert_eq!((findings[2].index, findings[2].line), (-1, 7));
}

#[test]
fn invalid_or_ambiguous_declarations_do_not_produce_findings() {
    let duplicate = "variaveis\n dados: vetor [2..4] de inteiro;\n dados: inteiro;\ninicio\n escrever dados[0];\nfim.";
    assert!(constant_index_violations(duplicate).is_empty());
    assert!(constant_index_violations("variaveis\ninicio\nescrever dados[0];").is_empty());
}
