//! PR-12 built-in generic `Option<T>`, `Result<T, E>` and `IoError`
//! (Amendment A12-1, RFC-B-GEN A12-1.1..A12-1.2, RFC-B-IO IO-2).
//!
//! Every test runs on the active source -> HIR -> `semantic_gate` -> LLVM path
//! through the production CLI. Native-run tests observe real exit codes.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_option_result_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

fn logicodex(args: &[&str], path: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// `check` result: (success, rendered output).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn assert_ok(name: &str, source: &str) {
    let (ok, out) = check(name, source);
    assert!(ok, "{name}: expected check success\n{out}");
}

fn assert_rejected(name: &str, source: &str, code: &str) -> String {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure\n{out}");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
    out
}

/// Native compile + run: (IR text, exit code).
fn run_native(name: &str, source: &str) -> (String, i32) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (ir, run.status.code().expect("exit code"))
}

fn exit_code(name: &str, source: &str) -> i32 {
    run_native(name, source).1
}

// 0. Pins: the transitional scalar ABI must not change ---------------------------

const SCALAR_PIN: &str = "function f(n: I64) -> Option<I64> begin\n    return Some(n);\nend\nfunction g(n: I64) -> Result<I64, I64> begin\n    return Ok(n);\nend\nfunction main() -> I64 begin\n    let a: Option<I64> = f(4);\n    let n: I64 = a;\n    let r: Result<I64, I64> = g(5);\n    let m: I64 = r;\n    return n + m;\nend\n";

#[test]
fn pin_scalar_abi_signatures_and_encoding_are_unchanged() {
    let (ir, code) = run_native("pin_scalar_abi", SCALAR_PIN);
    // Some(4) encodes as (4 << 1) | 1 = 9 and Ok(5) as 11; both travel as i64.
    assert_eq!(code, 20);
    assert!(ir.contains("define i64 @f(i64 %0)"), "{ir}");
    assert!(ir.contains("define i64 @g(i64 %0)"), "{ir}");
    assert!(
        !ir.contains("Option<"),
        "scalar forms create no instance\n{ir}"
    );
    assert!(
        !ir.contains("Result<"),
        "scalar forms create no instance\n{ir}"
    );
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

/// Builds `Option<STR[8]>` holding "abc" in the callee, so the value must
/// survive the call boundary.
const MK_TEXT: &str = "function mk() -> Option<STR[8]> begin\n    let t: STR[8] = \"abc\";\n    return Some(t);\nend\nfunction clobber() -> I64 begin\n    let z: STR[8] = \"zzzzzz\";\n    return text_len(z);\nend\n";

// 2. Option<STR[8]> native ------------------------------------------------------

#[test]
fn option_text_constructs_returns_matches_and_reads_the_payload() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    let j: I64 = clobber();\n    match o begin\n        Some(v) => begin return text_len(v) * 10 + text_byte_at(v, 1) - 90; end,\n        None => begin return 0; end\n    end")
    );
    // len 3 -> 30, 'b' = 98 -> 30 + 98 - 90 = 38.
    assert_eq!(exit_code("option_text", &source), 38);
    let none = format!(
        "function mk() -> Option<STR[8]> begin\n    return None;\nend\n{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 7; end\n    end")
    );
    assert_eq!(exit_code("option_text_none", &none), 7);
}

#[test]
fn result_text_error_pair_round_trips_across_a_call() {
    let source = "function mk(n: I64) -> Result<STR[8], IoError> begin\n    if n > 0 begin\n        let t: STR[8] = \"hi\";\n        return Ok(t);\n    end\n    return Err(IoError::TooLarge);\nend\nfunction main() -> I64 begin\n    let a: Result<STR[8], IoError> = mk(1);\n    let b: Result<STR[8], IoError> = mk(0);\n    let x: I64 = 0;\n    match a begin\n        Ok(v) => begin x = text_len(v); end,\n        Err(e) => begin x = 100; end\n    end\n    match b begin\n        Ok(v) => begin return 100; end,\n        Err(e) => begin return x * 10 + 1; end\n    end\nend\n";
    assert_eq!(exit_code("result_text", source), 21);
}

