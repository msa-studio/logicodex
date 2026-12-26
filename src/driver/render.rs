//! Diagnostic rendering: language selection and span-aware formatting of catalog diagnostics for the driver. Extend here for new output languages.
//! This is the one front that makes user-facing text (OD-LEX-BC-STAGE2-02).
use crate::lexer::LexError;
use crate::messages::{self, CatalogError, LANG_EN, LANG_MS};
use crate::parser::{ParseError, MAX_NESTING_DEPTH};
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
            let localized = if let Some(lex) = cause.downcast_ref::<LexError>() {
                self.lex_error(lex)
            } else if let Some(parse) = cause.downcast_ref::<ParseError>() {
                self.parse_error(parse)
            } else {
                continue;
            };
            text = text.replacen(&cause.to_string(), &localized, 1);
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

    pub(super) fn lex_error(self, error: &LexError) -> String {
        let at = |line: &usize, column: &usize| {
            [("line", line.to_string()), ("column", column.to_string())]
        };
        match error {
            LexError::DictionaryRead { path, source } => self.text(
                "lexer.dictionary_read",
                &[("path", path.clone()), ("source", source.to_string())],
            ),
            LexError::DictionaryParse { path, source } => self.text(
                "lexer.dictionary_parse",
                &[("path", path.clone()), ("source", source.to_string())],
            ),
            LexError::UnknownIdentity(identity) => {
                self.text("lexer.unknown_identity", &[("identity", identity.clone())])
            }
            LexError::IdentifierAliasCollision { alias } => self.text(
                "lexer.identifier_alias_collision",
                &[("alias", alias.clone())],
            ),
            LexError::UnexpectedCharacter { ch, line, column } => {
                let [line, column] = at(line, column);
                self.text(
                    "lexer.unexpected_character",
                    &[("ch", ch.to_string()), line, column],
                )
            }
            LexError::IntegerOverflow {
                literal,
                line,
                column,
            } => {
                let [line, column] = at(line, column);
                self.text(
                    "lexer.integer_overflow",
                    &[("literal", literal.clone()), line, column],
                )
            }
            LexError::UnterminatedString { line, column } => {
                self.text("lexer.unterminated_string", &at(line, column))
            }
        }
    }

    pub(super) fn parse_error(self, error: &ParseError) -> String {
        let number = |name, value: &usize| (name, value.to_string());
        match error {
            ParseError::Expected {
                expected,
                found,
                line,
                column,
            } => self.text(
                "parser.expected_token",
                &[
                    ("expected", expected.clone()),
                    ("found", found.clone()),
                    number("line", line),
                    number("column", column),
                ],
            ),
            ParseError::Unexpected {
                found,
                line,
                column,
            } => self.text(
                "parser.unexpected_token",
                &[
                    ("found", found.clone()),
                    number("line", line),
                    number("column", column),
                ],
            ),
            ParseError::NestingTooDeep => self.text(
                "parser.nesting_too_deep",
                &[("limit", MAX_NESTING_DEPTH.to_string())],
            ),
            ParseError::InvalidInteger {
                literal,
                line,
                column,
            } => self.text(
                "parser.invalid_integer",
                &[
                    ("literal", literal.clone()),
                    number("line", line),
                    number("column", column),
                ],
            ),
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

pub(super) fn format_diagnostics(
    diagnostics: &[span::Diagnostic],
    language: DiagnosticLanguage,
) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| format_diagnostic(diagnostic, language))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_span(span: span::Span) -> String {
    format!(
        "file {}:{}:{}-{}:{}",
        span.file_id.0, span.start_line, span.start_col, span.end_line, span.end_col
    )
}

pub(super) fn format_diagnostic(
    diagnostic: &span::Diagnostic,
    language: DiagnosticLanguage,
) -> String {
    let code = messages::catalog()
        .code(diagnostic.template())
        .map_or_else(|| format!("{:?}", diagnostic.code), str::to_string);
    let mut rendered = format!(
        "code: {code}\nspan: {}\n{}",
        format_span(diagnostic.primary_span),
        language.join(diagnostic.message_ms(), diagnostic.message_en())
    );

    let note_label = language.label("cli.label_note");
    for note in &diagnostic.notes {
        let message = language.join(note.message_ms(), note.message_en());
        match note.span {
            Some(span) => {
                rendered.push_str(&format!(
                    "\n{note_label}: {message} [{}]",
                    format_span(span)
                ));
            }
            None => {
                rendered.push_str(&format!("\n{note_label}: {message}"));
            }
        }
    }

    rendered
}
