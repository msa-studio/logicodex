//! PR-22: freeze of diagnostic identities (R2 3.5-3.6).
//!
//! `docs/governance/stage-b-diagnostic-identities.json` is the registry of every
//! `DiagnosticCode`, runtime ID, built-in type/variant, capability grant, public
//! diagnostic API item and catalog key at the freeze. Additions need a registry
//! update in the same PR; renames and removals fail here.

#[path = "support/ldx_categories.inc"]
mod ldx;

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate;
use logicodex::span::{Diagnostic, DiagnosticCode, DiagnosticNote, FileId, Severity, Span};
use logicodex::types::TypeRegistry;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const REGISTRY: &str = "docs/governance/stage-b-diagnostic-identities.json";

fn registry() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REGISTRY);
    serde_json::from_str(&fs::read_to_string(path).expect("read registry")).expect("parse registry")
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|v| v.as_str().expect("string").to_string())
        .collect()
}

// Exhaustive on purpose: adding, renaming or removing a variant stops compiling
// here until this table and the registry are updated together.
const ALL: [DiagnosticCode; 44] = [
    DiagnosticCode::ParserUnsupportedFeature,
    DiagnosticCode::UnknownName,
    DiagnosticCode::UnknownFunction,
    DiagnosticCode::UnknownType,
    DiagnosticCode::UnknownEnumVariant,
    DiagnosticCode::EnumTypeMismatch,
    DiagnosticCode::TypeMismatch,
    DiagnosticCode::UnsafeBoundaryViolation,
    DiagnosticCode::FfiBoundaryViolation,
    DiagnosticCode::LayoutError,
    DiagnosticCode::DuplicateDefinition,
    DiagnosticCode::DivisionByZero,
    DiagnosticCode::CallableMetadataIntegrity,
    DiagnosticCode::IndexOutOfBounds,
    DiagnosticCode::UseAfterMove,
    DiagnosticCode::MoveFromMaybeMovedValue,
    DiagnosticCode::InoutArgumentNotLocal,
    DiagnosticCode::InoutAliasConflict,
    DiagnosticCode::MoveOutOfBorrowedParam,
    DiagnosticCode::PartialMoveNotSupported,
    DiagnosticCode::TextCapacityInvalid,
    DiagnosticCode::TextLiteralExceedsCapacity,
    DiagnosticCode::TextCapacityExceeded,
    DiagnosticCode::TextRangeOutOfBounds,
    DiagnosticCode::TextScalarBoundary,
    DiagnosticCode::TextInvalidByte,
    DiagnosticCode::GenericTypeNotInferred,
    DiagnosticCode::GenericInstanceLimit,
    DiagnosticCode::GenericAffineCopy,
    DiagnosticCode::IoUnavailableOnTarget,
    DiagnosticCode::IoCapabilityDenied,
    DiagnosticCode::AffineAcrossActorBoundary,
    DiagnosticCode::LiteralOutOfRange,
    DiagnosticCode::InvalidCast,
    DiagnosticCode::UnsupportedConstruct,
    DiagnosticCode::RuntimeFailureUnavailableOnTarget,
    DiagnosticCode::IntegerDivideByZero,
    DiagnosticCode::ShiftCountNegative,
    DiagnosticCode::PrivateItemAccess,
    DiagnosticCode::NonExhaustiveMatch,
    DiagnosticCode::UnreachableMatchArm,
    DiagnosticCode::ViewPositionForbidden,
    DiagnosticCode::ActorRuntimeFailed,
    DiagnosticCode::StackExhausted,
];

fn exhaustive_guard(code: DiagnosticCode) -> usize {
    use DiagnosticCode as D;
    match code {
        D::ParserUnsupportedFeature
        | D::UnknownName
        | D::UnknownFunction
        | D::UnknownType
        | D::UnknownEnumVariant
        | D::EnumTypeMismatch
        | D::TypeMismatch
        | D::UnsafeBoundaryViolation
        | D::FfiBoundaryViolation
        | D::LayoutError
        | D::DuplicateDefinition
        | D::DivisionByZero
        | D::CallableMetadataIntegrity
        | D::IndexOutOfBounds
        | D::UseAfterMove
        | D::MoveFromMaybeMovedValue
        | D::InoutArgumentNotLocal
        | D::InoutAliasConflict
        | D::MoveOutOfBorrowedParam
        | D::PartialMoveNotSupported
        | D::TextCapacityInvalid
        | D::TextLiteralExceedsCapacity
        | D::TextCapacityExceeded
        | D::TextRangeOutOfBounds
        | D::TextScalarBoundary
        | D::TextInvalidByte
        | D::GenericTypeNotInferred
        | D::GenericInstanceLimit
        | D::GenericAffineCopy
        | D::IoUnavailableOnTarget
        | D::IoCapabilityDenied
        | D::AffineAcrossActorBoundary
        | D::LiteralOutOfRange
        | D::InvalidCast
        | D::UnsupportedConstruct
        | D::RuntimeFailureUnavailableOnTarget
        | D::IntegerDivideByZero
        | D::ShiftCountNegative
        | D::PrivateItemAccess
        | D::NonExhaustiveMatch
        | D::UnreachableMatchArm
        | D::ViewPositionForbidden
        | D::ActorRuntimeFailed
        | D::StackExhausted => ALL.len(),
    }
}

