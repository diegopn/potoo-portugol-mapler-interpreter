use potoo_mapler_interpreter::editor_output_line_break;

#[test]
fn identifies_native_output_commands() {
    assert_eq!(editor_output_line_break("escrever"), Some(true));
    assert_eq!(editor_output_line_break("ESCREVER"), Some(true));
    assert_eq!(editor_output_line_break("ler"), None);
}
