/// Language selection for rendered diagnostics (DG-3). `both` is the default
/// Malay-then-English output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiagnosticLanguage {
    Ms,
    En,
    Both,
}

impl DiagnosticLanguage {
    fn parse(value: &str) -> Self {
        match value {
            "ms" => Self::Ms,
            "en" => Self::En,
            _ => Self::Both,
        }
    }

    /// Render one catalog message pair in the selected language.
    fn join(self, ms: String, en: String) -> String {
        match self {
            Self::Ms => ms,
            Self::En => en,
            Self::Both => format!("{ms} / {en}"),
        }
    }
}

fn format_diagnostics(diagnostics: &[span::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(format_diagnostic)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_span(span: span::Span) -> String {
    format!(
        "file {}:{}:{}-{}:{}",
        span.file_id.0, span.start_line, span.start_col, span.end_line, span.end_col
    )
}

fn format_diagnostic(diagnostic: &span::Diagnostic) -> String {
    let language = diagnostic_language();
    let mut rendered = format!(
        "code: {:?}\nspan: {}\n{}",
        diagnostic.code,
        format_span(diagnostic.primary_span),
        language.join(diagnostic.message_ms(), diagnostic.message_en())
    );

    for note in &diagnostic.notes {
        let message = language.join(note.message_ms(), note.message_en());
        match note.span {
            Some(span) => {
                rendered.push_str(&format!("\nnote: {message} [{}]", format_span(span)));
            }
            None => {
                rendered.push_str(&format!("\nnote: {message}"));
            }
        }
    }

    rendered
}
