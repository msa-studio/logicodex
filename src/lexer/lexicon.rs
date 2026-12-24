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
        Self::from_json(&raw, &path.display().to_string())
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
                        );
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
                        );
                    }
                }
            }
        }
        for (lexeme, kind) in default_aliases() {
            if lexeme.chars().all(|c| !c.is_alphanumeric() && c != '_') || *lexeme == "->" {
                symbolic_lexemes.push(lexeme.to_string());
            }
            lexeme_to_kind.entry(lexeme.to_string()).or_insert(*kind);
        }
        symbolic_lexemes.sort_by_key(|s| std::cmp::Reverse(s.len()));
        symbolic_lexemes.dedup();
        let mut identifier_aliases = HashMap::new();
        for entry in map.identifiers.into_values() {
            for alias in std::iter::once(entry.primary_ms).chain(entry.aliases) {
                if lexeme_to_kind.contains_key(&alias) {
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

    fn register_lexeme(
        lexeme_to_kind: &mut HashMap<String, TokenKind>,
        symbolic_lexemes: &mut Vec<String>,
        lexeme: String,
        kind: TokenKind,
    ) {
        if lexeme.chars().all(|c| !c.is_alphanumeric() && c != '_') || lexeme == "->" {
            symbolic_lexemes.push(lexeme.clone());
        }
        lexeme_to_kind.insert(lexeme, kind);
    }

    pub(super) fn keyword(&self, text: &str) -> Option<TokenKind> {
        self.lexeme_to_kind.get(text).copied()
    }

    pub(super) fn identifier_alias(&self, text: &str) -> Option<&str> {
        self.identifier_aliases.get(text).map(String::as_str)
    }
}

// D-MOD-5 (OD-MOD-BC-A-MOD-1): kept unchanged during MOD-BC. Moving these aliases into dict/ is a post-MOD-BC behaviour change (it affects --dict overrides) and needs its own owner decision.
fn default_aliases() -> &'static [(&'static str, TokenKind)] {
    &[
        ("MULA", TokenKind::Start),
        ("START", TokenKind::Start),
        ("BEGIN", TokenKind::Start),
        ("begin", TokenKind::Start),
        ("{", TokenKind::Start),
        ("TAMAT", TokenKind::End),
        ("END", TokenKind::End),
        ("end", TokenKind::End),
        ("}", TokenKind::End),
        ("BINA", TokenKind::Let),
        ("let", TokenKind::Let),
        ("CREATE", TokenKind::Let),
        ("const", TokenKind::Const),
        ("TETAP", TokenKind::Const),
        ("MUTASI", TokenKind::Mut),
        ("mut", TokenKind::Mut),
        ("MUTABLE", TokenKind::Mut),
        ("JIKA", TokenKind::If),
        ("if", TokenKind::If),
        ("IF", TokenKind::If),
        ("MAKA", TokenKind::Then),
        ("then", TokenKind::Then),
        ("THEN", TokenKind::Then),
        ("MELAINKAN", TokenKind::Else),
        ("JIKALAU_TIDAK", TokenKind::Else),
        ("else", TokenKind::Else),
        ("ELSE", TokenKind::Else),
        ("SELAGI", TokenKind::While),
        ("selagi", TokenKind::While),
        ("while", TokenKind::While),
        ("WHILE", TokenKind::While),
        ("ULANG", TokenKind::Loop),
        ("ulang", TokenKind::Loop),
        ("loop", TokenKind::Loop),
        ("LOOP", TokenKind::Loop),
        ("HENTI", TokenKind::Break),
        ("henti", TokenKind::Break),
        ("break", TokenKind::Break),
        ("BREAK", TokenKind::Break),
        ("TERUS", TokenKind::Continue),
        ("LANGKAU", TokenKind::Continue),
        ("langkau", TokenKind::Continue),
        ("continue", TokenKind::Continue),
        ("CONTINUE", TokenKind::Continue),
        ("PAPAR", TokenKind::Print),
        ("print", TokenKind::Print),
        ("PERKAKASAN", TokenKind::Hardware),
        ("KAWASAN_PERKAKAS", TokenKind::Hardware),
        ("hw", TokenKind::Hardware),
        ("HARDWARE", TokenKind::Hardware),
        ("ZON_PERKAKASAN", TokenKind::HwZone),
        ("hw_unsafe", TokenKind::HwZone),
        ("HW_ZONE", TokenKind::HwZone),
        ("ALAMAT", TokenKind::Address),
        ("addr", TokenKind::Address),
        ("ADDRESS", TokenKind::Address),
        ("GUNA", TokenKind::Use),
        ("use", TokenKind::Use),
        ("import", TokenKind::Use),
        ("IMPORT", TokenKind::Use),
        ("AWAM", TokenKind::Public),
        ("public", TokenKind::Public),
        ("PUBLIC", TokenKind::Public),
        ("FUNGSI", TokenKind::Fn),
        ("fn", TokenKind::Fn),
        ("FUNCTION", TokenKind::Fn),
        ("function", TokenKind::Fn),
        ("test", TokenKind::Test),
        ("PULANG", TokenKind::Return),
        ("return", TokenKind::Return),
        ("RETURN", TokenKind::Return),
        ("PAUTAN", TokenKind::Ffi),
        ("ffi", TokenKind::Ffi),
        ("FOREIGN_INTERFACE", TokenKind::Ffi),
        ("C_LUAR", TokenKind::CInterop),
        ("c", TokenKind::CInterop),
        ("C_LEGACY", TokenKind::CInterop),
        ("SUMBER", TokenKind::Resource),
        ("resource", TokenKind::Resource),
        ("RESOURCE", TokenKind::Resource),
        ("LEPAS", TokenKind::Drop),
        ("drop", TokenKind::Drop),
        ("DROP", TokenKind::Drop),
        ("INOUT", TokenKind::Inout),
        ("UBAH", TokenKind::Inout),
        ("SINK", TokenKind::Sink),
        ("AMBIL", TokenKind::Sink),
        ("CONSUME", TokenKind::Sink),
        ("AS", TokenKind::As),
        ("SEBAGAI", TokenKind::As),
        ("as", TokenKind::As),
        ("BERISIKO", TokenKind::Unsafe),
        ("berisiko", TokenKind::Unsafe),
        ("unsafe", TokenKind::Unsafe),
        ("UNSAFE", TokenKind::Unsafe),
        ("LUAR", TokenKind::Extern),
        ("luar", TokenKind::Extern),
        ("extern", TokenKind::Extern),
        ("EXTERN", TokenKind::Extern),
        ("BENTUK", TokenKind::Struct),
        ("bentuk", TokenKind::Struct),
        ("struct", TokenKind::Struct),
        ("STRUCT", TokenKind::Struct),
        ("PILIHAN", TokenKind::Enum),
        ("pilihan", TokenKind::Enum),
        ("enum", TokenKind::Enum),
        ("ENUM", TokenKind::Enum),
        ("BENAR", TokenKind::True),
        ("benar", TokenKind::True),
        ("true", TokenKind::True),
        ("SALAH", TokenKind::False),
        ("PALSU", TokenKind::False),
        ("palsu", TokenKind::False),
        ("false", TokenKind::False),
        ("I32", TokenKind::TypeI32),
        ("i32", TokenKind::TypeI32),
        ("INT32", TokenKind::TypeI32),
        ("I64", TokenKind::TypeI64),
        ("U16", TokenKind::TypeU16),
        ("u16", TokenKind::TypeU16),
        ("U32", TokenKind::TypeU32),
        ("u32", TokenKind::TypeU32),
        ("UINT32", TokenKind::TypeU32),
        ("I8", TokenKind::TypeI8),
        ("i8", TokenKind::TypeI8),
        ("INT8", TokenKind::TypeI8),
        ("I16", TokenKind::TypeI16),
        ("i16", TokenKind::TypeI16),
        ("INT16", TokenKind::TypeI16),
        ("U8", TokenKind::TypeU8),
        ("u8", TokenKind::TypeU8),
        ("UINT8", TokenKind::TypeU8),
        ("U64", TokenKind::TypeU64),
        ("u64", TokenKind::TypeU64),
        ("UINT64", TokenKind::TypeU64),
        ("TEKS", TokenKind::TypeStr),
        ("str", TokenKind::TypeStr),
        ("STRING", TokenKind::TypeStr),
        ("F32", TokenKind::TypeF32),
        ("F64", TokenKind::TypeF64),
        ("Bool", TokenKind::TypeBool),
        ("BOOL", TokenKind::TypeBool),
        ("PTR", TokenKind::Ptr),
        ("ptr", TokenKind::Ptr),
        ("BUFFER", TokenKind::Buffer),
        ("Buffer", TokenKind::Buffer),
        ("buffer", TokenKind::Buffer),
        ("RESULT", TokenKind::Result),
        ("Result", TokenKind::Result),
        ("result", TokenKind::Result),
        ("OK", TokenKind::Ok),
        ("Ok", TokenKind::Ok),
        ("ok", TokenKind::Ok),
        ("ERR", TokenKind::Err),
        ("Err", TokenKind::Err),
        ("err", TokenKind::Err),
        ("MATCH", TokenKind::Match),
        ("Match", TokenKind::Match),
        ("match", TokenKind::Match),
        ("_", TokenKind::Underscore),
        ("FILE_HANDLE", TokenKind::FileHandle),
        ("FileHandle", TokenKind::FileHandle),
        ("file_handle", TokenKind::FileHandle),
        ("ACTOR", TokenKind::Actor),
        ("Actor", TokenKind::Actor),
        ("actor", TokenKind::Actor),
        ("CHANNEL", TokenKind::Channel),
        ("Channel", TokenKind::Channel),
        ("channel", TokenKind::Channel),
        ("SPAWN", TokenKind::Spawn),
        ("Spawn", TokenKind::Spawn),
        ("spawn", TokenKind::Spawn),
        ("SEND", TokenKind::Send),
        ("Send", TokenKind::Send),
        ("send", TokenKind::Send),
        ("RECV", TokenKind::Recv),
        ("Recv", TokenKind::Recv),
        ("recv", TokenKind::Recv),
        ("JOIN", TokenKind::Join),
        ("Join", TokenKind::Join),
        ("join", TokenKind::Join),
        ("TRY_SEND", TokenKind::TrySend),
        ("TrySend", TokenKind::TrySend),
        ("try_send", TokenKind::TrySend),
        ("TRY_RECV", TokenKind::TryRecv),
        ("TryRecv", TokenKind::TryRecv),
        ("try_recv", TokenKind::TryRecv),
        ("YIELD", TokenKind::Yield),
        ("Yield", TokenKind::Yield),
        ("yield", TokenKind::Yield),
        ("SLEEP", TokenKind::Sleep),
        ("Sleep", TokenKind::Sleep),
        ("sleep", TokenKind::Sleep),
        ("SERVICE", TokenKind::Service),
        ("Service", TokenKind::Service),
        ("service", TokenKind::Service),
        ("PORT", TokenKind::Port),
        ("Port", TokenKind::Port),
        ("port", TokenKind::Port),
        ("POLICY", TokenKind::Policy),
        ("Policy", TokenKind::Policy),
        ("policy", TokenKind::Policy),
        ("HANDLER", TokenKind::Handler),
        ("Handler", TokenKind::Handler),
        ("handler", TokenKind::Handler),
        ("BLOCK", TokenKind::Block),
        ("Block", TokenKind::Block),
        ("block", TokenKind::Block),
        ("DROP_OLDEST", TokenKind::DropOldest),
        ("DropOldest", TokenKind::DropOldest),
        ("drop_oldest", TokenKind::DropOldest),
        // Note: "Error" sebagai token keyword tak didaftarkan — guna string literal dalam manifest
        ("OPEN", TokenKind::Open),
        ("Open", TokenKind::Open),
        ("open", TokenKind::Open),
        ("CLOSE", TokenKind::Close),
        ("Close", TokenKind::Close),
        ("close", TokenKind::Close),
        ("READ", TokenKind::Read),
        ("Read", TokenKind::Read),
        ("read", TokenKind::Read),
        ("WRITE", TokenKind::Write),
        ("Write", TokenKind::Write),
        ("write", TokenKind::Write),
        ("SEEK", TokenKind::Seek),
        ("Seek", TokenKind::Seek),
        ("seek", TokenKind::Seek),
        (".", TokenKind::Dot),
        ("=", TokenKind::Assign),
        ("+", TokenKind::Plus),
        ("-", TokenKind::Minus),
        ("*", TokenKind::Star),
        ("/", TokenKind::Slash),
        ("%", TokenKind::Modulo),
        ("&&", TokenKind::And),
        ("dan", TokenKind::And),
        ("DAN", TokenKind::And),
        ("AND", TokenKind::And),
        ("||", TokenKind::Or),
        ("atau", TokenKind::Or),
        ("ATAU", TokenKind::Or),
        ("OR", TokenKind::Or),
        ("bit_dan", TokenKind::BitAnd),
        ("DAN_BIT", TokenKind::BitAnd),
        ("&", TokenKind::BitAnd),
        ("BIT_AND", TokenKind::BitAnd),
        ("bit_atau", TokenKind::BitOr),
        ("ATAU_BIT", TokenKind::BitOr),
        ("|", TokenKind::BitOr),
        ("BIT_OR", TokenKind::BitOr),
        ("bit_xor", TokenKind::BitXor),
        ("XOR_BIT", TokenKind::BitXor),
        ("^", TokenKind::BitXor),
        ("BIT_XOR", TokenKind::BitXor),
        ("<<", TokenKind::ShiftL),
        ("anjak_kiri", TokenKind::ShiftL),
        ("ANJAK_KIRI", TokenKind::ShiftL),
        ("SHIFT_L", TokenKind::ShiftL),
        (">>", TokenKind::ShiftR),
        ("anjak_kanan", TokenKind::ShiftR),
        ("ANJAK_KANAN", TokenKind::ShiftR),
        ("SHIFT_R", TokenKind::ShiftR),
        (">=", TokenKind::GreaterEqual),
        (">", TokenKind::Greater),
        ("<=", TokenKind::LessEqual),
        ("<", TokenKind::Less),
        ("==", TokenKind::EqualEqual),
        ("!", TokenKind::Bang),
        ("!=", TokenKind::BangEqual),
        ("(", TokenKind::LeftParen),
        (")", TokenKind::RightParen),
        ("[", TokenKind::LeftBracket),
        ("]", TokenKind::RightBracket),
        ("{", TokenKind::LeftBrace),
        ("}", TokenKind::RightBrace),
        (":", TokenKind::Colon),
        (";", TokenKind::Semicolon),
        (",", TokenKind::Comma),
        ("->", TokenKind::Arrow),
        ("=>", TokenKind::ArrowFat),
    ]
}
