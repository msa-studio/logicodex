//! Lexicon: loads the token dictionary (embedded or --dict path), maps lexemes and identifier aliases to TokenKind. Scanning stays in scanner; new dictionary formats extend here.
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde::Deserialize as DeriveDeserialize;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::hash::Hash;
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

#[derive(Debug)]
struct UniqueMap<K, V>(HashMap<K, V>);

impl<K, V> Default for UniqueMap<K, V> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<'de, K, V> Deserialize<'de> for UniqueMap<K, V>
where
    K: Eq + Hash + Deserialize<'de>,
    V: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct UniqueMapVisitor<K, V>(std::marker::PhantomData<(K, V)>);
        impl<'de, K, V> Visitor<'de> for UniqueMapVisitor<K, V>
        where
            K: Eq + Hash + Deserialize<'de>,
            V: Deserialize<'de>,
        {
            type Value = UniqueMap<K, V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with unique keys")
            }

            fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = HashMap::new();
                while let Some((key, value)) = access.next_entry()? {
                    if values.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate dictionary key"));
                    }
                }
                Ok(UniqueMap(values))
            }
        }
        deserializer.deserialize_map(UniqueMapVisitor(std::marker::PhantomData))
    }
}

#[derive(Debug, DeriveDeserialize)]
struct CoreMap {
    tokens: TokenDictionary,
    #[serde(default)]
    identifiers: UniqueMap<String, DictionaryIdentifier>,
}

#[derive(Debug, DeriveDeserialize)]
struct DictionaryIdentifier {
    canonical: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, DeriveDeserialize)]
#[serde(untagged)]
enum TokenDictionary {
    V2(UniqueMap<String, DictionaryTokenV2>),
    V1(Vec<DictionaryTokenV1>),
}

#[derive(Debug, DeriveDeserialize)]
struct DictionaryTokenV2 {
    expert: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Debug, DeriveDeserialize)]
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
    main_spellings: HashMap<TokenKind, String>,
    identifier_names: HashMap<String, String>,
}