// 3. Moves ------------------------------------------------------------------------

#[test]
fn option_text_move_then_read_is_use_after_move() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let b: Option<STR[8]> = a;\n    let d: Option<STR[8]> = a;\n    return 0;")
    );
    assert_rejected("option_text_move", &source, "UseAfterMove");
}

// 4. match consumes an Affine scrutinee ---------------------------------------------

#[test]
fn match_consumes_the_scrutinee() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let n: I64 = 0;\n    match a begin\n        Some(v) => begin n = 1; end,\n        None => begin n = 2; end\n    end\n    let b: Option<STR[8]> = a;\n    return n;")
    );
    assert_rejected("match_consumes", &source, "UseAfterMove");
}

#[test]
fn conditional_match_leaves_the_scrutinee_maybe_moved() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let a: Option<STR[8]> = mk();\n    let n: I64 = 1;\n    if n > 0 begin\n        match a begin\n            Some(v) => begin n = 2; end,\n            None => begin n = 3; end\n        end\n    end\n    let b: Option<STR[8]> = a;\n    return n;")
    );
    assert_rejected("match_conditional", &source, "MoveFromMaybeMovedValue");
}

// 5. match on a borrowed Affine parameter ----------------------------------------------

#[test]
fn match_on_a_borrowed_affine_parameter_is_rejected() {
    for (name, mode) in [("let", ""), ("ubah", "UBAH ")] {
        let source = format!(
            "function f({mode}o: Option<STR[8]>) -> I64 begin\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 2; end\n    end\nend\n{}",
            main_fn("    return 0;")
        );
        assert_rejected(
            &format!("match_borrowed_{name}"),
            &source,
            "MoveOutOfBorrowedParam",
        );
    }
}

// 6. D16 unchanged ----------------------------------------------------------------------

#[test]
fn user_field_move_from_an_affine_struct_is_still_a_partial_move() {
    let source = "struct Person begin\n    name: STR[8];\n    age: I64;\nend\nfunction main() -> I64 begin\n    let p: Person = Person(\"ab\", 3);\n    let n: STR[8] = p.name;\n    return 0;\nend\n";
    assert_rejected("partial_move", source, "PartialMoveNotSupported");
}

// 7. None needs an expected type -----------------------------------------------------------

#[test]
fn none_requires_an_expected_type() {
    assert_rejected(
        "none_untyped",
        &main_fn("    let x = None;\n    return 0;"),
        "GenericTypeNotInferred",
    );
    assert_ok(
        "none_typed",
        &main_fn("    let x: Option<STR[8]> = None;\n    return 0;"),
    );
}

// 8. Result<I64, IoError> ---------------------------------------------------------------------

const IO_FN: &str = "function f(n: I64) -> Result<I64, IoError> begin\n    if n > 0 begin\n        return Ok(3);\n    end\n    return Err(IoError::TooLarge);\nend\n";

#[test]
fn result_i64_io_error_returns_and_matches_both_arms() {
    let source = format!(
        "{IO_FN}{}",
        main_fn("    let a: Result<I64, IoError> = f(1);\n    let b: Result<I64, IoError> = f(0);\n    let d: Result<I64, IoError> = a;\n    let x: I64 = 0;\n    match a begin\n        Ok(v) => begin x = v; end,\n        Err(e) => begin x = 50; end\n    end\n    match b begin\n        Ok(v) => begin return 99; end,\n        Err(e) => begin return x * 10 + 2; end\n    end")
    );
    // `a` is Copy (Result<I64, IoError>): it is used again after being copied.
    assert_eq!(exit_code("result_io", &source), 32);
}

// 9. Every IoError variant ------------------------------------------------------------------------

const IO_VARIANTS: [&str; 7] = [
    "NotFound",
    "PermissionDenied",
    "TooLarge",
    "InvalidUtf8",
    "EndOfInput",
    "Interrupted",
    "Other",
];

