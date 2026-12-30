use potoo_mapler_interpreter::{InputPrompt, RuntimeIo, execute};

#[derive(Default)]
struct Output(String);
impl RuntimeIo for Output {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }
    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("sem entrada".into())
    }
}

#[test]
fn compares_logical_and_character_values() {
    let source = r#"
variaveis c, d: caractere;
inicio
c <- "a";
d <- "b";
escrever verdadeiro = falso;
escrever c = "a";
escrever "b" = d;
escrever c <> d;
fim.
"#;
    let mut out = Output::default();
    execute(source, &mut out).unwrap();
    assert_eq!(out.0, "falso\nverdadeiro\nverdadeiro\nverdadeiro\n");
}

#[test]
fn loop_step_uses_the_control_variable_after_the_body() {
    let source = r#"
variaveis i: inteiro;
inicio
para i de 1 ate 5 passo 1 faca
    escrever i;
    i <- i + 1;
fim para;
fim.
"#;
    let mut out = Output::default();
    execute(source, &mut out).unwrap();
    assert_eq!(out.0, "1\n3\n5\n");
}