impl Lexicon {
    pub fn from_path(path: &Path) -> Result<Self, LexError> {
        let raw = fs::read_to_string(path).map_err(|source| LexError::DictionaryRead {
            path: path.display().to_string(),
            source,
        })?;
        let mut embedded = Self::embedded()?;
        let local_conflicts = Self::local_conflicts(&raw, &path.display().to_string(), &embedded)?;
        if !local_conflicts.is_empty() {
            return Err(LexError::DictionaryConflicts {
                messages: local_conflicts.join("\n"),
            });
        }
        let overlay = Self::from_json(&raw, &path.display().to_string())?;
        let mut conflicts = Vec::new();
        for (spelling, requested) in &overlay.lexeme_to_kind {
            if let Some(existing) = embedded.lexeme_to_kind.get(spelling) {
                if existing != requested {
                    conflicts.push(Self::conflict_line(
                        &path.display().to_string(),
                        spelling,
                        embedded
                            .main_spellings
                            .get(existing)
                            .map(String::as_str)
                            .unwrap_or("unknown"),
                        embedded
                            .main_spellings
                            .get(requested)
                            .map(String::as_str)
                            .unwrap_or("unknown"),
                    ));
                }
            } else if Self::is_symbol(spelling) {
                return Err(LexError::DictionarySpelling {
                    path: path.display().to_string(),
                    spelling: spelling.clone(),
                });
            } else if let Some(existing) = embedded.identifier_names.get(spelling) {
                conflicts.push(Self::conflict_line(
                    &path.display().to_string(),
                    spelling,
                    existing,
                    embedded
                        .main_spellings
                        .get(requested)
                        .map(String::as_str)
                        .unwrap_or("unknown"),
                ));
            }
        }
        for (spelling, requested) in &overlay.identifier_aliases {
            if let Some(existing) = embedded.identifier_aliases.get(spelling) {
                if existing != requested {
                    conflicts.push(Self::conflict_line(
                        &path.display().to_string(),
                        spelling,
                        existing,
                        requested,
                    ));
                }
            } else if let Some(existing) = embedded.identifier_names.get(spelling) {
                if existing != requested {
                    conflicts.push(Self::conflict_line(
                        &path.display().to_string(),
                        spelling,
                        existing,
                        requested,
                    ));
                }
            } else if let Some(kind) = embedded.lexeme_to_kind.get(spelling) {
                if spelling != "UJI" {
                    conflicts.push(Self::conflict_line(
                        &path.display().to_string(),
                        spelling,
                        embedded
                            .main_spellings
                            .get(kind)
                            .map(String::as_str)
                            .unwrap_or(spelling),
                        requested,
                    ));
                }
            } else if !embedded
                .identifier_aliases
                .values()
                .chain(embedded.identifier_names.values())
                .any(|known| known == requested)
            {
                return Err(LexError::DictionaryTarget {
                    path: path.display().to_string(),
                    spelling: spelling.clone(),
                    requested: requested.clone(),
                });
            }
        }
        conflicts.sort();
        conflicts.dedup();
        if !conflicts.is_empty() {
            return Err(LexError::DictionaryConflicts {
                messages: conflicts.join("\n"),
            });
        }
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
        let mut main_spellings = HashMap::new();

        match map.tokens {
            TokenDictionary::V2(entries) => {
                for (identity, entry) in entries.0 {
                    let kind = TokenKind::try_from(identity.as_str())?;
                    let main = entry.expert.clone();
                    main_spellings.insert(kind, main);
                    let mut lexemes = vec![entry.expert, entry.primary_ms];
                    lexemes.extend(entry.aliases);
                    for lexeme in lexemes {
                        Self::validate_lexeme(&lexeme, &kind, origin)?;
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
                    if let Some(first) = entry.lexemes.first() {
                        main_spellings.insert(kind, first.clone());
                    }
                    for lexeme in entry.lexemes {
                        Self::validate_lexeme(&lexeme, &kind, origin)?;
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
        let mut identifier_names = HashMap::new();
        for entry in map.identifiers.0.into_values() {
            identifier_names.insert(entry.canonical.clone(), entry.canonical.clone());
            for alias in std::iter::once(entry.primary_ms).chain(entry.aliases) {
                if !Self::is_word(&alias) {
                    return Err(LexError::DictionarySpelling {
                        path: origin.to_string(),
                        spelling: alias,
                    });
                }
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
            main_spellings,
            identifier_names,
        })
    }

    fn merge(&mut self, overlay: Self) -> Result<(), LexError> {
        for (lexeme, kind) in overlay.lexeme_to_kind {
            self.lexeme_to_kind.insert(lexeme, kind);
        }
        self.symbolic_lexemes.extend(overlay.symbolic_lexemes);
        for (alias, canonical) in overlay.identifier_aliases {
            if alias == "UJI" {
                self.lexeme_to_kind.remove(&alias);
                self.symbolic_lexemes.retain(|symbol| symbol != &alias);
            }
            self.identifier_aliases.insert(alias, canonical);
        }
        self.symbolic_lexemes
            .sort_by_key(|s| std::cmp::Reverse(s.len()));
        self.symbolic_lexemes.dedup();
        Ok(())
    }

    fn local_conflicts(raw: &str, path: &str, embedded: &Self) -> Result<Vec<String>, LexError> {
        let value: serde_json::Value = serde_json::from_str(&strip_json_line_comments(raw))
            .map_err(|source| LexError::DictionaryParse {
                path: path.to_owned(),
                source,
            })?;
        let mut seen: HashMap<String, String> = HashMap::new();
        let mut conflicts = Vec::new();
        if let Some(tokens) = value.get("tokens").and_then(serde_json::Value::as_object) {
            for (identity, entry) in tokens {
                let kind = TokenKind::try_from(identity.as_str())?;
                let requested = embedded
                    .main_spellings
                    .get(&kind)
                    .cloned()
                    .unwrap_or_else(|| identity.to_owned());
                let mut spellings = Vec::new();
                for field in ["expert", "primary_ms"] {
                    if let Some(spelling) = entry.get(field).and_then(serde_json::Value::as_str) {
                        spellings.push(spelling.to_owned());
                    }
                }
                if let Some(aliases) = entry.get("aliases").and_then(serde_json::Value::as_array) {
                    spellings.extend(aliases.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                }
                for spelling in spellings {
                    if let Some(previous) = seen.insert(spelling.clone(), requested.clone()) {
                        if previous != requested {
                            let (existing, requested_sorted) = if previous < requested {
                                (previous, requested.clone())
                            } else {
                                (requested.clone(), previous)
                            };
                            conflicts.push(Self::conflict_line(
                                path,
                                &spelling,
                                &existing,
                                &requested_sorted,
                            ));
                        }
                    }
                }
            }
        }
        if let Some(identifiers) = value
            .get("identifiers")
            .and_then(serde_json::Value::as_object)
        {
            for entry in identifiers.values() {
                let requested = entry
                    .get("canonical")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let mut spellings = Vec::new();
                if let Some(primary) = entry.get("primary_ms").and_then(serde_json::Value::as_str) {
                    spellings.push(primary.to_owned());
                }
                if let Some(aliases) = entry.get("aliases").and_then(serde_json::Value::as_array) {
                    spellings.extend(aliases.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                }
                for spelling in spellings {
                    if let Some(previous) = seen.insert(spelling.clone(), requested.clone()) {
                        if previous != requested {
                            let (existing, requested_sorted) = if previous < requested {
                                (previous, requested.clone())
                            } else {
                                (requested.clone(), previous)
                            };
                            conflicts.push(Self::conflict_line(
                                path,
                                &spelling,
                                &existing,
                                &requested_sorted,
                            ));
                        }
                    }
                }
            }
        }
        conflicts.sort();
        conflicts.dedup();
        Ok(conflicts)
    }

    fn conflict_line(path: &str, spelling: &str, existing: &str, requested: &str) -> String {
        format!(
            "dictionary {path}: `{spelling}` already means {existing}, so it cannot mean {requested}; choose a spelling that is not used yet"
        )
    }

    fn is_word(text: &str) -> bool {
        let mut chars = text.chars();
        match chars.next() {
            Some(first) if first.is_alphabetic() || first == '_' => {
                chars.all(|ch| ch.is_alphanumeric() || ch == '_')
            }
            _ => false,
        }
    }

    fn is_symbol(text: &str) -> bool {
        !text.is_empty() && text.chars().all(|ch| !ch.is_alphanumeric() && ch != '_')
    }

    fn validate_lexeme(text: &str, kind: &TokenKind, origin: &str) -> Result<(), LexError> {
        if *kind == TokenKind::CInterop && text == "C" {
            return Ok(());
        }
        if !Self::is_word(text) && !Self::is_symbol(text) {
            return Err(LexError::DictionarySpelling {
                path: origin.to_string(),
                spelling: text.to_string(),
            });
        }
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
