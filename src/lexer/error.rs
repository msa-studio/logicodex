//! LexError: lexer failure type, carries catalog key and fields only. Add new lexer failures as variants with message keys; no message text inline.
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LexError {
    #[error("{}", crate::messages::data("lexer.dictionary_read", &[("path", .path.clone()), ("source", .source.to_string())]))]
    DictionaryRead {
        path: String,
        source: std::io::Error,
    },
    #[error("{}", crate::messages::data("lexer.dictionary_parse", &[("path", .path.clone()), ("source", .source.to_string())]))]
    DictionaryParse {
        path: String,
        source: serde_json::Error,
    },
    #[error("{}", crate::messages::data("lexer.unknown_identity", &[("identity", .0.clone())]))]
    UnknownIdentity(String),
    #[error("{}", crate::messages::data("lexer.dictionary_conflict", &[("path", .path.clone()), ("spelling", .spelling.clone()), ("existing", .existing.clone()), ("requested", .requested.clone())]))]
    DictionaryConflict {
        path: String,
        spelling: String,
        existing: String,
        requested: String,
    },
    #[error("{}", crate::messages::data("lexer.dictionary_spelling", &[("path", .path.clone()), ("spelling", .spelling.clone())]))]
    DictionarySpelling { path: String, spelling: String },
    #[error("{}", crate::messages::data("lexer.dictionary_target", &[("path", .path.clone()), ("spelling", .spelling.clone()), ("requested", .requested.clone())]))]
    DictionaryTarget {
        path: String,
        spelling: String,
        requested: String,
    },
    /// Everything that is wrong with one dictionary; never empty.
    #[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))]
    DictionaryProblems(Vec<LexError>),
    #[error("{}", crate::messages::data("lexer.unexpected_character", &[("ch", .ch.to_string()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    UnexpectedCharacter {
        ch: char,
        line: usize,
        column: usize,
    },
    /// `^` or `^=`, which `xor` replaced.
    #[error("{}", crate::messages::data(xor_sign_key(*.assign), &[]))]
    XorSign {
        assign: bool,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::data("lexer.integer_overflow", &[("literal", .literal.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    IntegerOverflow {
        literal: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::data("lexer.unterminated_string", &[("line", .line.to_string()), ("column", .column.to_string())]))]
    UnterminatedString { line: usize, column: usize },
}

impl LexError {
    /// The single errors: the parts of a group, or this one.
    pub fn each(&self) -> &[LexError] {
        match self {
            Self::DictionaryProblems(problems) => problems,
            one => std::slice::from_ref(one),
        }
    }

    /// Catalog key and named fields.
    pub fn parts(&self) -> (&'static str, crate::messages::Fields) {
        let at = |line: &usize, column: &usize| {
            vec![("line", line.to_string()), ("column", column.to_string())]
        };
        let with = |name, value: String, line, column| {
            let mut fields = at(line, column);
            fields.push((name, value));
            fields
        };
        match self {
            Self::DictionaryRead { path, source } => (
                "lexer.dictionary_read",
                vec![("path", path.clone()), ("source", source.to_string())],
            ),
            Self::DictionaryParse { path, source } => (
                "lexer.dictionary_parse",
                vec![("path", path.clone()), ("source", source.to_string())],
            ),
            Self::UnknownIdentity(identity) => (
                "lexer.unknown_identity",
                vec![("identity", identity.clone())],
            ),
            Self::DictionaryConflict {
                path,
                spelling,
                existing,
                requested,
            } => (
                "lexer.dictionary_conflict",
                vec![
                    ("path", path.clone()),
                    ("spelling", spelling.clone()),
                    ("existing", existing.clone()),
                    ("requested", requested.clone()),
                ],
            ),
            Self::DictionarySpelling { path, spelling } => (
                "lexer.dictionary_spelling",
                vec![("path", path.clone()), ("spelling", spelling.clone())],
            ),
            Self::DictionaryTarget {
                path,
                spelling,
                requested,
            } => (
                "lexer.dictionary_target",
                vec![
                    ("path", path.clone()),
                    ("spelling", spelling.clone()),
                    ("requested", requested.clone()),
                ],
            ),
            Self::DictionaryProblems(problems) => problems[0].parts(),
            Self::UnexpectedCharacter { ch, line, column } => (
                "lexer.unexpected_character",
                with("ch", ch.to_string(), line, column),
            ),
            Self::XorSign { assign, .. } => (xor_sign_key(*assign), Vec::new()),
            Self::IntegerOverflow {
                literal,
                line,
                column,
            } => (
                "lexer.integer_overflow",
                with("literal", literal.clone(), line, column),
            ),
            Self::UnterminatedString { line, column } => {
                ("lexer.unterminated_string", at(line, column))
            }
        }
    }

    /// Line, column and width in the source; `None` for a dictionary error.
    pub fn position(&self) -> Option<(usize, usize, usize)> {
        match self {
            Self::UnexpectedCharacter { line, column, .. }
            | Self::UnterminatedString { line, column } => Some((*line, *column, 1)),
            Self::XorSign {
                assign,
                line,
                column,
            } => Some((*line, *column, if *assign { 2 } else { 1 })),
            Self::IntegerOverflow {
                literal,
                line,
                column,
            } => Some((*line, *column, literal.chars().count())),
            _ => None,
        }
    }
}

fn xor_sign_key(assign: bool) -> &'static str {
    if assign {
        "lexer.xor_assign_sign"
    } else {
        "lexer.xor_sign"
    }
}
