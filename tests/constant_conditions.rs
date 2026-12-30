use potoo_mapler_interpreter::constant_conditions;

#[test]
fn reports_direct_boolean_decisions_in_nested_statements() {
    let source = "variaveis\ninicio\n  se (falso) entao\n    se verdadeiro entao\n    fim se;\n  fim se;\n  se verdadeiro e falso entao\n  fim se;\nfim.";
    let facts = constant_conditions(source);
    assert_eq!(facts.len(), 2);
    assert_eq!(
        (facts[0].value, facts[0].line, facts[0].column),
        (false, 3, 7)
    );
    assert_eq!(
        (facts[1].value, facts[1].line, facts[1].column),
        (true, 4, 8)
    );
}

#[test]
fn incomplete_programs_keep_complete_headers() {
    let facts = constant_conditions("variaveis\ninicio\n se verdadeiro entao\n");
    assert_eq!(facts.len(), 1);
    assert_eq!(
        (facts[0].value, facts[0].line, facts[0].column),
        (true, 3, 5)
    );
    assert!(constant_conditions("se falso ou verdadeiro entao").is_empty());
}
