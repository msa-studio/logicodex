//! LEX-HF-4 (`OD-LEX-HF4-01`): `print` and equality reject the types the
//! compiler would otherwise print or compare as addresses or raw bits.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate;
use logicodex::span::{Diagnostic, DiagnosticCode};
use logicodex::types::TypeRegistry;

const PRINT_KEY: &str = "semantic_gate.print_type_unsupported";
const EQUALITY_KEY: &str = "semantic_gate.equality_type_unsupported";

// `{type}` is the gate's existing `type_label` spelling. Generic enums, and
// `Option`/`Result` on that layout, are lowered to structs.
const STRUCT: &str = "Struct(StructLayoutId(0))";
const ARRAY: &str = "Array { element: TypeId(4), len: 2 }";
const F32: &str = "Primitive(F32)";
const F64: &str = "Primitive(F64)";
const UNIT: &str = "Primitive(Unit)";

const P: &str = "struct P begin x: I64; end\n";
const M: &str = "enum M<T> begin J(T); N; end\n";
const U: &str = "function u() begin\n    print 1;\nend\n";

fn main_with(prelude: &str, body: &str) -> String {
    format!("{prelude}function main() -> I64 begin\n{body}    return 0;\nend\n")
}

fn gate_diagnostics(source: &str) -> Vec<Diagnostic> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("load dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .unwrap_or_else(|error| panic!("parse: {error}\n{source}"));
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let lowered = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_program_with_metadata(program)
    .unwrap_or_else(|error| panic!("lower: {error:?}\n{source}"));
    semantic_gate::validate_lowered_module(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
    )
    .err()
    .unwrap_or_default()
}

