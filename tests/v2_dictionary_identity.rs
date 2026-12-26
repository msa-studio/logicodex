//! PR-09: embedded default dictionary (DIC-1) and V2 identity harness (V2-1).
//!
//! CLI pins for dictionary loading: the default dictionary is built into the
//! compiler, and `--dict` still overrides it.

use logicodex::lexer::{Lexer, Lexicon, TokenKind};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_v2_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn check_in(cwd: &Path, args: &[&Path]) -> Output {
    Command::new(bin())
        .arg("check")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn logicodex check")
}

/// A dictionary identical to the shipped one except that LET also answers to
/// `CIPTA`; used to prove `--dict` selects the lexicon actually in effect.
fn custom_dictionary(dir: &Path) -> PathBuf {
    let shipped = std::fs::read_to_string(repo_root().join("dict/core_map.json"))
        .expect("read shipped dictionary");
    let patched = shipped.replacen("\"primary_ms\": \"BINA\"", "\"primary_ms\": \"CIPTA\"", 1);
    assert_ne!(shipped, patched, "LET primary_ms marker must exist");
    let path = dir.join("custom_map.json");
    std::fs::write(&path, patched).expect("write custom dictionary");
    path
}

#[test]
fn default_dictionary_works_from_repo_root() {
    let dir = scratch_dir("root_default");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let out = check_in(&repo_root(), &[&src]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn explicit_dict_override_selects_the_given_lexicon() {
    let dir = scratch_dir("override");
    let dict = custom_dictionary(&dir);
    let src = dir.join("custom.ldx");
    std::fs::write(&src, "CIPTA x: I32 = 1;\nPAPAR x;\n").unwrap();

    let with_override = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        with_override.status.success(),
        "{}",
        String::from_utf8_lossy(&with_override.stderr)
    );

    let with_default = check_in(&repo_root(), &[&src]);
    assert!(
        !with_default.status.success(),
        "CIPTA must be unknown under the default dictionary"
    );
}

#[test]
fn explicit_dict_path_works_from_another_directory() {
    let dir = scratch_dir("other_cwd_explicit");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let dict = repo_root().join("dict/core_map.json");
    let out = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn missing_explicit_dict_is_an_error() {
    let dir = scratch_dir("missing_dict");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\n").unwrap();
    let missing = dir.join("nope.json");
    let out = check_in(&dir, &[&src, Path::new("--dict"), &missing]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("nope.json"));
}

#[test]
fn embedded_default_dictionary_works_from_another_directory() {
    let dir = scratch_dir("other_cwd_default");
    let src = dir.join("a.ldx");
    std::fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").unwrap();
    let out = check_in(&dir, &[&src]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const FROZEN_LEGACY_ALIASES: &str = r#"# Frozen from the former default_aliases() before Card 2 moved the word list.
# Each row is: spelling<TAB>TokenKind.
MULA	Start
START	Start
BEGIN	Start
begin	Start
{	Start
TAMAT	End
END	End
end	End
}	End
BINA	Let
let	Let
CREATE	Let
const	Const
TETAP	Const
MUTASI	Mut
mut	Mut
MUTABLE	Mut
JIKA	If
if	If
IF	If
MAKA	Then
then	Then
THEN	Then
MELAINKAN	Else
JIKALAU_TIDAK	Else
else	Else
ELSE	Else
SELAGI	While
selagi	While
while	While
WHILE	While
ULANG	Loop
ulang	Loop
loop	Loop
LOOP	Loop
HENTI	Break
henti	Break
break	Break
BREAK	Break
TERUS	Continue
LANGKAU	Continue
langkau	Continue
continue	Continue
CONTINUE	Continue
PAPAR	Print
print	Print
PERKAKASAN	Hardware
KAWASAN_PERKAKAS	Hardware
hw	Hardware
HARDWARE	Hardware
ZON_PERKAKASAN	HwZone
hw_unsafe	HwZone
HW_ZONE	HwZone
ALAMAT	Address
addr	Address
ADDRESS	Address
GUNA	Use
use	Use
import	Use
IMPORT	Use
AWAM	Public
public	Public
PUBLIC	Public
FUNGSI	Fn
fn	Fn
FUNCTION	Fn
function	Fn
test	Test
PULANG	Return
return	Return
RETURN	Return
PAUTAN	Ffi
ffi	Ffi
FOREIGN_INTERFACE	Ffi
C_LUAR	CInterop
c	CInterop
C_LEGACY	CInterop
SUMBER	Resource
resource	Resource
RESOURCE	Resource
LEPAS	Drop
drop	Drop
DROP	Drop
INOUT	Inout
UBAH	Inout
SINK	Sink
AMBIL	Sink
CONSUME	Sink
AS	As
SEBAGAI	As
as	As
BERISIKO	Unsafe
berisiko	Unsafe
unsafe	Unsafe
UNSAFE	Unsafe
LUAR	Extern
luar	Extern
extern	Extern
EXTERN	Extern
BENTUK	Struct
bentuk	Struct
struct	Struct
STRUCT	Struct
PILIHAN	Enum
pilihan	Enum
enum	Enum
ENUM	Enum
BENAR	True
benar	True
true	True
SALAH	False
PALSU	False
palsu	False
false	False
I32	TypeI32
i32	TypeI32
INT32	TypeI32
I64	TypeI64
U16	TypeU16
u16	TypeU16
U32	TypeU32
u32	TypeU32
UINT32	TypeU32
I8	TypeI8
i8	TypeI8
INT8	TypeI8
I16	TypeI16
i16	TypeI16
INT16	TypeI16
U8	TypeU8
u8	TypeU8
UINT8	TypeU8
U64	TypeU64
u64	TypeU64
UINT64	TypeU64
TEKS	TypeStr
str	TypeStr
STRING	TypeStr
F32	TypeF32
F64	TypeF64
Bool	TypeBool
BOOL	TypeBool
PTR	Ptr
ptr	Ptr
BUFFER	Buffer
Buffer	Buffer
buffer	Buffer
RESULT	Result
Result	Result
result	Result
OK	Ok
Ok	Ok
ok	Ok
ERR	Err
Err	Err
err	Err
MATCH	Match
Match	Match
match	Match
_	Underscore
FILE_HANDLE	FileHandle
FileHandle	FileHandle
file_handle	FileHandle
ACTOR	Actor
Actor	Actor
actor	Actor
CHANNEL	Channel
Channel	Channel
channel	Channel
SPAWN	Spawn
Spawn	Spawn
spawn	Spawn
SEND	Send
Send	Send
send	Send
RECV	Recv
Recv	Recv
recv	Recv
JOIN	Join
Join	Join
join	Join
TRY_SEND	TrySend
TrySend	TrySend
try_send	TrySend
TRY_RECV	TryRecv
TryRecv	TryRecv
try_recv	TryRecv
YIELD	Yield
Yield	Yield
yield	Yield
SLEEP	Sleep
Sleep	Sleep
sleep	Sleep
SERVICE	Service
Service	Service
service	Service
PORT	Port
Port	Port
port	Port
POLICY	Policy
Policy	Policy
policy	Policy
HANDLER	Handler
Handler	Handler
handler	Handler
BLOCK	Block
Block	Block
block	Block
DROP_OLDEST	DropOldest
DropOldest	DropOldest
drop_oldest	DropOldest
OPEN	Open
Open	Open
open	Open
CLOSE	Close
Close	Close
close	Close
READ	Read
Read	Read
read	Read
WRITE	Write
Write	Write
write	Write
SEEK	Seek
Seek	Seek
seek	Seek
.	Dot
=	Assign
+	Plus
-	Minus
*	Star
/	Slash
%	Modulo
&&	And
dan	And
DAN	And
AND	And
||	Or
atau	Or
ATAU	Or
OR	Or
bit_dan	BitAnd
DAN_BIT	BitAnd
&	BitAnd
BIT_AND	BitAnd
bit_atau	BitOr
ATAU_BIT	BitOr
|	BitOr
BIT_OR	BitOr
bit_xor	BitXor
XOR_BIT	BitXor
^	BitXor
BIT_XOR	BitXor
<<	ShiftL
anjak_kiri	ShiftL
ANJAK_KIRI	ShiftL
SHIFT_L	ShiftL
>>	ShiftR
anjak_kanan	ShiftR
ANJAK_KANAN	ShiftR
SHIFT_R	ShiftR
>=	GreaterEqual
>	Greater
<=	LessEqual
<	Less
==	EqualEqual
!	Bang
!=	BangEqual
(	LeftParen
)	RightParen
[	LeftBracket
]	RightBracket
{	LeftBrace
}	RightBrace
:	Colon
;	Semicolon
,	Comma
->	Arrow
=>	ArrowFat
"#;

fn frozen_legacy_aliases() -> Vec<(String, TokenKind)> {
    FROZEN_LEGACY_ALIASES
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (spelling, identity) = line.split_once('\t').expect("legacy alias row");
            let mut normalized = String::new();
            for (index, character) in identity.chars().enumerate() {
                if character.is_uppercase() && index != 0 {
                    normalized.push('_');
                }
                normalized.push(character.to_ascii_uppercase());
            }
            if let Some(type_identity) = normalized.strip_prefix("TYPE_") {
                normalized = type_identity.to_string();
            }
            (
                spelling.to_string(),
                TokenKind::try_from(match identity {
                    "Break" => "LOOP_BREAK",
                    "Continue" => "LOOP_CONTINUE",
                    _other => normalized.as_str().trim_start_matches("TYPE_"),
                })
                .expect("known frozen token identity"),
            )
        })
        .collect()
}

#[test]
fn dictionary_matches_frozen_legacy_inventory_independent_of_storage_section() {
    let frozen = frozen_legacy_aliases();
    let mut expected_by_spelling = HashMap::new();
    for (spelling, kind) in &frozen {
        expected_by_spelling
            .entry(spelling.clone())
            .or_insert(*kind);
    }
    let raw = fs::read_to_string(repo_root().join("dict/core_map.json")).expect("read dictionary");
    let json: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
    assert!(json.get("compatibility_aliases").is_none());
    let mut actual = Vec::new();
    for (identity, entry) in json["tokens"].as_object().expect("tokens object") {
        let kind = TokenKind::try_from(identity.as_str()).expect("known token identity");
        for spelling in std::iter::once(&entry["expert"])
            .chain(std::iter::once(&entry["primary_ms"]))
            .chain(entry["aliases"].as_array().expect("token aliases"))
        {
            actual.push((
                spelling
                    .as_str()
                    .expect("string token spelling")
                    .to_string(),
                kind,
            ));
        }
    }
    actual.sort_by_key(|(spelling, kind)| (spelling.clone(), format!("{kind:?}")));
    actual.dedup();
    actual.retain(|(spelling, _)| expected_by_spelling.contains_key(spelling));
    actual.sort_by_key(|(spelling, kind)| (spelling.clone(), format!("{kind:?}")));
    let mut expected: Vec<_> = expected_by_spelling.into_iter().collect();
    expected.sort_by_key(|(spelling, kind)| (spelling.clone(), format!("{kind:?}")));
    assert_eq!(
        actual, expected,
        "dictionary aliases drifted from legacy inventory"
    );

    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let mut effective = HashMap::new();
    for (spelling, kind) in frozen {
        effective.entry(spelling).or_insert(kind);
    }
    for (spelling, expected_kind) in effective {
        let tokens = Lexer::new(&spelling, &lexicon)
            .tokenize()
            .expect("compatibility spelling lexes");
        assert_eq!(tokens[0].kind, expected_kind, "wrong kind for {spelling}");
    }
}

#[test]
fn embedded_dictionary_matches_shipped_file_token_for_token() {
    let dir = scratch_dir("embedded_identity");
    let src = dir.join("a.ldx");
    std::fs::write(
        &src,
        "FUNGSI f(a: I64) -> I64 MULA PULANG a + 1; TAMAT\nBINA t: TEKS[8] = \"x\";\nPAPAR teks_panjang(t);\n",
    )
    .unwrap();
    let tokens = |extra: &[&Path]| {
        let out = Command::new(bin())
            .arg("tokens")
            .arg(&src)
            .args(extra)
            .current_dir(&dir)
            .output()
            .expect("spawn logicodex tokens");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let shipped = repo_root().join("dict/core_map.json");
    let embedded = tokens(&[]);
    assert!(!embedded.is_empty());
    assert_eq!(embedded, tokens(&[Path::new("--dict"), &shipped]));
}

fn ldx_files(root: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).expect("read repository directory") {
        let path = entry.expect("read directory entry").path();
        if path.file_name().and_then(|name| name.to_str()) == Some("target") {
            continue;
        }
        if path.is_dir() {
            ldx_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("ldx") {
            out.push(path);
        }
    }
}

#[test]
fn frozen_dictionary_inventory_is_lexically_complete() {
    let mut frozen = HashMap::new();
    for (spelling, kind) in frozen_legacy_aliases() {
        frozen.entry(spelling).or_insert(kind);
    }
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    for (spelling, expected_kind) in frozen {
        let tokens = Lexer::new(&spelling, &lexicon)
            .tokenize()
            .expect("compatibility spelling lexes");
        assert_eq!(
            tokens[0].kind, expected_kind,
            "unregistered or wrong alias {spelling}"
        );
    }
}

#[test]
fn repository_ldx_token_stream_is_identical_for_embedded_and_file_dictionary() {
    let embedded = Lexicon::embedded().expect("embedded dictionary");
    let shipped =
        Lexicon::from_path(&repo_root().join("dict/core_map.json")).expect("shipped dictionary");
    let mut files = Vec::new();
    ldx_files(&repo_root(), &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "repository corpus must contain .ldx files"
    );
    for path in files {
        let source = fs::read_to_string(&path).expect("read corpus source");
        let embedded_tokens = Lexer::new(&source, &embedded).tokenize();
        let shipped_tokens = Lexer::new(&source, &shipped).tokenize();
        match (embedded_tokens, shipped_tokens) {
            (Ok(left), Ok(right)) => {
                assert_eq!(left, right, "token stream changed for {}", path.display())
            }
            (Err(left), Err(right)) => assert_eq!(
                left.to_string(),
                right.to_string(),
                "lex error changed for {}",
                path.display()
            ),
            (left, right) => panic!(
                "dictionary changed lexing for {}: {left:?} vs {right:?}",
                path.display()
            ),
        }
    }
}

#[test]
fn overlay_keyword_replaces_embedded_identifier_alias() {
    let dir = scratch_dir("reverse_collision");
    let dict = dir.join("collision.json");
    fs::write(
        &dict,
        r#"{"schema_version":"2","tokens":{"PRINT":{"expert":"teks_panjang","primary_ms":"teks_panjang","aliases":[]}}}"#,
    )
    .expect("write keyword overlay");
    let lexicon = Lexicon::from_path(&dict).expect("keyword overlay loads");
    let tokens = Lexer::new("teks_panjang", &lexicon)
        .tokenize()
        .expect("keyword overlay lexes");
    assert_eq!(tokens[0].kind, TokenKind::Print);
}

#[test]
fn overlay_identifier_replaces_embedded_keyword() {
    let dir = scratch_dir("forward_collision");
    let dict = dir.join("collision.json");
    fs::write(
        &dict,
        r#"{"schema_version":"2","tokens":{},"identifiers":{"text_len":{"canonical":"text_len","primary_ms":"UJI","aliases":[]}}}"#,
    )
    .expect("write identifier overlay");
    let lexicon = Lexicon::from_path(&dict).expect("identifier overlay loads");
    let tokens = Lexer::new("UJI", &lexicon)
        .tokenize()
        .expect("identifier overlay lexes");
    assert_eq!(tokens[0].kind, TokenKind::Identifier);
    assert_eq!(tokens[0].lexeme, "text_len");
}

#[test]
fn collision_inside_user_dictionary_remains_an_error() {
    let dir = scratch_dir("own_file_collision");
    let dict = dir.join("collision.json");
    fs::write(
        &dict,
        r#"{"schema_version":"2","tokens":{"PRINT":{"expert":"COLLIDE","primary_ms":"COLLIDE","aliases":[]}},"identifiers":{"text_len":{"canonical":"text_len","primary_ms":"COLLIDE","aliases":[]}}}"#,
    )
    .expect("write colliding dictionary");
    let err = Lexicon::from_path(&dict).expect_err("own-file collision must fail");
    assert!(err.to_string().contains("COLLIDE"), "{err}");
}

#[test]
fn one_token_dictionary_overlay_keeps_embedded_words_and_imports() {
    let dir = scratch_dir("one_token_overlay");
    let dict = dir.join("one_token.json");
    fs::write(
        &dict,
        r#"{"schema_version":"2","tokens":{"LET":{"expert":"CIPTA","primary_ms":"CIPTA","aliases":[]}}}"#,
    )
    .expect("write one-token dictionary");
    let src = dir.join("main.ldx");
    fs::write(&src, "BINA x: I32 = 1;\nPAPAR x;\n").expect("write ordinary source");
    let ordinary = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        ordinary.status.success(),
        "{}",
        String::from_utf8_lossy(&ordinary.stderr)
    );

    fs::write(
        dir.join("math.ldx"),
        "public function add(a: I64, b: I64) -> I64 begin\nreturn a + b;\nend\n",
    )
    .expect("write imported module");
    fs::write(&src, "import math;\nPAPAR math.add(2, 3);\n").expect("write importing source");
    let imported = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        imported.status.success(),
        "{}",
        String::from_utf8_lossy(&imported.stderr)
    );

    fs::write(&src, "CIPTA x: I32 = 1;\nPAPAR x;\n").expect("write overlay spelling");
    let overlay = check_in(&dir, &[&src, Path::new("--dict"), &dict]);
    assert!(
        overlay.status.success(),
        "{}",
        String::from_utf8_lossy(&overlay.stderr)
    );
}

// ---------------------------------------------------------------------------
// V2-1: Malay-twin identity harness.
//
// For every corpus program (`examples/` + `tests/fixtures/v2/`) a Malay twin is
// generated from the dictionary reverse map (canonical keyword/identifier ->
// `primary_ms`) and must give the same AST dump and HIR dump as the original.
// Spans are masked in the dumps: Malay spellings change column widths by
// design, and spans are not part of the language meaning being compared.
// ---------------------------------------------------------------------------

use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;
use std::collections::HashMap;

/// Reverse map from English spellings to the primary Malay spelling.
struct MalayMap {
    words: HashMap<String, String>,
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

impl MalayMap {
    fn from_dictionary() -> Self {
        let raw = std::fs::read_to_string(repo_root().join("dict/core_map.json"))
            .expect("read shipped dictionary");
        let dict: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
        let mut words: HashMap<String, String> = HashMap::new();
        let mut add = |english: &str, malay: &str| {
            if !is_word(english) || !is_word(malay) || english.eq_ignore_ascii_case(malay) {
                return;
            }
            let previous = words.insert(english.to_ascii_uppercase(), malay.to_string());
            assert!(
                previous.is_none() || previous.as_deref() == Some(malay),
                "ambiguous reverse mapping for {english}"
            );
        };
        for entry in dict["tokens"].as_object().expect("tokens").values() {
            let malay = entry["primary_ms"].as_str().expect("primary_ms");
            add(entry["expert"].as_str().expect("expert"), malay);
            for alias in entry["aliases"].as_array().expect("aliases") {
                add(alias.as_str().expect("alias"), malay);
            }
        }
        let mut identifiers: HashMap<String, String> = HashMap::new();
        for entry in dict["identifiers"]
            .as_object()
            .expect("identifiers")
            .values()
        {
            identifiers.insert(
                entry["canonical"].as_str().expect("canonical").to_string(),
                entry["primary_ms"]
                    .as_str()
                    .expect("primary_ms")
                    .to_string(),
            );
        }
        let mut map = Self { words };
        // Identifier canonical names are case-sensitive; keep them apart from
        // the case-insensitive keyword words by prefixing the key.
        for (canonical, malay) in identifiers {
            map.words.insert(format!("id:{canonical}"), malay);
        }
        map
    }

    fn malay_for(&self, kind: TokenKind, lexeme: &str) -> Option<&str> {
        let key = if kind == TokenKind::Identifier {
            format!("id:{lexeme}")
        } else {
            lexeme.to_ascii_uppercase()
        };
        self.words.get(&key).map(String::as_str)
    }
}

/// Rewrites every English keyword/identifier token into its Malay spelling,
/// leaving literals, symbols, comments and user identifiers untouched.
fn malay_twin(source: &str, map: &MalayMap, lexicon: &Lexicon) -> String {
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex corpus");
    let mut lines: Vec<Vec<char>> = source.split('\n').map(|l| l.chars().collect()).collect();
    for token in tokens.iter().rev() {
        let Some(malay) = map.malay_for(token.kind, &token.lexeme) else {
            continue;
        };
        let line = &mut lines[token.line - 1];
        let start = token.column - 1;
        let end = start + token.lexeme.chars().count();
        let found: String = line[start..end].iter().collect();
        assert_eq!(
            found, token.lexeme,
            "token position drift at {}:{}",
            token.line, token.column
        );
        line.splice(start..end, malay.chars());
    }
    lines
        .into_iter()
        .map(|l| l.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Removes every `Span { .. }` payload from a `{:?}` dump.
fn mask_spans(dump: &str) -> String {
    let mut out = String::new();
    let mut rest = dump;
    while let Some(at) = rest.find("Span { ") {
        out.push_str(&rest[..at]);
        out.push_str("Span");
        let close = rest[at..].find('}').expect("unterminated Span dump");
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

/// Canonical (span-masked) AST and HIR dumps for one source text.
fn dumps(source: &str, lexicon: &Lexicon) -> (String, String) {
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let ast = mask_spans(&format!("{program:?}"));
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let hir = lowering.lower_program(program).expect("lower to HIR");
    (ast, mask_spans(&format!("{hir:?}")))
}

fn corpus(dir: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo_root().join(dir))
        .expect("read corpus dir")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("ldx"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "empty corpus {dir}");
    files
}

#[test]
fn mask_spans_removes_only_span_payloads() {
    let dump = "Let { name: \"a\", span: Span { file_id: FileId(0), start_line: 1 }, n: 2 }";
    assert_eq!(mask_spans(dump), "Let { name: \"a\", span: Span, n: 2 }");
}

#[test]
fn malay_twin_rewrites_keywords_and_builtin_identifiers() {
    let map = MalayMap::from_dictionary();
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let twin = malay_twin(
        "let x: I32 = 1;\nprint text_len(s); // let\n",
        &map,
        &lexicon,
    );
    assert_eq!(twin, "BINA x: I32 = 1;\nPAPAR teks_panjang(s); // let\n");
}

#[test]
fn every_corpus_program_and_its_malay_twin_have_identical_ast_and_hir() {
    let map = MalayMap::from_dictionary();
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let mut checked = 0;
    let mut changed_twins = 0;
    for path in corpus("tests/fixtures/v2")
        .into_iter()
        .chain(corpus("examples"))
    {
        let source = std::fs::read_to_string(&path).expect("read corpus file");
        let twin = malay_twin(&source, &map, &lexicon);
        if path.starts_with(repo_root().join("tests/fixtures/v2")) {
            assert_ne!(
                source,
                twin,
                "{} twin must differ from its English source",
                path.display()
            );
        }
        changed_twins += usize::from(source != twin);
        let original = dumps(&source, &lexicon);
        let malay = dumps(&twin, &lexicon);
        assert_eq!(
            original.0,
            malay.0,
            "AST dump differs for {}",
            path.display()
        );
        assert_eq!(
            original.1,
            malay.1,
            "HIR dump differs for {}",
            path.display()
        );
        checked += 1;
    }
    assert!(checked >= 6 + 1, "corpus too small: {checked}");
    assert!(changed_twins >= 6, "too few real twins: {changed_twins}");
}

#[test]
fn identity_check_detects_a_semantic_difference() {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let one = dumps("LET x: I32 = 1;\nPRINT x;\n", &lexicon);
    let two = dumps("LET x: I32 = 2;\nPRINT x;\n", &lexicon);
    assert!(!one.0.is_empty() && !one.1.is_empty());
    assert_ne!(one.0, two.0);
    assert_ne!(one.1, two.1);
}
