//! Lexicon: loads the token dictionary (embedded or --dict path), maps lexemes and identifier aliases to TokenKind. Scanning stays in scanner; new dictionary formats extend here.
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::{LexError, TokenKind};

fn strip_json_line_comments(input: &str) -> String {
    input
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Default lexicon, embedded so the compiler runs from any directory (DIC-1).
const EMBEDDED_CORE_MAP: &str = include_str!("../../dict/core_map.json");

#[derive(Debug, Deserialize)]
struct CoreMap {
    tokens: TokenDictionary,
    #[serde(default)]
    identifiers: HashMap<String, DictionaryIdentifier>,
}

#[derive(Debug, Deserialize)]
struct DictionaryIdentifier {
    canonical: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum TokenDictionary {
    V2(HashMap<String, DictionaryTokenV2>),
    V1(Vec<DictionaryTokenV1>),
}

#[derive(Debug, Deserialize)]
struct DictionaryTokenV2 {
    expert: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct DictionaryTokenV1 {
    identity: String,
    lexemes: Vec<String>,
}

// core_map.json is consumed strictly in this lexer layer. Surface lexemes such as
// `MULA`, `START`, `{`, `PERKAKASAN`, `HARDWARE`, and `hw` are normalized into
// canonical TokenKind values before Parser::new receives the token stream.
#[derive(Debug, Clone)]
pub struct Lexicon {
    lexeme_to_kind: HashMap<String, TokenKind>,
    pub(super) symbolic_lexemes: Vec<String>,
    identifier_aliases: HashMap<String, String>,
}

impl Lexicon {
    pub fn from_path(path: &Path) -> Result<Self, LexError> {
        let raw = fs::read_to_string(path).map_err(|source| LexError::DictionaryRead {
            path: path.display().to_string(),
            source,
        })?;
        let overlay = Self::from_json(&raw, &path.display().to_string())?;
        let mut embedded = Self::embedded()?;
        embedded.merge(overlay)?;
        Ok(embedded)
    }

    /// The default dictionary compiled into the binary; `--dict` overrides it.
    pub fn embedded() -> Result<Self, LexError> {
        Self::from_json(EMBEDDED_CORE_MAP, "<embedded dict/core_map.json>")
    }

    fn from_json(raw: &str, origin: &str) -> Result<Self, LexError> {
        let sanitized = strip_json_line_comments(raw);
        let map: CoreMap =
            serde_json::from_str(&sanitized).map_err(|source| LexError::DictionaryParse {
                path: origin.to_string(),
                source,
            })?;
        let mut lexeme_to_kind = HashMap::new();
        let mut symbolic_lexemes = Vec::new();

        match map.tokens {
            TokenDictionary::V2(entries) => {
                for (identity, entry) in entries {
                    let kind = TokenKind::try_from(identity.as_str())?;
                    let mut lexemes = vec![entry.expert, entry.primary_ms];
                    lexemes.extend(entry.aliases);
                    for lexeme in lexemes {
                        Self::register_lexeme(
                            &mut lexeme_to_kind,
                            &mut symbolic_lexemes,
                            lexeme,
                            kind,
                        )?;
                    }
                }
            }
            TokenDictionary::V1(entries) => {
                for entry in entries {
                    let kind = TokenKind::try_from(entry.identity.as_str())?;
                    for lexeme in entry.lexemes {
                        Self::register_lexeme(
                            &mut lexeme_to_kind,
                            &mut symbolic_lexemes,
                            lexeme,
                            kind,
                        )?;
                    }
                }
            }
        }
        symbolic_lexemes.sort_by_key(|s| std::cmp::Reverse(s.len()));
        symbolic_lexemes.dedup();
        let mut identifier_aliases = HashMap::new();
        for entry in map.identifiers.into_values() {
            for alias in std::iter::once(entry.primary_ms).chain(entry.aliases) {
                if lexeme_to_kind.contains_key(&alias) || identifier_aliases.contains_key(&alias) {
                    return Err(LexError::IdentifierAliasCollision { alias });
                }
                identifier_aliases.insert(alias, entry.canonical.clone());
            }
        }
        Ok(Self {
            lexeme_to_kind,
            symbolic_lexemes,
            identifier_aliases,
        })
    }

    fn merge(&mut self, overlay: Self) -> Result<(), LexError> {
        // The user dictionary is an overlay. A user keyword replaces an
        // embedded identifier alias, and a user identifier alias replaces an
        // embedded keyword with the same spelling.
        for lexeme in overlay.lexeme_to_kind.keys() {
            self.identifier_aliases.remove(lexeme);
        }
        for alias in overlay.identifier_aliases.keys() {
            self.lexeme_to_kind.remove(alias);
            self.symbolic_lexemes.retain(|symbol| symbol != alias);
        }
        for (lexeme, kind) in overlay.lexeme_to_kind {
            self.lexeme_to_kind.insert(lexeme, kind);
        }
        self.symbolic_lexemes.extend(overlay.symbolic_lexemes);
        for (alias, canonical) in overlay.identifier_aliases {
            self.identifier_aliases.insert(alias, canonical);
        }
        self.symbolic_lexemes
            .sort_by_key(|s| std::cmp::Reverse(s.len()));
        self.symbolic_lexemes.dedup();
        Ok(())
    }

    fn register_lexeme(
        lexeme_to_kind: &mut HashMap<String, TokenKind>,
        symbolic_lexemes: &mut Vec<String>,
        lexeme: String,
        kind: TokenKind,
    ) -> Result<(), LexError> {
        // The parser never used `C`; dictionaries that still list it must load.
        if kind == TokenKind::CInterop && lexeme == "C" {
            return Ok(());
        }
        if let Some(previous) = lexeme_to_kind.get(&lexeme) {
            if *previous != kind {
                return Err(LexError::IdentifierAliasCollision { alias: lexeme });
            }
            return Ok(());
        }
        if lexeme.chars().all(|c| !c.is_alphanumeric() && c != '_') || lexeme == "->" {
            symbolic_lexemes.push(lexeme.clone());
        }
        lexeme_to_kind.insert(lexeme, kind);
        Ok(())
    }

    pub(super) fn keyword(&self, text: &str) -> Option<TokenKind> {
        self.lexeme_to_kind.get(text).copied()
    }

    pub(super) fn identifier_alias(&self, text: &str) -> Option<&str> {
        self.identifier_aliases.get(text).map(String::as_str)
    }
}
