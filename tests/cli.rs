use std::{
    fs,
    io::{Read, Write},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

const CLI: &str = env!("CARGO_BIN_EXE_potoo-mapler");

fn run(source: &str, input: &str) -> Output {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-mapler-{process}-{unique}.mapler"));
    fs::write(&path, source).unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    fs::remove_file(path).unwrap();
    output
}

#[test]
fn runs_a_simple_source_file() {
    let output = run("variaveis inicio escrever \"Olá, Mapler!\"; fim.", "");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "Olá, Mapler!\n");
}

#[test]
fn routes_terminal_input_and_output() {
    let output = run(
        "variaveis valor: inteiro; inicio ler valor; escrever valor; fim.",
        "7\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("7"));
}

#[test]
fn reports_source_diagnostics_with_a_failure_status() {
    let output = run("@", "");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("1:1"));
}

#[test]
fn flushes_displayed_output_before_waiting_for_input() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "potoo-mapler-prompt-{}-{unique}.mapler",
        std::process::id()
    ));
    fs::write(
        &path,
        "variaveis\n    valor: inteiro;\ninicio\n    escrever \"prompt\";\n    ler valor;\n    escrever valor;\nfim.\n",
    )
    .expect("source should be writable");

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI should start");
    let mut stdout = child.stdout.take().expect("stdout should be piped");
    let (sender, receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut prompt = vec![0; b"prompt\n".len()];
        let result = stdout.read_exact(&mut prompt);
        let _ = sender.send((result, prompt, stdout));
    });

    let received = receiver.recv_timeout(Duration::from_secs(2));
    if received.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = reader.join();
        let _ = fs::remove_file(path);
        panic!("CLI did not flush displayed output before waiting for input");
    }
    let (read_result, prompt, mut stdout) = received.expect("prompt should arrive");
    read_result.expect("prompt should be readable");
    assert_eq!(prompt, b"prompt\n");

    child
        .stdin
        .as_mut()
        .expect("stdin should be piped")
        .write_all(b"42\n")
        .expect("input should be writable");
    drop(child.stdin.take());

    let mut remainder = Vec::new();
    stdout
        .read_to_end(&mut remainder)
        .expect("remaining output should be readable");
    assert!(child.wait().expect("CLI should finish").success());
    fs::remove_file(path).expect("temporary source should be removable");
    assert_eq!(remainder, b"42\n");
    reader.join().expect("stdout reader should finish");
}

#[test]
fn handles_inequality_and_last_integer_iteration() {
    let output = run(
        "variaveis i: inteiro; inicio escrever 1 <> 2; para i de 9223372036854775807 ate 9223372036854775807 passo 1 faca escrever i; fim para; fim",
        "",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("9223372036854775807"));
}

#[cfg(target_os = "linux")]
#[test]
fn reports_output_failures() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "potoo-mapler-full-{}-{unique}.mapler",
        std::process::id()
    ));
    fs::write(&path, r#"variaveis inicio escrever "abc"; fim"#).unwrap();
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let result = Command::new(CLI)
        .arg(&path)
        .stdout(Stdio::from(full))
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("output failed"));
}
