//! Diagnostic rendering: language selection and span-aware formatting of catalog diagnostics for the driver. Extend here for new output languages.
//! This is the one front that makes user-facing text (OD-LEX-BC-STAGE2-02).
use crate::lexer::LexError;
use crate::messages::{self, CatalogError, LANG_EN, LANG_MS};
use crate::span;

/// Language of everything the compiler prints. `both` is Malay then English.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLanguage {
    Ms,
    En,
    Both,
}

impl DiagnosticLanguage {
    pub fn parse(value: &str) -> Self {
        match value {
            "ms" => Self::Ms,
            "en" => Self::En,
            _ => Self::Both,
        }
    }

    /// Catalog message `key` in the selected language.
    pub fn text(self, key: &str, fields: &[(&str, String)]) -> String {
        let (ms, en) = messages::render(key, fields);
        self.join(ms, en)
    }

    /// A one-word heading; `both` keeps the English word.
    fn label(self, key: &str) -> String {
        let language = if self == Self::Ms { LANG_MS } else { LANG_EN };
        messages::render_language(key, language, &[])
    }

    /// Everything printed for a failed command.
    pub fn failure(self, error: &anyhow::Error) -> String {
        if let Some(source) = error.downcast_ref::<super::SourceDiagnostic>() {
            return self.source_diagnostic(&source.0, &source.1);
        }
        if !super::is_catalog_failure(error) {
            return match self {
                Self::Both => messages::render_internal_error(error),
                _ => format!(
                    "{}\n{}: {error:?}",
                    self.text(messages::ICE_HEADER_ID, &[]),
                    self.label("cli.label_developer_detail")
                ),
            };
        }
        let mut text = format!("{error:?}");
        // Diagnostic blocks are already complete and start at `code:`.
        if error
            .chain()
            .any(|cause| cause.is::<messages::RenderedDiagnostics>())
        {
            return text;
        }
        if let Some(catalog) = error.downcast_ref::<CatalogError>() {
            text = text.replacen(&catalog.to_string(), &self.catalog_error(catalog), 1);
        }
        for cause in error.chain() {
            if let Some(lex) = cause.downcast_ref::<LexError>() {
                if matches!(lex, LexError::DictionaryConflicts { .. }) {
                    continue;
                }
                let (key, fields) = lex.parts();
                text = text.replacen(&cause.to_string(), &self.text(key, &fields), 1);
            }
        }
        if self == Self::Ms {
            text = text.replacen(
                "\n\nCaused by:\n",
                &format!("\n\n{}:\n", self.label("cli.label_caused_by")),
                1,
            );
        }
        format!("{}: {text}", self.label("cli.label_error"))
    }

    fn catalog_error(self, error: &CatalogError) -> String {
        let message = self.join(error.message_ms().into(), error.message_en().into());
        match error.detail() {
            Some(detail) => format!("{message}\n{detail}"),
            None => message,
        }
    }

    /// A lexer, parser or loader diagnostic. Their templates carry no heading,
    /// and a dictionary error has no position.
    fn source_diagnostic(self, diagnostic: &span::Diagnostic, files: &[String]) -> String {
        let mut text = format!("code: {}\n", code_of(diagnostic));
        text.push_str(&span_line(diagnostic.primary_span, files));
        text.push_str(&format!(
            "{}: {}",
            self.label("cli.label_error"),
            self.message(diagnostic)
        ));
        text
    }

    fn message(self, diagnostic: &span::Diagnostic) -> String {
        let in_language =
            |language| message_in_language(diagnostic.template(), diagnostic.fields(), language);
        self.join(in_language(LANG_MS), in_language(LANG_EN))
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

impl span::Diagnostic {
    pub fn message_en(&self) -> String {
        self.message_in(LANG_EN)
    }

    pub fn message_ms(&self) -> String {
        self.message_in(LANG_MS)
    }

    /// Message in any catalog language, rendered from the stored key and fields.
    pub fn message_in(&self, language: &str) -> String {
        messages::render_language(self.template(), language, self.fields())
    }
}

impl span::DiagnosticNote {
    pub fn message_en(&self) -> String {
        self.message_in(LANG_EN)
    }

    pub fn message_ms(&self) -> String {
        self.message_in(LANG_MS)
    }

    /// Message in any catalog language, rendered from the stored key and fields.
    pub fn message_in(&self, language: &str) -> String {
        messages::render_language(self.template(), language, self.fields())
    }
}

pub(super) fn format_diagnostics(
    diagnostics: &[span::Diagnostic],
    files: &[String],
    language: DiagnosticLanguage,
) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| format_diagnostic(diagnostic, files, language))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A field holding a raw line break is shown by name.
fn message_in_language(key: &str, fields: &[(&'static str, String)], language: &str) -> String {
    let fields: Vec<(&str, String)> = fields
        .iter()
        .map(|(name, value)| {
            let value = match value.as_str() {
                "\n" => messages::catalog()
                    .label(messages::label::END_OF_LINE, language)
                    .map_or_else(|| value.clone(), str::to_string),
                _ => value.clone(),
            };
            (*name, value)
        })
        .collect();
    messages::render_language(key, language, &fields)
}

fn code_of(diagnostic: &span::Diagnostic) -> String {
    messages::catalog()
        .code(diagnostic.template())
        .map_or_else(|| format!("{:?}", diagnostic.code), str::to_string)
}

/// `files[id]` is the root-relative name of the file with that id.
fn format_span(span: span::Span, files: &[String]) -> String {
    let name = files.get(span.file_id.0 as usize).or_else(|| files.first());
    format!(
        "{}:{}:{}-{}:{}",
        name.map_or("", String::as_str),
        span.start_line,
        span.start_col,
        span.end_line,
        span.end_col
    )
}

/// The `span:` line; a diagnostic without a position has none.
fn span_line(span: span::Span, files: &[String]) -> String {
    if span.start_line == 0 {
        return String::new();
    }
    format!("span: {}\n", format_span(span, files))
}

pub(super) fn format_diagnostic(
    diagnostic: &span::Diagnostic,
    files: &[String],
    language: DiagnosticLanguage,
) -> String {
    let mut rendered = format!(
        "code: {}\n{}{}",
        code_of(diagnostic),
        span_line(diagnostic.primary_span, files),
        language.message(diagnostic)
    );

    let note_label = language.label("cli.label_note");
    for note in &diagnostic.notes {
        let message = language.join(note.message_ms(), note.message_en());
        match note.span {
            Some(span) => {
                rendered.push_str(&format!(
                    "\n{note_label}: {message} [{}]",
                    format_span(span, files)
                ));
            }
            None => {
                rendered.push_str(&format!("\n{note_label}: {message}"));
            }
        }
    }

    rendered
}
