//! PR-11 Generics core (RFC-B-GEN GN-1..GN-4, GN-6, D13).
//!
//! Every test runs on the active source -> HIR -> `semantic_gate` -> LLVM path
//! through the production CLI. Native-run tests observe real exit codes.

#[path = "support/ldx_categories.inc"]
mod ldx;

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
        "logicodex_generics_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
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

// 0. Pins: behavior that must not change while generics are added ---------------

#[test]
fn pin_option_result_i64_programs_are_unchanged() {
    let source = "function pick(o: Option<I64>) -> I64 begin\n    match o begin\n        Some(v) => begin return v; end,\n        None => begin return 9; end\n    end\nend\nfunction main() -> I64 begin\n    let o: Option<I64> = Some(5);\n    let r: Result<I64, I64> = Ok(3);\n    return pick(o) + pick(None);\nend\n";
    assert_eq!(exit_code("pin_option", source), 14);
}

#[test]
fn pin_unit_enum_variants_are_unchanged() {
    let source = "enum Color begin\n    Red;\n    Blue;\nend\nfunction main() -> I64 begin\n    let paint: Color = Color::Blue;\n    if paint == Color::Blue begin\n        return 7;\n    end\n    return 1;\nend\n";
    assert_eq!(exit_code("pin_enum", source), 7);
}

#[test]
fn pin_non_generic_function_declarations_are_unchanged() {
    let source = "function add(a: I64, b: I64) -> I64 begin\n    return a + b;\nend\nfunction main() -> I64 begin\n    return add(2, 3);\nend\n";
    assert_eq!(exit_code("pin_fn", source), 5);
}

// 1. Generic functions on I64 and STR[8] (GN-1, GN-2, GN-3) ----------------------

const ID_FN: &str = "function id<T>(SINK a: T) -> T begin\n    return a;\nend\n";

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

#[test]
fn generic_function_runs_on_i64() {
    let source = format!(
        "{ID_FN}{}",
        main_fn("    let n: I64 = id(41);\n    return n + 1;")
    );
    assert_eq!(exit_code("fn_i64", &source), 42);
}

#[test]
fn generic_function_runs_on_owned_text() {
    let source = format!(
        "{ID_FN}{}",
        main_fn("    let s: STR[8] = \"ab\";\n    let t: STR[8] = id(s);\n    return text_len(t);")
    );
    assert_eq!(exit_code("fn_str8", &source), 2);
}

#[test]
fn generic_function_with_two_parameters_infers_from_argument_types() {
    let source = "function first<T>(a: T, b: T) -> T begin\n    return a;\nend\nfunction main() -> I64 begin\n    return first(7, 9);\nend\n";
    assert_eq!(exit_code("fn_first", source), 7);
}

#[test]
fn conflicting_argument_types_are_a_type_mismatch() {
    let source = "function first<T>(a: T, b: T) -> T begin\n    return a;\nend\nfunction main() -> I64 begin\n    let flag: Bool = true;\n    let n: I64 = first(7, flag);\n    return n;\nend\n";
    assert_rejected("fn_conflict", source, "TypeMismatch");
}

// 2. Generic enums: construction and match (GN-1, GN-2) -------------------------

const MAYBE: &str = "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n";

#[test]
fn generic_enum_construction_and_match_on_i64() {
    let source = format!(
        "{MAYBE}function unwrap_or(m: Maybe<I64>, d: I64) -> I64 begin\n    match m begin\n        Maybe::Just(v) => begin return v; end,\n        Maybe::Nothing => begin return d; end\n    end\nend\nfunction main() -> I64 begin\n    let a: Maybe<I64> = Maybe::Just(40);\n    let b: Maybe<I64> = Maybe::Nothing;\n    return unwrap_or(a, 0) + unwrap_or(b, 2);\nend\n"
    );
    assert_eq!(exit_code("enum_i64", &source), 42);
}

#[test]
fn generic_enum_instances_are_inferred_from_the_payload() {
    let source = format!(
        "{MAYBE}function main() -> I64 begin\n    let a = Maybe::Just(5);\n    match a begin\n        Maybe::Just(v) => begin return v; end,\n        Maybe::Nothing => begin return 0; end\n    end\nend\n"
    );
    assert_eq!(exit_code("enum_infer", &source), 5);
}

#[test]
fn generic_enum_is_constructible_over_owned_text() {
    let source = format!(
        "{MAYBE}{}",
        main_fn("    let s: STR[8] = \"abc\";\n    let m: Maybe<STR[8]> = Maybe::Just(s);\n    let n: Maybe<STR[8]> = Maybe::Nothing;\n    return 3;")
    );
    assert_ok("enum_str8", &source);
}

// 3. Inference failure (GN-3) -------------------------------------------------

#[test]
fn bare_nothing_without_annotation_is_not_inferred() {
    let source = format!(
        "{MAYBE}{}",
        main_fn("    let n = Maybe::Nothing;\n    return 0;")
    );
    let out = assert_rejected("not_inferred", &source, "GenericTypeNotInferred");
    assert!(out.contains("Maybe"), "diagnostic names the generic\n{out}");
}

#[test]
fn bare_nothing_with_annotation_compiles() {
    let source = format!(
        "{MAYBE}{}",
        main_fn("    let n: Maybe<I64> = Maybe::Nothing;\n    return 0;")
    );
    assert_ok("annotated", &source);
}

#[test]
fn string_literal_argument_cannot_infer_capacity() {
    let source = format!(
        "{ID_FN}{}",
        main_fn("    let s: STR[8] = id(\"ab\");\n    return 0;")
    );
    assert_rejected("lit_not_inferred", &source, "GenericTypeNotInferred");
}

// 4. Instance limit (GN-6) ------------------------------------------------------

