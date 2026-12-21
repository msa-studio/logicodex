//! LexError: lexer failure type, messages rendered through crate::messages. Add new lexer failures as variants with message keys; no message text inline.
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LexError {
    #[error("{}", crate::messages::render_pair("lexer.dictionary_read", &[("path", .path.clone()), ("source", .source.to_string())]))]
    DictionaryRead {
        path: String,
        source: std::io::Error,
    },
    #[error("{}", crate::messages::render_pair("lexer.dictionary_parse", &[("path", .path.clone()), ("source", .source.to_string())]))]
    DictionaryParse {
        path: String,
        source: serde_json::Error,
    },
    #[error("{}", crate::messages::render_pair("lexer.unknown_identity", &[("identity", .0.clone())]))]
    UnknownIdentity(String),
    #[error("{}", crate::messages::render_pair("lexer.identifier_alias_collision", &[("alias", .alias.clone())]))]
    IdentifierAliasCollision { alias: String },
    #[error("{}", crate::messages::render_pair("lexer.unexpected_character", &[("ch", .ch.to_string()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    UnexpectedCharacter {
        ch: char,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::render_pair("lexer.integer_overflow", &[("literal", .literal.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    IntegerOverflow {
        literal: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::render_pair("lexer.unterminated_string", &[("line", .line.to_string()), ("column", .column.to_string())]))]
    UnterminatedString { line: usize, column: usize },
}