#[test]
fn every_io_error_variant_is_constructible_and_matchable() {
    let arms: String = IO_VARIANTS
        .iter()
        .enumerate()
        .map(|(i, v)| format!("        IoError::{v} => begin return {}; end,\n", i + 1))
        .collect();
    for (i, variant) in IO_VARIANTS.iter().enumerate() {
        let source = format!(
            "function main() -> I64 begin\n    let e: IoError = IoError::{variant};\n    match e begin\n{arms}        _ => begin return 99; end\n    end\nend\n"
        );
        assert_eq!(
            exit_code(&format!("io_variant_{variant}"), &source),
            i as i32 + 1,
            "{variant}"
        );
    }
    assert_rejected(
        "io_unknown_variant",
        &main_fn("    let e: IoError = IoError::Missing;\n    return 0;"),
        "UnknownEnumVariant",
    );
}

// 10. Built-in names cannot be redeclared -----------------------------------------------------------

#[test]
fn builtin_enums_cannot_be_redeclared() {
    for name in ["Option", "IoError"] {
        let source = format!(
            "enum {name} begin\n    A;\nend\n{}",
            main_fn("    return 0;")
        );
        let out = assert_rejected(&format!("redeclare_{name}"), &source, "DuplicateDefinition");
        assert!(
            out.contains("compiler built-in type") && !out.contains("hir.builtin_redeclared"),
            "{name}: catalog message expected\n{out}"
        );
    }
    // `Result` is a lexer keyword, so `enum Result` is already refused by the
    // parser before the monomorphizer can see the redeclaration.
    let source = format!(
        "enum Result begin\n    A;\nend\n{}",
        main_fn("    return 0;")
    );
    let (ok, out) = check("redeclare_Result", &source);
    assert!(!ok, "enum Result must be rejected\n{out}");
}

// 11. Scalar ABI forms keep their coercion; other instances never coerce ------------------------------

#[test]
fn scalar_forms_coerce_but_other_instances_do_not() {
    assert_ok(
        "scalar_coerces",
        &main_fn("    let o: Option<I64> = Some(4);\n    let n: I64 = o;\n    return n;"),
    );
    assert_rejected(
        "bool_option_no_coerce",
        &main_fn("    let o: Option<Bool> = Some(true);\n    let n: I64 = o;\n    return n;"),
        "TypeMismatch",
    );
}

// 12. Nested and `>>` (A12-2.4) -----------------------------------------------------------------------

#[test]
fn nested_option_constructs_and_matches() {
    let source = "function main() -> I64 begin\n    let o: Option<Option<I64>> = Some(Some(5));\n    match o begin\n        Some(inner) => begin\n            match inner begin\n                Some(v) => begin return v; end,\n                None => begin return 1; end\n            end\n        end,\n        None => begin return 2; end\n    end\nend\n";
    assert_eq!(exit_code("nested", source), 5);
}

#[test]
fn shift_right_splits_only_in_type_arguments() {
    let source = "function main() -> I64 begin\n    let a: I64 = 8;\n    let o: Option<Option<I64>> = None;\n    let r: Result<Option<STR[8]>, IoError> = Ok(None);\n    return a >> 1;\nend\n";
    assert_eq!(exit_code("shift_split", source), 4);
}

// 13. Instance counting (GN-6) --------------------------------------------------------------------------

fn many_option_instances(count: usize) -> String {
    let body: String = (1..=count)
        .map(|n| format!("    let o{n}: Option<STR[{n}]> = None;\n"))
        .collect();
    main_fn(&format!("{body}    return 0;"))
}

#[test]
fn builtin_instances_count_toward_the_256_limit() {
    assert_ok("limit_256", &many_option_instances(256));
    assert_rejected(
        "limit_257",
        &many_option_instances(257),
        "GenericInstanceLimit",
    );
}

// 15. Freestanding ----------------------------------------------------------------------------------------

