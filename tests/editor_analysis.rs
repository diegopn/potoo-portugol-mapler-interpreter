use potoo_mapler_interpreter::{
    DiagnosticKind, EditorConstruct, EditorDimension, editor_analysis, parse,
};

#[test]
fn projects_nested_statements_and_vector_bounds() {
    let source = r#"variaveis
  i: inteiro;
  dados: vetor [2..4] de inteiro;
  mostrar: modulo;
inicio
  mostrar;
fim.
modulo mostrar;
  para i de 2 ate 4 passo 1 faca
    dados[i] <- i;
    escrever dados[i];
  fim para;
fim modulo;
"#;
    for (line, construct, name) in [
        (3, EditorConstruct::VariableDeclaration, None),
        (6, EditorConstruct::Call, Some("mostrar")),
        (8, EditorConstruct::Procedure, Some("mostrar")),
        (9, EditorConstruct::Loop, Some("para")),
        (10, EditorConstruct::Assignment, Some("dados")),
        (11, EditorConstruct::Output, Some("escrever")),
    ] {
        let inspection = editor_analysis(source, line, &|| false).unwrap();
        assert!(inspection.complete && inspection.diagnostics.is_empty());
        let info = inspection.line.unwrap();
        assert_eq!(info.construct, construct);
        assert_eq!(info.name.as_deref(), name);
        if line == 3 {
            assert_eq!(
                info.variables[0].dimensions,
                [EditorDimension {
                    lower_bound: Some(2),
                    upper_bound: Some(4),
                }]
            );
        }
    }
}

#[test]
fn recovers_original_diagnostics_and_inspects_later_lines() {
    for (source, error_line, output_line, kind) in [
        (
            "variaveis\nx: inteiro;\ninicio\n@;\nescrever \"depois\";\nfim.",
            4,
            5,
            DiagnosticKind::Lexical,
        ),
        (
            "variaveis\nx inteiro;\ninicio\nescrever \"depois\";\nfim.",
            2,
            4,
            DiagnosticKind::Syntax,
        ),
    ] {
        let expected = parse(source).unwrap_err().remove(0);
        assert_eq!(expected.kind, kind);
        let inspection = editor_analysis(source, output_line, &|| false).unwrap();
        assert!(inspection.complete);
        assert_eq!(inspection.line.unwrap().construct, EditorConstruct::Output);
        assert_eq!(inspection.diagnostics, [expected]);
        let invalid = editor_analysis(source, error_line, &|| false).unwrap();
        assert!(invalid.line.is_none());
    }
}

#[test]
fn preserves_unicode_columns_input_and_cancelled_work() {
    let source = "variaveis\n  dados: vetor [1..3] de inteiro;\ninicio\n  escrever \"ação\"; ler dados[2];\nfim.";
    let info = editor_analysis(source, 4, &|| false).unwrap().line.unwrap();
    assert_eq!((info.column, info.construct), (3, EditorConstruct::Output));
    let source = source.replace("escrever \"ação\"; ", "");
    let info = editor_analysis(&source, 4, &|| false)
        .unwrap()
        .line
        .unwrap();
    assert_eq!(info.construct, EditorConstruct::Input);
    assert_eq!(info.call.unwrap().arguments, ["dados[2]"]);
    assert!(editor_analysis(&source, 4, &|| true).is_none());
    assert!(
        editor_analysis(&source, 0, &|| false)
            .unwrap()
            .line
            .is_none()
    );
}

#[test]
fn reports_unrecoverable_open_delimiters() {
    let source = "variaveis\nx: inteiro;\ninicio\nescrever (1;\nfim.";
    let inspection = editor_analysis(source, 2, &|| false).unwrap();
    assert!(!inspection.complete);
    assert!(!inspection.diagnostics.is_empty());
}
