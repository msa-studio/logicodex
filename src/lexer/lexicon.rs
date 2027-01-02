//! Lexicon: loads the token dictionary (embedded or --dict path), maps lexemes and identifier aliases to TokenKind. Scanning stays in scanner; new dictionary formats extend here.
use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

use super::scanner::is_word;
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

#[derive(Deserialize)]
struct CoreMap {
    tokens: TokenSection,
    #[serde(default)]
    identifiers: IdentifierSection,
}

#[derive(Deserialize)]
struct DictionaryIdentifier {
    canonical: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Deserialize)]
struct DictionaryTokenV2 {
    expert: String,
    primary_ms: String,
    #[serde(default)]
    aliases: Vec<String>,
}

#[derive(Deserialize)]
struct DictionaryTokenV1 {
    identity: String,
    lexemes: Vec<String>,
}

/// Each token identity with its spellings, in file order; the first one is the
/// main spelling. Read from an object (V2) or from a list (V1).
struct TokenSection(Vec<(String, Vec<String>)>);

#[derive(Default)]
struct IdentifierSection(Vec<DictionaryIdentifier>);

/// All entries of an object. `serde_json` keeps the last of two equal keys in
/// silence; here the second one is an error.
fn unique_entries<'de, A, V>(mut access: A) -> Result<Vec<(String, V)>, A::Error>
where
    A: MapAccess<'de>,
    V: Deserialize<'de>,
{
    let mut entries: Vec<(String, V)> = Vec::new();
    while let Some(key) = access.next_key::<String>()? {
        if entries.iter().any(|(known, _)| *known == key) {
            return Err(A::Error::custom(format!("duplicate key `{key}`")));
        }
        entries.push((key, access.next_value()?));
    }
    Ok(entries)
}

impl<'de> Deserialize<'de> for TokenSection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Tokens;
        impl<'de> Visitor<'de> for Tokens {
            type Value = TokenSection;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object or a list of tokens")
            }

            fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Self::Value, A::Error> {
                let entries = unique_entries::<A, DictionaryTokenV2>(access)?;
                let spellings = |entry: DictionaryTokenV2| {
                    let mut all = vec![entry.expert, entry.primary_ms];
                    all.extend(entry.aliases);
                    all
                };
                Ok(TokenSection(
                    entries
                        .into_iter()
                        .map(|(identity, entry)| (identity, spellings(entry)))
                        .collect(),
                ))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = access.next_element::<DictionaryTokenV1>()? {
                    entries.push((entry.identity, entry.lexemes));
                }
                Ok(TokenSection(entries))
            }
        }
        deserializer.deserialize_any(Tokens)
    }
}

impl<'de> Deserialize<'de> for IdentifierSection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Identifiers;
        impl<'de> Visitor<'de> for Identifiers {
            type Value = IdentifierSection;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of identifiers")
            }

            fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Self::Value, A::Error> {
                let entries = unique_entries::<A, DictionaryIdentifier>(access)?;
                Ok(IdentifierSection(
                    entries.into_iter().map(|(_, entry)| entry).collect(),
                ))
            }
        }
        deserializer.deserialize_map(Identifiers)
    }
}

/// What a spelling means.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Token(TokenKind),
    /// A built-in function, a constructor or a loop word, by canonical name.
    Name(String),
}

// core_map.json is consumed strictly in this lexer layer. Surface lexemes such as
// `MULA`, `START`, `{`, `PERKAKASAN`, `HARDWARE`, and `hw` are normalized into
// canonical TokenKind values before Parser::new receives the token stream.
// One spelling has one target: a dictionary adds spellings and never changes one.
#[derive(Debug, Clone)]
pub struct Lexicon {
    targets: HashMap<String, Target>,
    /// Longest first. Filled only from `is_symbol`, so it holds no empty text.
    pub(super) symbolic_lexemes: Vec<String>,
    /// The `expert` spelling of each token, for messages.
    main_spellings: HashMap<TokenKind, String>,
}

impl Lexicon {
    /// The built-in dictionary with the words of a user dictionary added.
    pub fn from_path(path: &Path) -> Result<Self, LexError> {
        let raw = fs::read_to_string(path).map_err(|source| LexError::DictionaryRead {
            path: path.display().to_string(),
            source,
        })?;
        let origin = path.display().to_string();
        let map = Self::read_map(&raw, &origin)?;
        let mut lexicon = Self::embedded()?;
        lexicon.add(Self::entries(map)?, &origin, false)?;
        Ok(lexicon)
    }

    /// The default dictionary compiled into the binary; `--dict` adds to it.
    pub fn embedded() -> Result<Self, LexError> {
        let origin = "<embedded dict/core_map.json>";
        let map = Self::read_map(EMBEDDED_CORE_MAP, origin)?;
        let mut lexicon = Self {
            targets: HashMap::new(),
            symbolic_lexemes: Vec::new(),
            main_spellings: HashMap::new(),
        };
        for (identity, spellings) in &map.tokens.0 {
            if let Some(main) = spellings.first() {
                let kind = TokenKind::try_from(identity.as_str())?;
                lexicon.main_spellings.insert(kind, main.clone());
            }
        }
        // A canonical name means itself, so no word can take it.
        let mut entries: Vec<_> = map.identifiers.0.iter().map(Self::own_name).collect();
        entries.extend(Self::entries(map)?);
        lexicon.add(entries, origin, true)?;
        Ok(lexicon)
    }