/// Asserts the single diagnostic of `source`. `target` is the argument or
/// comparison inside the one line containing `line_text`.
fn assert_rejected(
    source: &str,
    key: &str,
    fields: &[(&'static str, &str)],
    line_text: &str,
    target: &str,
) -> Diagnostic {
    let mut found = gate_diagnostics(source);
    assert_eq!(found.len(), 1, "want one {key}, got {found:?}\n{source}");
    let d = found.remove(0);
    assert_eq!(d.code, DiagnosticCode::UnsupportedConstruct, "{source}");
    assert_eq!(d.template(), key, "{source}");
    let fields: Vec<(&'static str, String)> =
        fields.iter().map(|&(k, v)| (k, v.to_string())).collect();
    assert_eq!(d.fields(), fields, "{source}");

    let (index, line) = source
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(line_text))
        .expect("line in source");
    let row = index as u32 + 1;
    let column = (line.find(target).expect("target in line") + 1) as u32;
    let span = d.primary_span;
    assert_eq!(
        (span.start_line, span.start_col, span.end_line, span.end_col),
        (row, column, row, column + target.len() as u32),
        "{source}"
    );
    d
}

/// `print <name>;`: the argument carries the statement's span.
fn assert_print_rejected(prelude: &str, declaration: &str, name: &str, ty: &str) {
    let statement = format!("print {name};");
    let source = main_with(prelude, &format!("    {declaration}\n    {statement}\n"));
    assert_rejected(&source, PRINT_KEY, &[("type", ty)], &statement, &statement);
}

fn assert_equality_rejected(prelude: &str, declaration: &str, name: &str, ty: &str) {
    for operator in ["==", "!="] {
        let comparison = format!("{name} {operator} {name}");
        let source = main_with(
            prelude,
            &format!("    {declaration}\n    let same: Bool = {comparison};\n"),
        );
        assert_rejected(
            &source,
            EQUALITY_KEY,
            &[("operator", operator), ("type", ty)],
            "let same",
            &comparison,
        );
    }
}

// print: reject -------------------------------------------------------------------

#[test]
fn print_struct_is_rejected() {
    assert_print_rejected(P, "let p: P = P(1);", "p", STRUCT);
}

#[test]
fn print_fixed_array_is_rejected() {
    assert_print_rejected("", "let a: [I64; 2] = [1, 2];", "a", ARRAY);
}

#[test]
fn print_generic_enum_is_rejected() {
    assert_print_rejected(M, "let m: M<I64> = M::J(1);", "m", STRUCT);
}

#[test]
fn print_generic_layout_option_is_rejected() {
    assert_print_rejected("", "let o: Option<U64> = Option::Some(1u64);", "o", STRUCT);
}

#[test]
fn print_generic_layout_result_is_rejected() {
    assert_print_rejected("", "let r: Result<U64, I64> = Ok(1u64);", "r", STRUCT);
}

#[test]
fn print_f32_is_rejected() {
    assert_print_rejected("", "let f: F32 = 2.5f32;", "f", F32);
}

#[test]
fn print_f64_is_rejected() {
    assert_print_rejected("", "let f: F64 = 2.5;", "f", F64);
}

#[test]
fn print_unit_is_rejected() {
    let source = main_with(U, "    print u();\n");
    assert_rejected(&source, PRINT_KEY, &[("type", UNIT)], "print u();", "u()");
}

#[test]
fn print_inside_a_generic_function_is_rejected_per_instance() {
    let source = main_with(
        "function show<T>(a: T) -> I64 begin\n    print a;\n    return 0;\nend\n",
        "    let i: I64 = show(1);\n    let f: I64 = show(2.5);\n",
    );
    assert_rejected(&source, PRINT_KEY, &[("type", F64)], "print a;", "print a;");
}

// equality: reject ----------------------------------------------------------------

#[test]
fn struct_equality_is_rejected() {
    assert_equality_rejected(P, "let p: P = P(1);", "p", STRUCT);
}

#[test]
fn array_equality_is_rejected() {
    assert_equality_rejected("", "let a: [I64; 2] = [1, 2];", "a", ARRAY);
}

#[test]
fn generic_enum_equality_is_rejected() {
    assert_equality_rejected(M, "let m: M<I64> = M::J(1);", "m", STRUCT);
}

#[test]
fn generic_layout_option_equality_is_rejected() {
    assert_equality_rejected("", "let o: Option<U64> = Option::Some(1u64);", "o", STRUCT);
}

#[test]
fn generic_layout_result_equality_is_rejected() {
    assert_equality_rejected("", "let r: Result<U64, I64> = Ok(1u64);", "r", STRUCT);
}

#[test]
fn unit_equality_is_rejected() {
    assert_equality_rejected(U, "let x: Unit = u();", "x", UNIT);
}

/// Differing operand types keep the existing message, and only that one.
#[test]
fn operand_mismatch_is_reported_before_unsupported_equality() {
    for (prelude, body) in [
        (
            P.to_string(),
            "    let p: P = P(1);\n    let same: Bool = p == 1;\n",
        ),
        (
            format!("{P}struct Q begin x: I64; end\n"),
            "    let p: P = P(1);\n    let q: Q = Q(1);\n    let same: Bool = p != q;\n",
        ),
    ] {
        let source = main_with(&prelude, body);
        let found = gate_diagnostics(&source);
        assert!(
            matches!(
                found.as_slice(),
                [d] if d.code == DiagnosticCode::TypeMismatch
                    && d.template() == "semantic_gate.binary_operand_types"
            ),
            "{found:?}\n{source}"
        );
    }
}

// Malay/English twins -------------------------------------------------------------

#[test]
fn print_diagnostic_is_bilingual() {
    let source = main_with("", "    let f: F64 = 2.5;\n    print f;\n");
    let d = assert_rejected(&source, PRINT_KEY, &[("type", F64)], "print f;", "print f;");
    assert_eq!(
        d.message_en(),
        format!("Error: `print` does not support type {F64} yet")
    );
    assert_eq!(
        d.message_ms(),
        format!("Ralat: `print` belum menyokong jenis {F64}")
    );
}

#[test]
fn equality_diagnostic_is_bilingual() {
    let source = main_with(P, "    let p: P = P(1);\n    let same: Bool = p == p;\n");
    let d = assert_rejected(
        &source,
        EQUALITY_KEY,
        &[("operator", "=="), ("type", STRUCT)],
        "let same",
        "p == p",
    );
    assert_eq!(
        d.message_en(),
        format!("Error: `==` does not support type {STRUCT} yet; compare the fields or elements instead")
    );
    assert_eq!(
        d.message_ms(),
        format!("Ralat: `==` belum menyokong jenis {STRUCT}; bandingkan medan atau elemennya")
    );
}

// Positive controls ---------------------------------------------------------------

fn run_output(name: &str, source: &str) -> Vec<String> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf4_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        compile.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(0), "{name}");
    String::from_utf8_lossy(&run.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// Each line prints one value, so a failure names the statement by position.
fn assert_prints(name: &str, prelude: &str, cases: &[(&str, &str)]) {
    let body: String = cases
        .iter()
        .map(|(statement, _)| format!("    {statement}\n"))
        .collect();
    let expected: Vec<&str> = cases.iter().map(|&(_, output)| output).collect();
    assert_eq!(run_output(name, &main_with(prelude, &body)), expected);
}

#[test]
fn integer_bool_and_plain_enum_print_and_equality_stay_accepted() {
    assert_prints(
        "scalars",
        "enum Colour begin Red; Blue; end\n",
        &[
            ("print 7;", "7"),
            ("print 5u8;", "5"),
            ("print 7 == 7;", "1"),
            ("print 7 != 7;", "0"),
            ("print true;", "1"),
            ("print true == false;", "0"),
            ("print true != false;", "1"),
            ("let k: Colour = Colour::Blue; print k;", "1"),
            ("print k == Colour::Blue;", "1"),
            ("print k != Colour::Blue;", "0"),
        ],
    );
}

#[test]
fn text_print_and_equality_and_f64_equality_stay_accepted() {
    assert_prints(
        "text_f64",
        "",
        &[
            ("print \"hi\";", "hi"),
            ("let s: STR[8] = \"yo\"; print s;", "yo"),
            ("print s == \"yo\";", "1"),
            ("print s != \"yo\";", "0"),
            ("let g: F64 = 2.5; print g == g;", "1"),
            ("print g != g;", "0"),
        ],
    );
}

#[test]
fn option_i64_and_result_i64_print_and_equality_are_rejected() {
    for (value, ty) in [("Some(3)", "Option<I64>"), ("Ok(4)", "Result<I64, I64>")] {
        for (statement, key) in [
            ("print o;", PRINT_KEY),
            ("print o == o;", EQUALITY_KEY),
            ("print o != o;", EQUALITY_KEY),
        ] {
            let source = main_with(
                "",
                &format!("    let o: {ty} = {value};\n    {statement}\n"),
            );
            let found = gate_diagnostics(&source);
            assert_eq!(found.len(), 1, "want one {key}, got {found:?}\n{source}");
            assert_eq!(found[0].code, DiagnosticCode::UnsupportedConstruct);
            assert_eq!(found[0].template(), key, "{source}");
        }
    }
}

/// The forms the equality message points to: a field or an element.
#[test]
fn struct_fields_and_array_elements_stay_accepted() {
    assert_prints(
        "fields_elements",
        P,
        &[
            ("let p: P = P(9); print p.x;", "9"),
            ("print p.x == 9;", "1"),
            ("let a: [I64; 2] = [11, 12]; print a[1];", "12"),
            ("print a[0] != 11;", "0"),
        ],
    );
}

#[test]
fn accepted_instance_of_a_generic_print_stays_accepted() {
    let source = main_with(
        "function show<T>(a: T) -> I64 begin\n    print a;\n    return 0;\nend\n",
        "    let i: I64 = show(6);\n",
    );
    assert_eq!(run_output("generic_ok", &source), ["6"]);
}