fn code_names() -> Vec<String> {
    ALL.iter().map(|c| format!("{c:?}")).collect()
}

fn own_source() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/diag_identity_freeze.rs"))
        .expect("read own source")
}

// 1. Codes <-> registry, both ways ------------------------------------------------------------

#[test]
fn codes_and_registry_match_exhaustively_both_ways() {
    assert_eq!(exhaustive_guard(ALL[0]), 44);
    let live: BTreeSet<String> = code_names().into_iter().collect();
    assert_eq!(live.len(), ALL.len(), "duplicate in ALL");
    let identities = registry()["identities"]
        .as_array()
        .expect("identities")
        .clone();
    let frozen: Vec<String> = identities
        .iter()
        .map(|i| i["code"].as_str().expect("code").to_string())
        .collect();
    assert_eq!(
        frozen.iter().collect::<BTreeSet<_>>().len(),
        frozen.len(),
        "duplicate registry identity"
    );
    let frozen: BTreeSet<String> = frozen.into_iter().collect();
    let missing: Vec<_> = live.difference(&frozen).collect();
    let stale: Vec<_> = frozen.difference(&live).collect();
    assert!(
        missing.is_empty(),
        "codes missing from the registry (add them in the same PR): {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "registry identities with no live code (rename/removal is forbidden): {stale:?}"
    );
}

#[test]
fn every_identity_names_a_test_here_and_justifies_internal_trigger() {
    let own = own_source();
    for identity in registry()["identities"].as_array().expect("identities") {
        let code = identity["code"].as_str().unwrap();
        let test = identity["test"].as_str().expect("test name");
        assert!(
            own.contains(&format!("fn {test}()")),
            "{code}: registered test `{test}` does not exist"
        );
        match identity["trigger"].as_str().expect("trigger") {
            "source" => {
                assert!(test.starts_with("source_"), "{code}: {test}");
                assert!(
                    identity.get("reason").is_none(),
                    "{code}: source has no reason"
                );
            }
            "internal" => {
                assert!(test.starts_with("internal_"), "{code}: {test}");
                let reason = identity["reason"].as_str().unwrap_or("");
                assert!(!reason.trim().is_empty(), "{code}: internal needs a reason");
            }
            other => panic!("{code}: trigger `{other}`"),
        }
    }
}

// 2. Triggers ---------------------------------------------------------------------------------

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_pr22_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    )
}

fn cli(dir: &Path, args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .current_dir(dir)
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// Diagnostic codes in the CLI's coded records.
fn codes_in(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.strip_prefix("Error: ").unwrap_or(l))
        .filter_map(|l| l.strip_prefix("code: "))
        .map(|c| c.trim().to_string())
        .collect()
}