    fn own_name(entry: &DictionaryIdentifier) -> (String, Target) {
        let name = entry.canonical.clone();
        (name.clone(), Target::Name(name))
    }

    fn read_map(raw: &str, origin: &str) -> Result<CoreMap, LexError> {
        serde_json::from_str(&strip_json_line_comments(raw)).map_err(|source| {
            LexError::DictionaryParse {
                path: origin.to_string(),
                source,
            }
        })
    }

    fn entries(map: CoreMap) -> Result<Vec<(String, Target)>, LexError> {
        let mut entries = Vec::new();
        for (identity, spellings) in map.tokens.0 {
            let kind = TokenKind::try_from(identity.as_str())?;
            for spelling in spellings {
                // The parser never used `C`, and `xor` took the place of `^`;
                // dictionaries that still list them must load.
                let gone = matches!(
                    (kind, spelling.as_str()),
                    (TokenKind::CInterop, "C") | (TokenKind::BitXor, "^")
                );
                if !gone {
                    entries.push((spelling, Target::Token(kind)));
                }
            }
        }
        for entry in map.identifiers.0 {
            for spelling in std::iter::once(entry.primary_ms).chain(entry.aliases) {
                entries.push((spelling, Target::Name(entry.canonical.clone())));
            }
        }
        Ok(entries)
    }

    /// Add every entry, or none: all problems are collected, in the order of
    /// the spellings. Only the built-in dictionary brings new symbols and names.
    fn add(
        &mut self,
        mut entries: Vec<(String, Target)>,
        path: &str,
        built_in: bool,
    ) -> Result<(), LexError> {
        entries.sort_by_cached_key(|(spelling, target)| (spelling.clone(), self.shown(target)));
        entries.dedup();
        let mut added: HashMap<String, Target> = HashMap::new();
        let mut problems = Vec::new();
        for (spelling, target) in entries {
            let path = path.to_string();
            if let Some(known) = self.targets.get(&spelling).or(added.get(&spelling)) {
                if *known != target {
                    problems.push(LexError::DictionaryConflict {
                        path,
                        existing: self.shown(known),
                        requested: self.shown(&target),
                        spelling,
                    });
                }
            } else if !is_word(&spelling) && !(built_in && is_symbol(&spelling)) {
                problems.push(LexError::DictionarySpelling { path, spelling });
            } else if !built_in && !self.knows(&target) {
                problems.push(LexError::DictionaryTarget {
                    path,
                    requested: self.shown(&target),
                    spelling,
                });
            } else {
                added.insert(spelling, target);
            }
        }
        if !problems.is_empty() {
            return Err(LexError::DictionaryProblems(problems));
        }
        self.symbolic_lexemes
            .extend(added.keys().filter(|word| is_symbol(word)).cloned());
        self.symbolic_lexemes
            .sort_by_key(|symbol| std::cmp::Reverse(symbol.len()));
        self.targets.extend(added);
        Ok(())
    }

    fn knows(&self, target: &Target) -> bool {
        match target {
            Target::Token(_) => true,
            Target::Name(name) => self.targets.get(name) == Some(target),
        }
    }

    /// The main spelling of a target, for messages.
    fn shown(&self, target: &Target) -> String {
        match target {
            Target::Token(kind) => self
                .main_spellings
                .get(kind)
                .cloned()
                .unwrap_or_else(|| kind.to_string()),
            Target::Name(name) => name.clone(),
        }
    }

    pub(super) fn keyword(&self, text: &str) -> Option<TokenKind> {
        match self.targets.get(text) {
            Some(Target::Token(kind)) => Some(*kind),
            _ => None,
        }
    }

    pub(super) fn identifier_alias(&self, text: &str) -> Option<&str> {
        match self.targets.get(text) {
            Some(Target::Name(name)) => Some(name),
            _ => None,
        }
    }
}

/// An operator or a bracket: no letter, digit, `_` or space.
fn is_symbol(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| !ch.is_alphanumeric() && !ch.is_whitespace() && ch != '_')
}

#[cfg(test)]
mod dictionary_tests {
    use super::*;

    /// An empty symbol matches everywhere and moves the scanner nowhere.
    #[test]
    fn no_dictionary_can_bring_an_empty_symbol() {
        for built_in in [true, false] {
            let mut lexicon = Lexicon::embedded().expect("built-in dictionary");
            let entry = (String::new(), Target::Token(TokenKind::Plus));
            let error = lexicon.add(vec![entry], "test", built_in);
            assert!(matches!(error, Err(LexError::DictionaryProblems(_))));
            assert!(lexicon.symbolic_lexemes.iter().all(|s| !s.is_empty()));
        }
    }

    #[test]
    fn a_refused_dictionary_adds_nothing() {
        let mut lexicon = Lexicon::embedded().expect("built-in dictionary");
        let good = ("kalau".to_string(), Target::Token(TokenKind::If));
        let bad = ("if".to_string(), Target::Token(TokenKind::Let));
        assert!(lexicon.add(vec![good, bad], "test", false).is_err());
        assert_eq!(lexicon.keyword("kalau"), None);
        assert_eq!(lexicon.keyword("if"), Some(TokenKind::If));
    }
}