#[test]
fn freestanding_object_with_option_text_has_no_undefined_symbols() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return text_len(v); end,\n        None => begin return 0; end\n    end")
    );
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    let _ = fs::remove_dir_all(&dir);
}

// A12-2.3 reserved prefix --------------------------------------------------------------------------------

#[test]
fn reserved_prefix_is_rejected_for_locals_parameters_and_bindings() {
    for (name, source) in [
        (
            "local",
            main_fn("    let __ldx_match_0: I64 = 1;\n    return 0;"),
        ),
        (
            "param",
            format!(
                "function f(__ldx_a: I64) -> I64 begin\n    return 0;\nend\n{}",
                main_fn("    return 0;")
            ),
        ),
        (
            "binding",
            main_fn("    let o: Option<I64> = Some(1);\n    match o begin\n        Some(__ldx_v) => begin return 1; end,\n        None => begin return 2; end\n    end"),
        ),
    ] {
        let out = assert_rejected(
            &format!("reserved_{name}"),
            &source,
            "ParserUnsupportedFeature",
        );
        assert!(out.contains("__ldx_"), "{name}: names the prefix\n{out}");
    }
}

#[test]
fn generated_match_temporaries_use_the_reserved_prefix() {
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    match o begin\n        Some(v) => begin return 1; end,\n        None => begin return 2; end\n    end")
    );
    let (ir, code) = run_native("temp_names", &source);
    assert_eq!(code, 1);
    assert!(!ir.contains("__match"), "old temporary name leaked\n{ir}");
}

// 14. V2 twin (Malay spelling lowers to identical HIR) -------------------------------------

use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon, TokenKind};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;
use std::collections::HashMap;

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// English keyword/identifier spelling -> primary Malay spelling.
fn malay_words() -> HashMap<String, String> {
    let raw = fs::read_to_string("dict/core_map.json").expect("read dictionary");
    let dict: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
    let mut words = HashMap::new();
    let mut add = |english: &str, malay: &str| {
        if is_word(english) && is_word(malay) && !english.eq_ignore_ascii_case(malay) {
            words.insert(english.to_ascii_uppercase(), malay.to_string());
        }
    };
    for entry in dict["tokens"].as_object().expect("tokens").values() {
        let malay = entry["primary_ms"].as_str().expect("primary_ms");
        add(entry["expert"].as_str().expect("expert"), malay);
        for alias in entry["aliases"].as_array().expect("aliases") {
            add(alias.as_str().expect("alias"), malay);
        }
    }
    words
}

fn malay_twin(source: &str, lexicon: &Lexicon) -> String {
    let words = malay_words();
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex");
    let mut lines: Vec<Vec<char>> = source.split('\n').map(|l| l.chars().collect()).collect();
    for token in tokens.iter().rev() {
        if token.kind == TokenKind::Identifier {
            continue;
        }
        let Some(malay) = words.get(&token.lexeme.to_ascii_uppercase()) else {
            continue;
        };
        let line = &mut lines[token.line - 1];
        let start = token.column - 1;
        let end = start + token.lexeme.chars().count();
        line.splice(start..end, malay.chars());
    }
    lines
        .into_iter()
        .map(|l| l.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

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

fn hir_dump(source: &str, lexicon: &Lexicon) -> String {
    let tokens = Lexer::new(source, lexicon).tokenize().expect("lex");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::V130)
        .parse()
        .expect("parse");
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
    mask_spans(&format!("{hir:?}"))
}

#[test]
fn malay_twin_of_an_option_text_program_lowers_to_identical_hir() {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let source = format!(
        "{MK_TEXT}{}",
        main_fn("    let o: Option<STR[8]> = mk();\n    let r: Result<I64, IoError> = Ok(1);\n    match o begin\n        Some(v) => begin return text_len(v); end,\n        None => begin return 0; end\n    end")
    );
    let twin = malay_twin(&source, &lexicon);
    assert_ne!(twin, source, "the twin must differ from the English source");
    assert_eq!(hir_dump(&source, &lexicon), hir_dump(&twin, &lexicon));
}