fn many_instances(count: usize) -> String {
    let mut body = String::new();
    for n in 1..=count {
        body.push_str(&format!(
            "    let s{n}: STR[{n}] = \"\";\n    let r{n}: STR[{n}] = id(s{n});\n"
        ));
    }
    body.push_str("    return 0;");
    format!("{ID_FN}{}", main_fn(&body))
}

#[test]
fn exactly_256_distinct_instances_compile() {
    assert_ok("limit_256", &many_instances(256));
}

#[test]
fn the_257th_distinct_instance_is_rejected() {
    assert_rejected("limit_257", &many_instances(257), "GenericInstanceLimit");
}

#[test]
fn identical_instances_count_once() {
    let mut body = String::new();
    for n in 1..=300 {
        body.push_str(&format!("    let r{n}: I64 = id({n});\n"));
    }
    body.push_str("    return 0;");
    assert_ok("limit_dedup", &format!("{ID_FN}{}", main_fn(&body)));
}

// 5. Affine instances (D13) -------------------------------------------------------

const DUP_FN: &str = "function dup<T>(SINK a: T) -> T begin\n    let x: T = a;\n    let y: T = a;\n    return y;\nend\n";

#[test]
fn body_that_copies_t_passes_at_a_copy_instance() {
    let source = format!(
        "{DUP_FN}{}",
        main_fn("    let n: I64 = dup(6);\n    return n;")
    );
    assert_eq!(exit_code("dup_i64", &source), 6);
}

#[test]
fn body_that_copies_t_is_rejected_at_an_affine_instance() {
    let source = format!(
        "{DUP_FN}{}",
        main_fn("    let s: STR[8] = \"ab\";\n    let t: STR[8] = dup(s);\n    return 0;")
    );
    let out = assert_rejected("dup_str8", &source, "GenericAffineCopy");
    assert!(out.contains("dup<STR[8]>"), "names the instance\n{out}");
    assert!(out.contains("`dup`"), "names the generic\n{out}");
}

// 6. Deterministic instance names -------------------------------------------------

#[test]
fn instance_names_and_order_are_deterministic() {
    let source = format!(
        "{ID_FN}{MAYBE}{}",
        main_fn("    let s: STR[8] = \"ab\";\n    let t: STR[8] = id(s);\n    let n: I64 = id(1);\n    let m: Maybe<I64> = Maybe::Just(n);\n    return n;")
    );
    let (first, _) = run_native("det_a", &source);
    let (second, _) = run_native("det_b", &source);
    assert_eq!(first, second, "IR must be identical across compilations");
    for name in ["id<STR[8]>", "id<I64>"] {
        assert!(first.contains(name), "instance {name} missing from IR");
    }
    assert!(
        first.find("id<STR[8]>").unwrap() < first.find("id<I64>").unwrap(),
        "instances are ordered by first request"
    );
}

// 7. V2 twin ------------------------------------------------------------------------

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
        .with_pipeline(CompilerPipeline::Hir)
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
fn malay_twin_of_a_generic_program_lowers_to_identical_hir() {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let source = format!(
        "{ID_FN}{MAYBE}function main() -> I64 begin\n    let s: STR[8] = \"ab\";\n    let t: STR[8] = id(s);\n    let m: Maybe<I64> = Maybe::Just(id(3));\n    match m begin\n        Maybe::Just(v) => begin return v; end,\n        Maybe::Nothing => begin return 0; end\n    end\nend\n"
    );
    let twin = malay_twin(&source, &lexicon);
    assert_ne!(twin, source, "the twin must differ from the English source");
    assert_eq!(hir_dump(&source, &lexicon), hir_dump(&twin, &lexicon));
}

// 8. Out-of-scope forms stay rejected (GN-1) ------------------------------------------

#[test]
fn generic_struct_is_rejected() {
    let source = format!(
        "struct Pair<T> begin\n    a: T;\nend\n{}",
        main_fn("    return 0;")
    );
    let (ok, out) = check("generic_struct", &source);
    assert!(!ok, "generic structs are out of scope\n{out}");
}

#[test]
fn trait_declaration_is_rejected() {
    let source = format!("trait Show begin\nend\n{}", main_fn("    return 0;"));
    let (ok, out) = check("trait", &source);
    assert!(!ok, "traits are out of scope\n{out}");
}

#[test]
fn bound_on_a_type_parameter_is_rejected() {
    let source = format!(
        "function f<T: Copy>(a: T) -> T begin\n    return a;\nend\n{}",
        main_fn("    return 0;")
    );
    let (ok, out) = check("bound", &source);
    assert!(!ok, "bounds are out of scope\n{out}");
}

#[test]
fn capacity_parameter_is_rejected() {
    let source = format!(
        "function f<N>(s: STR[N]) -> I64 begin\n    return 0;\nend\n{}",
        main_fn("    return 0;")
    );
    assert_rejected("capacity_param", &source, "TextCapacityInvalid");
}

// 9. Nested applications and undeclared generics --------------------------------------

#[test]
fn nested_generic_applications_close_with_a_split_shift_token() {
    let source = format!(
        "{MAYBE}{}",
        main_fn("    let m: Maybe<Maybe<I64>> = Maybe::Just(Maybe::Just(3));\n    return 0;")
    );
    assert_ok("nested", &source);
}

#[test]
fn undeclared_generic_type_is_an_unknown_type() {
    let source = main_fn("    let m: Missing<I64> = 1;\n    return 0;");
    assert_rejected("undeclared", &source, "UnknownType");
}

#[test]
fn variant_with_wrong_payload_count_is_rejected() {
    let source = format!(
        "{MAYBE}{}",
        main_fn("    let m: Maybe<I64> = Maybe::Just(1, 2);\n    return 0;")
    );
    assert_rejected("arity", &source, "TypeMismatch");
}
