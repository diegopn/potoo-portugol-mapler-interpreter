use std::{
    fs,
    io::{self, BufRead, BufWriter, Read, Write},
    process::ExitCode,
};

use potoo_mapler_interpreter::RuntimeIo;

struct ConsoleIo {
    output: BufWriter<io::Stdout>,
    error: Option<io::Error>,
}

impl ConsoleIo {
    fn new() -> Self {
        Self {
            output: BufWriter::new(io::stdout()),
            error: None,
        }
    }

    fn flush_output(&mut self) -> io::Result<()> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        self.output.flush()
    }
}

impl RuntimeIo for ConsoleIo {
    fn write(&mut self, text: &str) {
        if self.error.is_none() {
            self.error = self.output.write_all(text.as_bytes()).err();
        }
    }

    fn read_line(
        &mut self,
        prompt: &potoo_mapler_interpreter::InputPrompt,
    ) -> Result<String, String> {
        self.flush_output().map_err(|error| error.to_string())?;
        eprint!("{}: ", prompt.variable_name);
        let _ = io::stderr().flush();
        read_console_line()
    }
}

fn read_console_line() -> Result<String, String> {
    read_bounded_line(
        &mut io::stdin().lock(),
        potoo_mapler_interpreter::ExecutionOptions::default().max_string_bytes,
    )
}

fn read_bounded_line(input: &mut impl BufRead, limit: usize) -> Result<String, String> {
    let mut bytes = Vec::new();
    let read = input
        .take(limit.saturating_add(2) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|error| error.to_string())?;
    if read == 0 {
        return Err("standard input is closed".to_owned());
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    if bytes.len() > limit {
        return Err("input exceeds the string limit".to_owned());
    }
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os();
    let program = arguments.next().unwrap_or_default();
    let Some(source_path) = arguments.next() else {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    };
    if arguments.next().is_some() {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    }

    let source = match fs::read_to_string(&source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!(
                "cannot read {}: {error}",
                std::path::Path::new(&source_path).display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut io = ConsoleIo::new();
    let result = potoo_mapler_interpreter::execute(&source, &mut io);
    if let Err(error) = io.flush_output() {
        eprintln!("output failed: {error}");
        return ExitCode::FAILURE;
    }
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{diagnostic}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod input_tests {
    use super::read_bounded_line;
    use std::io::Cursor;

    #[test]
    fn reads_only_a_bounded_utf8_line() {
        for input in ["abcd\n", "abcd\r\n", "abcd"] {
            assert_eq!(
                read_bounded_line(&mut Cursor::new(input), 4).unwrap(),
                "abcd"
            );
        }
        for input in ["abcde\n", "abcde", "ééé\n"] {
            assert!(read_bounded_line(&mut Cursor::new(input), 4).is_err());
        }
        assert_eq!(
            read_bounded_line(&mut Cursor::new("éé\n"), 4).unwrap(),
            "éé"
        );
        assert!(read_bounded_line(&mut Cursor::new([0xff, b'\n']), 4).is_err());
        let mut input = Cursor::new(vec![b'x'; 1_000_000]);
        assert!(read_bounded_line(&mut input, 4).is_err());
        assert_eq!(input.position(), 6);
    }
}
