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
fn keywords_ignore_case_without_changing_identifiers_or_text() {
    let source = r#"
VaRiAvEiS
    valor, Valor: InTeIrO;
    pronto: LoGiCo;
    verificar: MoDuLo;
InIcIo
    valor <- 2;
    Valor <- 3;
    pronto <- VeRdAdEiRo E NaO FaLsO;
    Se pronto Ou FaLsO EnTaO
        EsCrEvEr valor + Valor, "MiXeD";
    SeNaO
        EsCrEvEr 0;
    FiM sE;
    verificar;
FiM.
MoDuLo verificar;
    EsCrEvEr "OK";
FiM mOdUlO;
"#;
    let mut output = Output::default();
    execute(source, &mut output).unwrap();
    assert_eq!(output.0, "5MiXeD\nOK\n");
}

#[test]
fn identifiers_remain_case_sensitive() {
    let mut output = Output::default();
    let errors = execute(
        "variaveis valor: inteiro; inicio Valor <- 1; fim.",
        &mut output,
    );
    let errors = errors.unwrap_err();
    assert!(errors[0].message.contains("Use 'valor'"));
}

#[test]
fn ambiguous_case_matches_do_not_suggest_a_name() {
    let mut output = Output::default();
    let errors = execute(
        "variaveis valor, Valor: inteiro; inicio vAlor <- 1; fim.",
        &mut output,
    )
    .unwrap_err();
    assert!(!errors[0].message.contains("Use '"));
}

#[test]
fn module_names_suggest_the_declared_spelling() {
    let mut output = Output::default();
    let errors = execute(
        "variaveis teste: modulo; inicio Teste; fim. modulo teste; fim modulo;",
        &mut output,
    )
    .unwrap_err();
    assert!(errors[0].message.contains("Use 'teste'"));
}
