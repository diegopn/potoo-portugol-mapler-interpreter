use potoo_mapler_interpreter::{EditorTokenKind as Kind, editor_tokens};

fn tokens(source: &str) -> Vec<(String, Kind)> {
    let chars = source.chars().collect::<Vec<_>>();
    editor_tokens(source, &|| false)
        .unwrap()
        .into_iter()
        .map(|token| (chars[token.range].iter().collect(), token.kind))
        .collect()
}

#[test]
fn uses_native_lexing_and_unicode_offsets() {
    assert_eq!(
        tokens("ação SE índice < 12.5 entao // 99\nescrever \"se 4\"; @ ler x;"),
        vec![
            ("ação".into(), Kind::Identifier),
            ("SE".into(), Kind::Keyword),
            ("índice".into(), Kind::Identifier),
            ("12.5".into(), Kind::Number),
            ("entao".into(), Kind::Keyword),
            ("escrever".into(), Kind::Keyword),
            ("ler".into(), Kind::Keyword),
            ("x".into(), Kind::Identifier),
        ]
    );
}

#[test]
fn cancellation_interrupts_long_tokens() {
    let calls = std::cell::Cell::new(0);
    let cancelled = || {
        calls.set(calls.get() + 1);
        calls.get() > 5
    };
    assert!(editor_tokens(&"a".repeat(100_000), &cancelled).is_none());
}