/// Run `command` over `source`; it must be rejected with exactly one coded
/// record equal to `code`.
fn rejected_with(command: &[&str], source: &str, code: DiagnosticCode) {
    let name = format!("{code:?}");
    let dir = scratch(&name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = cli(&dir, command, &path);
    let text = render(&output);
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{name}: accepted\n{text}");
    // A code may be reported at several sites; the set of codes is exactly one.
    let distinct: BTreeSet<String> = codes_in(&text).into_iter().collect();
    assert_eq!(distinct, BTreeSet::from([name.clone()]), "{name}\n{text}");
}

fn check_rejects(source: &str, code: DiagnosticCode) {
    rejected_with(&["check"], source, code);
}

fn hosted_linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// Compile and run `source`, require the D1 failure action: exit 70 and exactly
/// the emergency record `logicodex-rt:<id>` on stderr, where `<id>` is the
/// registered runtime ID of `code`. Runtime failures only exist on the hosted
/// Linux x86_64 target, so other hosts skip (as the PR-12..PR-18 suites do).
fn runs_with_runtime_id(source: &str, code: DiagnosticCode) {
    runs_with_runtime_id_on("std", source, code);
}

fn runs_with_runtime_id_on(profile: &str, source: &str, code: DiagnosticCode) {
    if !hosted_linux_x86_64() {
        return;
    }
    let id = code.runtime_id().expect("runtime id");
    let name = format!("{code:?}");
    let dir = scratch(&name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let built = cli(
        &dir,
        &[
            "compile",
            "--profile",
            profile,
            "-o",
            dir.join("prog").to_str().unwrap(),
        ],
        &path,
    );
    assert!(built.status.success(), "{name}: {}", render(&built));
    let run = Command::new(dir.join("prog"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(70), "{name}: exit code");
    assert_eq!(
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
        format!("logicodex-rt:{id}\n"),
        "{name}: record"
    );
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

const PERSON: &str = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\n";
const ID_FN: &str = "function id<T>(SINK a: T) -> T begin\n    return a;\nend\n";
const DUP_FN: &str =
    "function dup<T>(SINK a: T) -> T begin\n    let x: T = a;\n    let y: T = a;\n    return y;\nend\n";
const MAYBE: &str = "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n";
const HELLO: &str = "    let s: STR[16] = \"hello\";\n    let d: STR[16] = \"\";\n";
// "a" + U+00E9 (C3 A9): 3 bytes, 2 scalars.
const ACCENT: &str = "    let s: STR[16] = \"a\u{e9}\";\n    let d: STR[16] = \"\";\n";

#[test]
fn source_parser_unsupported_feature() {
    check_rejects(
        &main_fn("    let __ldx_x: I64 = 1;\n    return 1;"),
        DiagnosticCode::ParserUnsupportedFeature,
    );
}

#[test]
fn source_unknown_name() {
    check_rejects(
        &main_fn("    return missing_name;"),
        DiagnosticCode::UnknownName,
    );
}

#[test]
fn source_unknown_function() {
    check_rejects(
        &main_fn("    return missing_fn();"),
        DiagnosticCode::UnknownFunction,
    );
}

#[test]
fn source_unknown_type() {
    check_rejects(
        "function main() -> MissingType begin\n    return 1;\nend\n",
        DiagnosticCode::UnknownType,
    );
}

#[test]
fn source_unknown_enum_variant() {
    check_rejects(
        &format!(
            "enum Status begin\n    Ready;\nend\n{}",
            main_fn("    let s: Status = Status::Missing;\n    return 1;")
        ),
        DiagnosticCode::UnknownEnumVariant,
    );
}

#[test]
fn source_enum_type_mismatch() {
    check_rejects(
        &format!(
            "enum Status begin\n    Ready;\nend\nenum Other begin\n    Ready;\nend\n{}",
            main_fn("    let s: Status = Other::Ready;\n    return 1;")
        ),
        DiagnosticCode::EnumTypeMismatch,
    );
}

#[test]
fn source_type_mismatch() {
    check_rejects(&main_fn("    return true;"), DiagnosticCode::TypeMismatch);
}

#[test]
fn source_unsafe_boundary_violation() {
    check_rejects(
        "function main() -> Unit begin\n    break;\nend\n",
        DiagnosticCode::UnsafeBoundaryViolation,
    );
}

#[test]
fn source_ffi_boundary_violation() {
    check_rejects(
        "function main() begin\nend\nextern \"C\" fn take(s: STR[8]) -> I32;\n",
        DiagnosticCode::FfiBoundaryViolation,
    );
}

#[test]
fn source_layout_error() {
    check_rejects(
        &format!(
            "struct S begin\n    a: I64;\n    a: I64;\nend\n{}",
            main_fn("    return 1;")
        ),
        DiagnosticCode::LayoutError,
    );
}

#[test]
fn source_duplicate_definition() {
    check_rejects(
        "function twice() -> I64 begin\n    return 1;\nend\nfunction twice() -> I64 begin\n    return 2;\nend\n",
        DiagnosticCode::DuplicateDefinition,
    );
}

#[test]
fn source_division_by_zero() {
    check_rejects(
        &main_fn("    return 1 / 0;"),
        DiagnosticCode::DivisionByZero,
    );
}

const ARRAY_PROBE: &str =
    "import core.array;\nfunction probe() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n";

#[test]
fn source_index_out_of_bounds() {
    // Compile time for a constant index; hosted run (runtime ID 1001) otherwise.
    check_rejects(
        &format!("{ARRAY_PROBE}    return xs[3];\nend\nPAPAR probe();\n"),
        DiagnosticCode::IndexOutOfBounds,
    );
    runs_with_runtime_id(
        &format!(
            "{ARRAY_PROBE}    let i: I64 = array_len(xs);\n    return xs[i];\nend\nPAPAR probe();\n"
        ),
        DiagnosticCode::IndexOutOfBounds,
    );
}

#[test]
fn source_use_after_move() {
    check_rejects(
        &main_fn("    let a: STR[8] = \"ab\";\n    let b: STR[8] = a;\n    return text_len(a);"),
        DiagnosticCode::UseAfterMove,
    );
}

#[test]
fn source_move_from_maybe_moved_value() {
    check_rejects(
        &main_fn("    let a: STR[8] = \"ab\";\n    let one: I64 = 1;\n    if one > 0 begin\n        let b: STR[8] = a;\n    end\n    return text_len(a);"),
        DiagnosticCode::MoveFromMaybeMovedValue,
    );
}

#[test]
fn source_inout_argument_not_local() {
    check_rejects(
        &format!(
            "struct Box begin\n    name: STR[8];\nend\n{}",
            main_fn(
                "    let b: Box = Box(\"ab\");\n    text_append(b.name, \"x\");\n    return 0;"
            )
        ),
        DiagnosticCode::InoutArgumentNotLocal,
    );
}

#[test]
fn source_inout_alias_conflict() {
    check_rejects(
        &main_fn("    let t: STR[8] = \"ab\";\n    text_append(t, t);\n    return 0;"),
        DiagnosticCode::InoutAliasConflict,
    );
}

#[test]
fn source_move_out_of_borrowed_param() {
    check_rejects(
        "function f(t: STR[8]) begin\n    let u: STR[8] = t;\nend\nfunction main() begin\nend\n",
        DiagnosticCode::MoveOutOfBorrowedParam,
    );
}

#[test]
fn source_partial_move_not_supported() {
    check_rejects(
        &format!(
            "{PERSON}{}",
            main_fn("    let p: Person = Person(\"ab\", 3);\n    let s: STR[8] = p.name;\n    return text_len(p.name) + text_len(s);")
        ),
        DiagnosticCode::PartialMoveNotSupported,
    );
}

#[test]
fn source_text_capacity_invalid() {
    check_rejects(
        &main_fn("    let s: STR[0] = \"\";\n    return 0;"),
        DiagnosticCode::TextCapacityInvalid,
    );
}

#[test]
fn source_text_literal_exceeds_capacity() {
    check_rejects(
        &main_fn("    let s: STR[2] = \"hello\";\n    return 0;"),
        DiagnosticCode::TextLiteralExceedsCapacity,
    );
}

#[test]
fn source_text_capacity_exceeded() {
    runs_with_runtime_id(
        &main_fn("    let s: STR[4] = \"\";\n    let t: STR[8] = \"abcde\";\n    text_append(s, t);\n    return 0;"),
        DiagnosticCode::TextCapacityExceeded,
    );
}

#[test]
fn source_text_range_out_of_bounds() {
    runs_with_runtime_id(
        &main_fn(&format!(
            "{HELLO}    text_slice(d, s, 3, 1);\n    return 0;"
        )),
        DiagnosticCode::TextRangeOutOfBounds,
    );
}

#[test]
fn source_text_scalar_boundary() {
    runs_with_runtime_id(
        &main_fn(&format!(
            "{ACCENT}    text_slice(d, s, 0, 2);\n    return 0;"
        )),
        DiagnosticCode::TextScalarBoundary,
    );
}

#[test]
fn source_text_invalid_byte() {
    runs_with_runtime_id(
        &main_fn("    let d: STR[4] = \"\";\n    text_push_byte(d, 200);\n    return 0;"),
        DiagnosticCode::TextInvalidByte,
    );
}

#[test]
fn source_integer_divide_by_zero() {
    runs_with_runtime_id(
        &main_fn("    let z: I64 = 0;\n    return 1 / z;"),
        DiagnosticCode::IntegerDivideByZero,
    );
}

#[test]
fn source_shift_count_negative() {
    runs_with_runtime_id(
        &main_fn("    let n: I64 = 0 - 1;\n    return 1 << n;"),
        DiagnosticCode::ShiftCountNegative,
    );
}

#[test]
fn source_actor_runtime_failed() {
    runs_with_runtime_id_on(
        "actor",
        &main_fn("    let ch = Channel::baru(0);\n    return 0;"),
        DiagnosticCode::ActorRuntimeFailed,
    );
}

#[test]
fn source_stack_exhausted() {
    runs_with_runtime_id(
        "function down(n: I64) -> I64 begin\n    let a: [I64; 2] = [n, n];\n    a[n % 2] = down(n + 1);\n    return a[(n + 1) % 2];\nend\nfunction main() -> I64 begin return down(0); end\n",
        DiagnosticCode::StackExhausted,
    );
}

#[test]
fn source_generic_type_not_inferred() {
    check_rejects(
        &format!(
            "{MAYBE}{}",
            main_fn("    let n = Maybe::Nothing;\n    return 0;")
        ),
        DiagnosticCode::GenericTypeNotInferred,
    );
}

#[test]
fn source_generic_instance_limit() {
    let mut body = String::new();
    for n in 1..=257 {
        body.push_str(&format!(
            "    let s{n}: STR[{n}] = \"\";\n    let r{n}: STR[{n}] = id(s{n});\n"
        ));
    }
    body.push_str("    return 0;");
    check_rejects(
        &format!("{ID_FN}{}", main_fn(&body)),
        DiagnosticCode::GenericInstanceLimit,
    );
}

#[test]
fn source_generic_affine_copy() {
    check_rejects(
        &format!(
            "{DUP_FN}{}",
            main_fn("    let s: STR[8] = \"ab\";\n    let t: STR[8] = dup(s);\n    return 0;")
        ),
        DiagnosticCode::GenericAffineCopy,
    );
}

#[test]
fn source_io_unavailable_on_target() {
    let source = main_fn("    let r: Result<I64, IoError> = stdout_write(\"t\");\n    return 0;");
    for target in ["freestanding", "wasm"] {
        rejected_with(
            &[
                "compile",
                "--target",
                target,
                "--object-only",
                "-o",
                "/dev/null",
            ],
            &source,
            DiagnosticCode::IoUnavailableOnTarget,
        );
    }
}

#[test]
fn source_io_capability_denied() {
    check_rejects(
        &main_fn("    let r: Bool = file_exists(\"p\");\n    return 0;"),
        DiagnosticCode::IoCapabilityDenied,
    );
}

#[test]
fn source_affine_across_actor_boundary() {
    check_rejects(
        "BINA ch: Channel<Penghantar, Penerima, I64> = Channel::baru(2);\nBINA t: STR[4] = \"abc\";\nch.send(t);\n",
        DiagnosticCode::AffineAcrossActorBoundary,
    );
}

#[test]
fn source_literal_out_of_range() {
    check_rejects(
        &main_fn("    let x: U8 = 256u8;\n    return 0;"),
        DiagnosticCode::LiteralOutOfRange,
    );
}

#[test]
fn source_private_item_access() {
    let dir = scratch("PrivateItemAccess");
    fs::write(
        dir.join("a.ldx"),
        "function f() -> I64 begin\n    return 7;\nend\n",
    )
    .expect("write module");
    let path = dir.join("main.ldx");
    fs::write(&path, "import a;\nPAPAR a.f();\n").expect("write source");
    let text = render(&cli(&dir, &["check"], &path));
    let _ = fs::remove_dir_all(&dir);
    let distinct: BTreeSet<String> = codes_in(&text).into_iter().collect();
    assert_eq!(
        distinct,
        BTreeSet::from(["PrivateItemAccess".to_string()]),
        "{text}"
    );
}

#[test]
fn source_non_exhaustive_match() {
    check_rejects(
        &main_fn("    let n: I64 = 1;\n    match n begin\n        1 => begin print 1; end\n    end\n    return 0;"),
        DiagnosticCode::NonExhaustiveMatch,
    );
}

#[test]
fn source_unreachable_match_arm() {
    check_rejects(
        &main_fn("    let n: I64 = 1;\n    match n begin\n        _ => begin print 1; end,\n        2 => begin print 2; end\n    end\n    return 0;"),
        DiagnosticCode::UnreachableMatchArm,
    );
}

#[test]
fn source_unsupported_construct() {
    check_rejects(
        &format!(
            "struct P begin x: I64; end\n{}",
            main_fn("    let x = P;\n    return 0;")
        ),
        DiagnosticCode::UnsupportedConstruct,
    );
}

#[test]
fn source_runtime_failure_unavailable_on_target() {
    let source = main_fn("    let a: [I64; 3] = [1, 2, 3];\n    let i: I64 = 1;\n    return a[i];");
    rejected_with(
        &["check", "--target", "wasm"],
        &source,
        DiagnosticCode::RuntimeFailureUnavailableOnTarget,
    );
}

#[test]
fn source_invalid_cast() {
    check_rejects(
        &main_fn("    let a: I64 = 1;\n    let b: Bool = a as Bool;\n    return 0;"),
        DiagnosticCode::InvalidCast,
    );
}

#[test]
fn internal_callable_metadata_integrity() {
    // Test-only fixture on the public path used by cpb2_callable_semantic_consumers:
    // lower a well-formed program, corrupt its frozen callable metadata, validate.
    let source = "function add(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\nfunction main() -> I64 begin\n    PAPAR add(2, 3);\n    return 0;\nend\n";
    let dict = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json");
    let lexicon = Lexicon::from_path(&dict).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowered = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .expect("lower with metadata");
    let add = lowered
        .callable_signatures
        .values()
        .find(|signature| signature.name == "add")
        .expect("frozen metadata for `add`")
        .callable;
    lowered.callable_signatures.remove(&add);

    let diagnostics = semantic_gate::validate_lowered_module(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
    )
    .expect_err("corrupted callable metadata must be rejected");
    let diagnostic = diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::CallableMetadataIntegrity)
        .expect("CallableMetadataIntegrity diagnostic");
    assert_eq!(
        diagnostic.template(),
        "semantic_gate.callable_metadata_missing_or_inconsistent"
    );
}

#[test]
fn source_view_position_forbidden() {
    let name = "ViewPositionForbidden";
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(
        &path,
        main_fn(
            "    let a: [I64; 2] = [1, 2];\n    let s = a;\n    let t: []I64 = s;\n    return 0;",
        ),
    )
    .expect("write source");
    let output = cli(&dir, &["check"], &path);
    let text = render(&output);
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{name}: accepted\n{text}");
    assert!(text.contains("code: LDX-0224"), "{name}\n{text}");
    assert!(
        text.contains("A local variable cannot have the type `[]I64`"),
        "{name}\n{text}"
    );
}

// 3. Runtime IDs ------------------------------------------------------------------------------

#[test]
fn runtime_ids_are_exact_and_never_reused() {
    let registry = registry();
    let expected = [
        (
            1001,
            DiagnosticCode::IndexOutOfBounds,
            DiagnosticCode::INDEX_OUT_OF_BOUNDS_RUNTIME_ID,
        ),
        (
            1002,
            DiagnosticCode::TextCapacityExceeded,
            DiagnosticCode::TEXT_CAPACITY_EXCEEDED_RUNTIME_ID,
        ),
        (
            1003,
            DiagnosticCode::TextRangeOutOfBounds,
            DiagnosticCode::TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID,
        ),
        (
            1004,
            DiagnosticCode::TextScalarBoundary,
            DiagnosticCode::TEXT_SCALAR_BOUNDARY_RUNTIME_ID,
        ),
        (
            1005,
            DiagnosticCode::TextInvalidByte,
            DiagnosticCode::TEXT_INVALID_BYTE_RUNTIME_ID,
        ),
        (
            1006,
            DiagnosticCode::IntegerDivideByZero,
            DiagnosticCode::INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID,
        ),
        (
            1007,
            DiagnosticCode::ShiftCountNegative,
            DiagnosticCode::SHIFT_COUNT_NEGATIVE_RUNTIME_ID,
        ),
        (
            1008,
            DiagnosticCode::ActorRuntimeFailed,
            DiagnosticCode::ACTOR_RUNTIME_FAILED_RUNTIME_ID,
        ),
        (
            1009,
            DiagnosticCode::StackExhausted,
            DiagnosticCode::STACK_EXHAUSTED_RUNTIME_ID,
        ),
    ];
    let listed = registry["runtime_ids"].as_array().expect("runtime_ids");
    assert_eq!(listed.len(), expected.len());
    for (entry, (id, code, constant)) in listed.iter().zip(expected) {
        assert_eq!(entry["id"].as_u64(), Some(id), "{code:?}");
        assert_eq!(entry["code"].as_str(), Some(format!("{code:?}").as_str()));
        assert_eq!(constant, id as u32, "{code:?} constant");
        assert_eq!(code.runtime_id(), Some(id as u32), "{code:?}");
    }
    // Every other code (live and by registry) has no runtime ID, and no ID repeats.
    let with_id: Vec<_> = ALL.iter().filter(|c| c.runtime_id().is_some()).collect();
    assert_eq!(with_id.len(), expected.len());
    let ids: BTreeSet<u32> = ALL.iter().filter_map(|c| c.runtime_id()).collect();
    assert_eq!(ids.len(), expected.len(), "runtime ID reused");
    for identity in registry["identities"].as_array().unwrap() {
        let code = identity["code"].as_str().unwrap();
        let live = ALL.iter().find(|c| format!("{c:?}") == code).unwrap();
        assert_eq!(
            identity["runtime_id"].as_u64().map(|v| v as u32),
            live.runtime_id(),
            "{code}: registry runtime_id"
        );
    }
}

// 4. Built-in types, variants and grants ------------------------------------------------------

fn check_accepts(source: &str, args: &[&str]) -> (bool, String) {
    let dir = scratch("accepts");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let mut command = vec!["check"];
    command.extend_from_slice(args);
    let output = cli(&dir, &command, &path);
    let text = render(&output);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), text)
}

fn variant_use(ty: &str, variant: &str) -> String {
    let (annotation, expr) = match (ty, variant) {
        ("Option", "Some") => ("Option<I64>", "Some(1)".to_string()),
        ("Option", "None") => ("Option<I64>", "None".to_string()),
        ("Result", "Ok") => ("Result<I64, IoError>", "Ok(1)".to_string()),
        ("Result", "Err") => ("Result<I64, IoError>", "Err(IoError::NotFound)".to_string()),
        ("IoError", v) => ("IoError", format!("IoError::{v}")),
        other => panic!("no probe for {other:?}"),
    };
    main_fn(&format!("    let x: {annotation} = {expr};\n    return 0;"))
}

#[test]
fn builtin_types_and_variants_exist() {
    let registry = registry();
    let types = registry["builtin_types"].as_array().expect("builtin_types");
    let names: Vec<_> = types.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Option", "Result", "IoError"]);
    for ty in types {
        let name = ty["name"].as_str().unwrap();
        for variant in strings(&ty["variants"]) {
            let (ok, text) = check_accepts(&variant_use(name, &variant), &[]);
            assert!(ok, "{name}::{variant} is not a built-in variant\n{text}");
        }
    }
    // The probe discriminates: an unknown variant is rejected.
    let (ok, _) = check_accepts(&variant_use("IoError", "NotARealVariant"), &[]);
    assert!(!ok, "unknown IoError variant accepted");
}

#[test]
fn capability_grant_names_are_accepted_by_grant_flag() {
    let grants = strings(&registry()["capability_grants"]);
    assert_eq!(grants, ["console", "storage.read", "storage.write"]);
    let program = main_fn("    return 0;");
    for grant in &grants {
        let (ok, text) = check_accepts(&program, &["--grant", grant]);
        assert!(ok, "--grant {grant} rejected\n{text}");
    }
    let (ok, text) = check_accepts(&program, &["--grant", "not.a.grant"]);
    assert!(!ok && text.contains("unknown capability"), "{text}");
}

// 5. Diagnostic API ---------------------------------------------------------------------------

/// Compiles and runs one public item of the #171 diagnostic API.
fn exercise(entry: (&str, &str)) {
    let span = Span::new(FileId(0), 1, 2, 3, 4);
    let key = "hir.name_not_found";
    let fields = || vec![("name", "x".to_string())];
    let diagnostic = || {
        Diagnostic::from_catalog(
            DiagnosticCode::UnknownName,
            Severity::Error,
            key,
            fields(),
            span,
        )
    };
    let note = || DiagnosticNote::from_catalog(key, fields(), Some(span));
    match entry {
        ("Diagnostic", "code") => assert_eq!(diagnostic().code, DiagnosticCode::UnknownName),
        ("Diagnostic", "severity") => assert_eq!(diagnostic().severity, Severity::Error),
        ("Diagnostic", "primary_span") => assert_eq!(diagnostic().primary_span, span),
        ("Diagnostic", "notes") => assert_eq!(diagnostic().with_note(note()).notes, vec![note()]),
        ("Diagnostic", "from_catalog") => assert_eq!(diagnostic().template(), key),
        ("Diagnostic", "with_note") => assert_eq!(diagnostic().with_note(note()).notes.len(), 1),
        ("Diagnostic", "message_en") => {
            assert_eq!(diagnostic().message_en(), "Error: Name 'x' was not found")
        }
        ("Diagnostic", "message_ms") => {
            assert_eq!(diagnostic().message_ms(), "Ralat: Nama 'x' tidak ditemui")
        }
        ("Diagnostic", "message_in") => {
            assert_eq!(diagnostic().message_in("ms"), diagnostic().message_ms())
        }
        ("Diagnostic", "template") => assert_eq!(diagnostic().template(), key),
        ("Diagnostic", "fields") => assert_eq!(diagnostic().fields(), &fields()[..]),
        ("Diagnostic", "source_needle") => {
            assert_eq!(diagnostic().source_needle().as_deref(), Some("x"))
        }
        ("Diagnostic", "field") => assert_eq!(diagnostic().field("name"), Some("x")),
        ("DiagnosticNote", "span") => assert_eq!(note().span, Some(span)),
        ("DiagnosticNote", "from_catalog") => assert_eq!(note().template(), key),
        ("DiagnosticNote", "message_en") => {
            assert_eq!(note().message_en(), diagnostic().message_en())
        }
        ("DiagnosticNote", "message_ms") => {
            assert_eq!(note().message_ms(), diagnostic().message_ms())
        }
        ("DiagnosticNote", "message_in") => {
            assert_eq!(note().message_in("en"), note().message_en())
        }
        ("DiagnosticNote", "template") => assert_eq!(note().template(), key),
        ("DiagnosticNote", "fields") => assert_eq!(note().fields(), &fields()[..]),
        ("DiagnosticCode", "runtime_id") => {
            assert_eq!(DiagnosticCode::TextInvalidByte.runtime_id(), Some(1005))
        }
        ("DiagnosticCode", "INDEX_OUT_OF_BOUNDS_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::INDEX_OUT_OF_BOUNDS_RUNTIME_ID, 1001)
        }
        ("DiagnosticCode", "TEXT_CAPACITY_EXCEEDED_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::TEXT_CAPACITY_EXCEEDED_RUNTIME_ID, 1002)
        }
        ("DiagnosticCode", "TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID, 1003)
        }
        ("DiagnosticCode", "TEXT_SCALAR_BOUNDARY_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::TEXT_SCALAR_BOUNDARY_RUNTIME_ID, 1004)
        }
        ("DiagnosticCode", "TEXT_INVALID_BYTE_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::TEXT_INVALID_BYTE_RUNTIME_ID, 1005)
        }
        ("DiagnosticCode", "INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID, 1006)
        }
        ("DiagnosticCode", "SHIFT_COUNT_NEGATIVE_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::SHIFT_COUNT_NEGATIVE_RUNTIME_ID, 1007)
        }
        ("DiagnosticCode", "ACTOR_RUNTIME_FAILED_RUNTIME_ID") => {
            assert_eq!(DiagnosticCode::ACTOR_RUNTIME_FAILED_RUNTIME_ID, 1008)
        }
        ("Severity", "Error") => assert_ne!(Severity::Error, Severity::Info),
        ("Severity", "Warning") => assert_ne!(Severity::Warning, Severity::Error),
        ("Severity", "Info") => assert_ne!(Severity::Info, Severity::Error),
        ("messages", "LANG_EN") => assert_eq!(logicodex::messages::LANG_EN, "en"),
        ("messages", "LANG_MS") => assert_eq!(logicodex::messages::LANG_MS, "ms"),
        ("messages", "render_language") => assert_eq!(
            logicodex::messages::render_language(key, logicodex::messages::LANG_EN, &fields()),
            diagnostic().message_en()
        ),
        ("messages", "template") => assert!(logicodex::messages::template(key, "en").is_some()),
        other => panic!("registry lists an API item with no compile check: {other:?}"),
    }
}

/// Items the compile checks above cover; must equal the registry list.
const EXERCISED: &[(&str, &str)] = &[
    ("Diagnostic", "code"),
    ("Diagnostic", "severity"),
    ("Diagnostic", "primary_span"),
    ("Diagnostic", "notes"),
    ("Diagnostic", "from_catalog"),
    ("Diagnostic", "with_note"),
    ("Diagnostic", "message_en"),
    ("Diagnostic", "message_ms"),
    ("Diagnostic", "message_in"),
    ("Diagnostic", "template"),
    ("Diagnostic", "fields"),
    ("Diagnostic", "source_needle"),
    ("Diagnostic", "field"),
    ("DiagnosticNote", "span"),
    ("DiagnosticNote", "from_catalog"),
    ("DiagnosticNote", "message_en"),
    ("DiagnosticNote", "message_ms"),
    ("DiagnosticNote", "message_in"),
    ("DiagnosticNote", "template"),
    ("DiagnosticNote", "fields"),
    ("DiagnosticCode", "runtime_id"),
    ("DiagnosticCode", "INDEX_OUT_OF_BOUNDS_RUNTIME_ID"),
    ("DiagnosticCode", "TEXT_CAPACITY_EXCEEDED_RUNTIME_ID"),
    ("DiagnosticCode", "TEXT_RANGE_OUT_OF_BOUNDS_RUNTIME_ID"),
    ("DiagnosticCode", "TEXT_SCALAR_BOUNDARY_RUNTIME_ID"),
    ("DiagnosticCode", "TEXT_INVALID_BYTE_RUNTIME_ID"),
    ("DiagnosticCode", "INTEGER_DIVIDE_BY_ZERO_RUNTIME_ID"),
    ("DiagnosticCode", "SHIFT_COUNT_NEGATIVE_RUNTIME_ID"),
    ("DiagnosticCode", "ACTOR_RUNTIME_FAILED_RUNTIME_ID"),
    ("Severity", "Error"),
    ("Severity", "Warning"),
    ("Severity", "Info"),
    ("messages", "LANG_EN"),
    ("messages", "LANG_MS"),
    ("messages", "render_language"),
    ("messages", "template"),
];

#[test]
fn every_registered_diagnostic_api_item_compiles_and_works() {
    let listed: Vec<(String, String)> = registry()["diagnostic_api"]
        .as_array()
        .expect("diagnostic_api")
        .iter()
        .map(|e| {
            (
                e["type"].as_str().unwrap().to_string(),
                e["item"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let exercised: Vec<(String, String)> = EXERCISED
        .iter()
        .map(|(t, i)| (t.to_string(), i.to_string()))
        .collect();
    assert_eq!(listed, exercised, "registry and compile checks differ");
    for entry in EXERCISED {
        exercise(*entry);
    }
}

// 6. Catalog ----------------------------------------------------------------------------------

#[test]
fn catalog_keys_at_freeze_are_never_removed_or_renamed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry = registry();
    let catalog = &registry["catalog"];
    assert_eq!(catalog["canonical_file"], "dict/messages.json");
    assert_eq!(catalog["language_dir"], "dict/lang");
    let languages = strings(&catalog["required_languages"]);
    assert_eq!(languages, ["en", "ms"]);
    let frozen = strings(&catalog["keys"]);
    assert_eq!(catalog["key_count"].as_u64(), Some(frozen.len() as u64));
    let canonical: Value =
        serde_json::from_str(&fs::read_to_string(root.join("dict/messages.json")).unwrap())
            .unwrap();
    let live: BTreeSet<String> = canonical["messages"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let missing: Vec<_> = frozen.iter().filter(|k| !live.contains(*k)).collect();
    assert!(
        missing.is_empty(),
        "frozen catalog keys removed or renamed: {missing:?}"
    );
    let frozen_labels = strings(&catalog["label_ids"]);
    assert_eq!(
        catalog["label_count"].as_u64(),
        Some(frozen_labels.len() as u64)
    );
    let live_labels: BTreeSet<String> = canonical["labels"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let missing: Vec<_> = frozen_labels
        .iter()
        .filter(|id| !live_labels.contains(*id))
        .collect();
    assert!(
        missing.is_empty(),
        "frozen catalog labels removed or renamed: {missing:?}"
    );
    for id in &frozen_labels {
        for language in ["en", "ms"] {
            assert!(
                logicodex::messages::catalog()
                    .label(id, language)
                    .is_some_and(|t| !t.is_empty()),
                "label {id}: missing {language}"
            );
        }
    }
    for key in &frozen {
        let entry = &canonical["messages"][key];
        assert!(
            entry["en"].as_str().is_some_and(|t| !t.is_empty()),
            "{key}: missing en"
        );
        assert!(
            logicodex::messages::template(key, "ms").is_some_and(|t| !t.is_empty()),
            "{key}: missing ms"
        );
        assert_ne!(
            logicodex::messages::template(key, "en"),
            logicodex::messages::template(key, "ms"),
            "{key}: ms equals en"
        );
    }
    for language in languages {
        let file = root.join(format!("dict/lang/{language}.json"));
        if language == "en" {
            continue; // English is the canonical file itself.
        }
        let doc: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        for key in &frozen {
            assert!(
                doc["messages"].get(key).is_some(),
                "{key}: absent from {language}"
            );
        }
    }
}

#[test]
fn retired_catalog_keys_are_recorded_superseded_and_kept() {
    let registry = registry();
    let catalog = &registry["catalog"];
    let frozen: BTreeSet<String> = strings(&catalog["keys"]).into_iter().collect();
    let retired = registry["retired_catalog_keys"]
        .as_array()
        .expect("retired");
    assert_eq!(retired.len(), 12);
    let canonical: Value = serde_json::from_str(
        &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/messages.json"))
            .unwrap(),
    )
    .unwrap();
    for record in retired {
        let key = record["key"].as_str().expect("key");
        assert!(frozen.contains(key), "{key}: retired key left the freeze");
        assert_eq!(canonical["messages"][key]["class"], "retired", "{key}");
        assert!(
            matches!(
                record["retired_by"].as_str(),
                Some("PR-26b-2" | "MOD-LV2" | "LEX-BC-10" | "DIAG-1")
            ),
            "{key}: retired_by"
        );
        assert!(
            record["reason"].as_str().is_some_and(|r| !r.is_empty()),
            "{key}: reason"
        );
        if let Some(next) = record["superseded_by"].as_str() {
            for part in next.split(" / ") {
                assert!(frozen.contains(part), "{key}: successor `{part}` unknown");
            }
        } else {
            assert!(record["superseded_by"].is_null(), "{key}");
        }
    }
    let live_retired: BTreeSet<&str> = canonical["messages"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, entry)| entry["class"] == "retired")
        .map(|(key, _)| key.as_str())
        .collect();
    let recorded: BTreeSet<&str> = retired
        .iter()
        .map(|record| record["key"].as_str().unwrap())
        .collect();
    assert_eq!(live_retired, recorded);
}

// 7. Planned names ----------------------------------------------------------------------------

#[test]
fn planned_lists_are_empty() {
    // PR-26b-1 landed every planned identity (AffineAcrossActorBoundary,
    // LiteralOutOfRange, InvalidCast): both planned lists must stay empty.
    let registry = registry();
    assert!(registry["planned_unimplemented"]
        .as_array()
        .expect("list")
        .is_empty());
    assert!(registry["planned_distinct_codes"]
        .as_array()
        .expect("list")
        .is_empty());
}
