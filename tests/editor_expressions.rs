use potoo_mapler_interpreter::editor_expression;

#[test]
fn expressions_use_native_parser_and_preserve_source_spelling() {
    let source = " // ação\n  escrever \"Olá; então\", total + 2; se ÍNDICE > 0 entao\n  notas[índice + 1] <- valor * 2; ler notas[índice];";
    let expression = editor_expression(source, 2, 3).unwrap();
    assert_eq!(
        expression.text.as_deref(),
        Some("\"Olá; então\", total + 2")
    );
    let second = source.lines().nth(1).unwrap();
    let condition_column = second
        .chars()
        .enumerate()
        .find(|(i, _)| {
            second
                .chars()
                .skip(*i)
                .collect::<String>()
                .starts_with("se ÍNDICE")
        })
        .unwrap()
        .0
        + 1;
    assert_eq!(
        editor_expression(source, 2, condition_column)
            .unwrap()
            .text
            .as_deref(),
        Some("ÍNDICE > 0")
    );
    let line = source.lines().nth(2).unwrap();
    let column = line.chars().position(|c| c == 'n').unwrap() + 1;
    let expression = editor_expression(source, 3, column).unwrap();
    assert_eq!(expression.text.as_deref(), Some("valor * 2"));
    assert_eq!(expression.target.as_deref(), Some("notas[índice + 1]"));
    let column = line
        .chars()
        .enumerate()
        .filter(|(_, c)| *c == 'l')
        .last()
        .unwrap()
        .0
        + 1;
    let expression = editor_expression(source, 3, column).unwrap();
    assert_eq!(expression.text, None);
    assert_eq!(expression.target.as_deref(), Some("notas[índice]"));
}

#[test]
fn headers_and_invalid_sources_do_not_guess() {
    assert_eq!(
        editor_expression("se verdadeiro entao", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("verdadeiro")
    );
    assert_eq!(
        editor_expression("enquanto (x < 3) faca", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("(x < 3)")
    );
    assert_eq!(
        editor_expression("para i de 1 ate 5 passo 1 faca", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("i de 1 ate 5 passo 1")
    );
    assert_eq!(
        editor_expression("ate x > 2; // fim", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("x > 2")
    );
    assert!(editor_expression("escrever \"incompleto", 1, 1).is_none());
    assert!(editor_expression("x <- 1 +", 1, 1).is_none());
    assert!(editor_expression("ler x;", 0, 1).is_none());
    assert!(editor_expression("ler x;", 1, 2).is_none());
}

#[test]
fn integer_ranges_use_bytes_and_skip_strings_and_reals() {
    let expression =
        editor_expression("se \"café 7\" = nome ou x < 1.5 ou x < (-12) entao", 1, 1).unwrap();
    let text = expression.text.unwrap();
    assert_eq!(&text[expression.integer_range.unwrap()], "12");
    assert!(
        editor_expression("se x < 1.5 entao", 1, 1)
            .unwrap()
            .integer_range
            .is_none()
    );
}

#[test]
fn recovers_an_independent_statement_around_lexical_errors() {
    assert_eq!(
        editor_expression("escrever 1; @", 1, 1)
            .unwrap()
            .text
            .as_deref(),
        Some("1")
    );
    assert_eq!(
        editor_expression("@; escrever 2;", 1, 4)
            .unwrap()
            .text
            .as_deref(),
        Some("2")
    );
    assert!(editor_expression("escrever 1 @", 1, 1).is_none());
    assert!(editor_expression("// escrever 1;", 1, 4).is_none());
}
