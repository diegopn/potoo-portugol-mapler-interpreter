use crate::ast::Program;
use crate::parse;
use crate::parser::keyword;

const MAX_PREFIX_ATTEMPTS: usize = 16;

/// Returns names declared in the program. During editing, a bounded recovery
/// attempts valid block endings and discards incomplete trailing lines.
/// Every returned name comes from a program accepted by the native parser.
pub fn declared_identifiers(source: &str) -> Vec<String> {
    fn names(program: Program) -> Vec<String> {
        program
            .variables
            .into_iter()
            .map(|variable| variable.name)
            .chain(
                program
                    .module_declarations
                    .into_iter()
                    .map(|module| module.name),
            )
            .collect()
    }

    if let Ok(program) = parse(source) {
        return names(program);
    }
    let endings = [
        format!("{}.", keyword::FIM),
        format!("{}\n{}.", keyword::INICIO, keyword::FIM),
    ];
    let mut end = source.len();
    for _ in 0..MAX_PREFIX_ATTEMPTS {
        let prefix = &source[..end];
        let mut error_line = 0;
        for ending in &endings {
            match parse(&format!("{prefix}\n{ending}")) {
                Ok(program) => return names(program),
                Err(diagnostics) => {
                    for diagnostic in diagnostics {
                        error_line = error_line.max(diagnostic.line);
                    }
                }
            }
        }
        let line_start = prefix
            .match_indices('\n')
            .take(error_line.saturating_sub(1))
            .last()
            .map_or(0, |(index, _)| index + 1);
        if line_start == 0 {
            return Vec::new();
        }
        end = if line_start < end {
            line_start
        } else {
            prefix[..line_start - 1]
                .rfind('\n')
                .map_or(0, |index| index + 1)
        };
        if end == 0 {
            return Vec::new();
        }
    }
    Vec::new()
}
