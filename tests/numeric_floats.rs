//! PR-15 F32/F64 foundation (NU-5, F64 RFC stages F64-1..F64-3).
//!
//! Decimal literals (unsuffixed = F64, `f32`/`f64` suffixes), F32/F64 typing,
//! typed inputs (parameters, returns, fields, array elements) and the NU-3
//! float casts run through the production CLI (source -> HIR -> `semantic_gate`
//! -> LLVM). Float arithmetic and comparison (PR-26a, NU-6) live in
//! `tests/float_arithmetic.rs`; libm and float `%` stay out of scope. Values
//! here are observed through casts, whose results are exact integers.
//!
//! Source cannot construct NaN or infinity (such literals are rejected), so the
//! NaN -> 0 and infinity saturation rules are pinned by the codegen unit test
//! `float_to_integer_cast_maps_nan_to_zero_and_saturates`.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use logicodex::ast::{Expr, Stmt, Type};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_numfloats_{name}_{}_{unique}",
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

/// Native compile + run: exit code of the produced program.
fn exit_code(name: &str, source: &str) -> i32 {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .args(["compile"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    run.status.code().expect("exit code")
}

/// `check` the source; returns (success, rendered diagnostics).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex check");
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn main_returning(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\nend\n")
}

fn assert_rejected(name: &str, source: &str, needle: &str) {
    let (ok, text) = check(name, source);
    assert!(!ok, "{name}: expected rejection\n{text}");
    assert!(text.contains(needle), "{name}: want `{needle}`\n{text}");
}

fn assert_accepted(name: &str, source: &str) {
    let (ok, text) = check(name, source);
    assert!(ok, "{name}: expected acceptance\n{text}");
}

/// Program that returns 0 exactly when `expr` (cast to I64) equals `expected`.
fn equals(name: &str, prelude: &str, expr: &str, expected: &str) -> i32 {
    exit_code(
        name,
        &main_returning(&format!(
            "{prelude}\n    return (({expr}) as I64) - ({expected});"
        )),
    )
}

/// Parse `let a: <ty> = <literal>;` and return the literal's AST node.
fn literal_expr(literal: &str, ty: &str) -> Expr {
    let source =
        format!("function main() -> I64 begin\n    let a: {ty} = {literal};\n    return 0;\nend\n");
    let lexicon =
        Lexicon::from_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json"))
            .expect("load dictionary");
    let tokens = Lexer::new(&source, &lexicon).tokenize().expect("tokenize");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    for stmt in program.statements {
        if let Stmt::Function { body, .. } = stmt {
            for inner in body {
                if let Stmt::Let { value, .. } = inner {
                    return value;
                }
            }
        }
    }
    panic!("no let in parsed program");
}

fn f64_bits(literal: &str) -> u64 {
    match literal_expr(literal, "F64") {
        Expr::Float {
            bits,
            ty: Type::F64,
        } => bits,
        other => panic!("{literal}: expected F64 literal, got {other:?}"),
    }
}

fn f32_bits(literal: &str) -> u32 {
    match literal_expr(literal, "F32") {
        Expr::Float {
            bits,
            ty: Type::F32,
        } => u32::try_from(bits).expect("binary32 pattern"),
        other => panic!("{literal}: expected F32 literal, got {other:?}"),
    }
}

// 1. Literal grammar and IEEE-754 conversion --------------------------------

#[test]
fn unsuffixed_decimal_is_f64() {
    assert_eq!(f64_bits("9.0"), 9.0f64.to_bits());
    assert_eq!(f64_bits("0.5"), 0.5f64.to_bits());
    assert_eq!(f64_bits("9.0f64"), 9.0f64.to_bits());
    assert_eq!(f64_bits("0.1"), 0.1f64.to_bits());
}

#[test]
fn f32_suffix_is_binary32() {
    assert_eq!(f32_bits("9.0f32"), 9.0f32.to_bits());
    assert_eq!(f32_bits("12.500f32"), 12.5f32.to_bits());
    assert_eq!(f32_bits("0.1f32"), 0.1f32.to_bits());
}

#[test]
fn f32_is_rounded_directly_from_decimal_not_via_f64() {
    // Just above the midpoint of 1.0 and 1.0 + 2^-23: a direct binary32 round
    // goes up; rounding to binary64 first lands exactly on the midpoint and
    // ties-to-even would then go down.
    let literal = "1.0000000596046447753906250000001";
    let direct = f32_bits(&format!("{literal}f32"));
    assert_eq!(direct, (1.0f32 + f32::EPSILON).to_bits());
    assert_eq!(
        (literal.parse::<f64>().unwrap() as f32).to_bits(),
        1.0f32.to_bits()
    );
}

#[test]
fn round_to_nearest_ties_to_even_for_both_widths() {
    // 2^53 + 1 is a binary64 tie (to even: 2^53); 2^24 + 1 is a binary32 tie.
    assert_eq!(
        f64_bits("9007199254740993.0"),
        9007199254740992.0f64.to_bits()
    );
    assert_eq!(
        f64_bits("9007199254740995.0"),
        9007199254740996.0f64.to_bits()
    );
    assert_eq!(f32_bits("16777217.0f32"), 16777216.0f32.to_bits());
    assert_eq!(f32_bits("16777219.0f32"), 16777220.0f32.to_bits());
}

#[test]
fn negative_literals_keep_signed_zero() {
    assert_eq!(f64_bits("-0.0"), (-0.0f64).to_bits());
    assert_ne!(f64_bits("-0.0"), f64_bits("0.0"));
    assert_eq!(f32_bits("-0.0f32"), (-0.0f32).to_bits());
    assert_eq!(f64_bits("-2.5"), (-2.5f64).to_bits());
}

#[test]
fn subnormals_and_underflow_follow_ieee() {
    let smallest = format!("{}", f64::from_bits(1));
    assert_eq!(f64_bits(&smallest), 1);
    let min_normal = format!("{}", f64::MIN_POSITIVE);
    assert_eq!(f64_bits(&min_normal), f64::MIN_POSITIVE.to_bits());
    let smallest32 = format!("{}f32", f32::from_bits(1));
    assert_eq!(f32_bits(&smallest32), 1);
    // Below half the smallest subnormal rounds to zero without error.
    let tiny = format!("0.{}1", "0".repeat(400));
    assert_eq!(f64_bits(&tiny), 0);
    assert_accepted(
        "underflow",
        &main_returning(&format!("    let a: F64 = {tiny};\n    return 0;")),
    );
}

#[test]
fn largest_finite_values_are_accepted() {
    let max64 = format!("{}.0", f64::MAX);
    assert_eq!(f64_bits(&max64), f64::MAX.to_bits());
    let max32 = format!("{}.0f32", f32::MAX);
    assert_eq!(f32_bits(&max32), f32::MAX.to_bits());
    assert_accepted(
        "max64",
        &main_returning(&format!("    let a: F64 = {max64};\n    return 0;")),
    );
    assert_accepted(
        "max32",
        &main_returning(&format!("    let a: F32 = {max32};\n    return 0;")),
    );
}

#[test]
fn overflowing_literals_are_rejected_not_clamped() {
    let over32 = format!("1{}.0f32", "0".repeat(39));
    assert_rejected(
        "f32_overflow",
        &main_returning(&format!("    let a: F32 = {over32};\n    return 0;")),
        "outside the finite range",
    );
    let over64 = format!("1{}.0", "0".repeat(309));
    assert_rejected(
        "f64_overflow",
        &main_returning(&format!("    let a: F64 = {over64};\n    return 0;")),
        "outside the finite range",
    );
    // Rounds to infinity: f32::MAX plus more than half an ulp.
    assert_rejected(
        "f32_rounds_to_inf",
        &main_returning(
            "    let a: F32 = 340282356779733661637539395458142568448.0f32;\n    return 0;",
        ),
        "outside the finite range",
    );
}

#[test]
fn overflow_diagnostic_is_bilingual_source_backed() {
    let (ok, text) = check(
        "overflow_text",
        &main_returning(&format!(
            "    let a: F32 = 1{}.0f32;\n    return 0;",
            "0".repeat(39)
        )),
    );
    assert!(!ok);
    assert!(
        text.contains("Literal perpuluhan di luar julat terhingga"),
        "{text}"
    );
    assert!(
        text.contains("span: main.ldx:2:18-"),
        "initializer source span: {text}"
    );
    assert!(
        text.contains("LiteralOutOfRange"),
        "error severity code: {text}"
    );
}

#[test]
fn malformed_decimal_forms_are_rejected() {
    for (name, literal) in [
        ("trailing_dot", "9."),
        ("leading_dot", ".5"),
        ("exponent", "1.5e3"),
        ("bad_suffix", "9.0f16"),
        ("glued_suffix", "9.0f32x"),
        ("two_dots", "1.2.3"),
        ("uppercase_suffix", "9.0F32"),
    ] {
        let (ok, text) = check(
            name,
            &main_returning(&format!("    let a: F64 = {literal};\n    return 0;")),
        );
        assert!(!ok, "{name}: `{literal}` must not be accepted\n{text}");
    }
}

#[test]
fn field_access_grammar_is_unchanged() {
    let src = "struct P begin\n    x: I64;\n    y: I64;\nend\nfunction main() -> I64 begin\n    let p: P = P(3, 4);\n    let f: F64 = 2.5;\n    return p.x + p.y + (f as I64);\nend\n";
    assert_eq!(exit_code("field_access", src), 9);
}

// 2. Typing: no implicit conversion anywhere ---------------------------------

#[test]
fn implicit_integer_to_float_is_rejected() {
    assert_rejected(
        "let_int_to_f64",
        &main_returning("    let a: F64 = 9;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "let_i64_var_to_f64",
        &main_returning("    let n: I64 = 9;\n    let a: F64 = n;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "let_int_to_f32",
        &main_returning("    let a: F32 = 9;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "typed_int_to_f64",
        &main_returning("    let a: F64 = 9i32;\n    return 0;"),
        "ype",
    );
}

#[test]
fn implicit_float_to_integer_is_rejected() {
    assert_rejected(
        "f64_to_i64",
        &main_returning("    let a: I64 = 9.0;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "f32_to_u8",
        &main_returning("    let a: U8 = 9.0f32;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "return_float_as_int",
        "function f() -> I64 begin\n    return 1.0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
        "ype",
    );
}

#[test]
fn implicit_float_width_change_is_rejected() {
    assert_rejected(
        "f64_to_f32",
        &main_returning("    let a: F32 = 9.0;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "f32_to_f64",
        &main_returning("    let a: F64 = 9.0f32;\n    return 0;"),
        "ype",
    );
}

#[test]
fn implicit_conversion_at_call_arguments_and_returns_is_rejected() {
    let callee = "function take(v: F64) -> I64 begin\n    return 0;\nend\n";
    assert_rejected(
        "arg_int_to_f64",
        &format!("{callee}function main() -> I64 begin\n    return take(9);\nend\n"),
        "ype",
    );
    assert_rejected(
        "arg_f32_to_f64",
        &format!("{callee}function main() -> I64 begin\n    return take(9.0f32);\nend\n"),
        "ype",
    );
    assert_rejected(
        "return_int_as_f64",
        "function f() -> F64 begin\n    return 1;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
        "ype",
    );
    assert_accepted(
        "arg_f64_ok",
        &format!("{callee}function main() -> I64 begin\n    return take(9.0);\nend\n"),
    );
}

#[test]
fn implicit_integer_to_float_is_rejected_for_ffi_arguments() {
    // Extern declarations follow the functions; plain `check` has no ffi.allow, so
    // an accepted call reports only the capability violation, never a type error.
    let decl = "extern \"C\" fn sqrt(x: F64) -> F64;\nextern \"C\" fn sqrtf(x: F32) -> F32;\n";
    for (name, body) in [
        ("ffi_int_to_f64", "let r: F64 = sqrt(9);"),
        (
            "ffi_int_var_to_f64",
            "let n: I64 = 9;\n    let r: F64 = sqrt(n);",
        ),
        ("ffi_int_to_f32", "let r: F32 = sqrtf(9);"),
        ("ffi_f64_to_f32", "let r: F32 = sqrtf(9.0);"),
        ("ffi_f32_to_f64", "let r: F64 = sqrt(9.0f32);"),
    ] {
        let source =
            format!("function main() -> I64 begin\n    {body}\n    return 0;\nend\n{decl}");
        let (ok, text) = check(name, &source);
        assert!(!ok, "{name}: must be rejected\n{text}");
        assert!(
            text.contains("TypeMismatch"),
            "{name}: want TypeMismatch\n{text}"
        );
    }
    let accepted = format!("function main() -> I64 begin\n    let r: F64 = sqrt(9.0);\n    let s: F32 = sqrtf(9.0f32);\n    return 0;\nend\n{decl}");
    let (_, text) = check("ffi_float_ok", &accepted);
    assert!(
        !text.contains("TypeMismatch"),
        "matching float FFI types are accepted\n{text}"
    );
}

#[test]
fn float_arithmetic_and_comparison_are_accepted_but_mixed_stays_rejected() {
    // PR-26a (NU-6): same-type float operations are accepted; the full matrix
    // is in `tests/float_arithmetic.rs`.
    for (name, body) in [
        ("add", "let a: F64 = 1.0;\n    let b: F64 = a + a;"),
        ("negate", "let a: F64 = 1.0;\n    let b: F64 = -a;"),
        ("less", "let a: F64 = 1.0;\n    let b: Bool = a < a;"),
        ("equal", "let a: F64 = 1.0;\n    let b: Bool = a == a;"),
        (
            "not_equal_f32",
            "let a: F32 = 1.0f32;\n    let b: Bool = a != a;",
        ),
    ] {
        assert_accepted(name, &main_returning(&format!("    {body}\n    return 0;")));
    }
    let (ok, text) = check(
        "equal_mixed",
        &main_returning("    let a: F64 = 1.0;\n    let b: Bool = a == 1;\n    return 0;"),
    );
    assert!(!ok, "int/float mixed equality must be rejected\n{text}");
}

#[test]
fn float_unsupported_operation_diagnostic_is_bilingual() {
    let source = main_returning("    let a: F64 = 1.0;\n    let b: F64 = a % a;\n    return 0;");
    assert_rejected("rem_msg", &source, "Operasi nombor titik terapung");
    assert_rejected("rem_msg_en", &source, "Floating-point operation");
}

// 3. Typed inputs: parameters, returns, fields, arrays -----------------------

#[test]
fn f64_and_f32_parameters_and_returns_round_trip() {
    let src = "function pass64(v: F64) -> F64 begin\n    return v;\nend\nfunction pass32(v: F32) -> F32 begin\n    return v;\nend\nfunction main() -> I64 begin\n    let a: F64 = pass64(41.75);\n    let b: F32 = pass32(1.5f32);\n    return (a as I64) + (b as I64);\nend\n";
    assert_eq!(exit_code("params", src), 42);
}

#[test]
fn float_locals_assign_and_reassign() {
    let src = main_returning(
        "    let a: F64 = 1.5;\n    let b: F32 = 2.5f32;\n    a = 40.25;\n    b = 3.75f32;\n    return (a as I64) + (b as I64);",
    );
    assert_eq!(exit_code("assign", &src), 43);
}

#[test]
fn float_struct_fields_use_layout_widths() {
    let src = "struct Sample begin\n    tag: U8;\n    lo: F32;\n    hi: F64;\nend\nfunction main() -> I64 begin\n    let s: Sample = Sample(7, 10.5f32, 20.5);\n    return (s.tag as I64) + (s.lo as I64) + (s.hi as I64);\nend\n";
    assert_eq!(exit_code("fields", src), 37);
}

#[test]
fn float_array_elements() {
    let src = "function main() -> I64 begin\n    let a: F64 = 1.5;\n    let b: F64 = 30.5;\n    let xs: [F64; 2] = [a, b];\n    let p: F32 = 4.5f32;\n    let q: F32 = 6.5f32;\n    let ys: [F32; 2] = [p, q];\n    return (xs[1] as I64) + (ys[0] as I64) + (ys[1] as I64);\nend\n";
    assert_eq!(exit_code("arrays", src), 40);
}

#[test]
fn float_values_pass_through_inout() {
    let src = "function bump(INOUT v: F64) begin\n    v = 8.5;\nend\nfunction main() -> I64 begin\n    let a: F64 = 1.0;\n    bump(a);\n    return a as I64;\nend\n";
    assert_eq!(exit_code("inout", src), 8);
}

// 4. Casts (NU-3) -------------------------------------------------------------

#[test]
fn integer_to_float_rounds_to_nearest_ties_to_even() {
    assert_eq!(
        equals("i2f32_tie_down", "", "16777217 as F32 as I64", "16777216"),
        0
    );
    assert_eq!(
        equals("i2f32_tie_up", "", "16777219 as F32 as I64", "16777220"),
        0
    );
    assert_eq!(
        equals("i2f32_exact", "", "16777216 as F32 as I64", "16777216"),
        0
    );
    assert_eq!(
        equals(
            "i2f64_tie_down",
            "",
            "9007199254740993 as F64 as I64",
            "9007199254740992"
        ),
        0
    );
    assert_eq!(
        equals(
            "i2f64_tie_up",
            "",
            "9007199254740995 as F64 as I64",
            "9007199254740996"
        ),
        0
    );
    assert_eq!(
        equals(
            "i2f64_exact",
            "",
            "9007199254740992 as F64 as I64",
            "9007199254740992"
        ),
        0
    );
}

#[test]
fn integer_to_float_respects_signedness_and_width() {
    assert_eq!(equals("i2f_negative", "", "-5 as F64 as I64", "-5"), 0);
    assert_eq!(equals("i2f_i8_min", "", "-128i8 as F64 as I64", "-128"), 0);
    assert_eq!(equals("i2f_u8_max", "", "255u8 as F64 as I64", "255"), 0);
    assert_eq!(
        equals(
            "i2f_u32_max",
            "",
            "4294967295u32 as F64 as I64",
            "4294967295"
        ),
        0
    );
    assert_eq!(
        equals(
            "i2f_i64_min",
            "",
            "-9223372036854775807 as F64 as I64",
            "-9223372036854775807 - 1"
        ),
        0
    );
    assert_eq!(
        equals(
            "i2f_u64_max_saturates_back",
            "",
            "18446744073709551615u64 as F64 as U64 as I64",
            "-1"
        ),
        0
    );
    assert_eq!(
        equals(
            "i2f_u64_big_rounds",
            "",
            "9223372036854775808u64 as F64 as U64 as I64",
            "-9223372036854775807 - 1"
        ),
        0
    );
}

#[test]
fn float_to_integer_truncates_toward_zero() {
    assert_eq!(equals("f2i_trunc_pos", "", "2.9 as I64", "2"), 0);
    assert_eq!(equals("f2i_trunc_neg", "", "-2.9 as I64", "-2"), 0);
    assert_eq!(equals("f2i_f32_trunc", "", "-7.99f32 as I32", "-7"), 0);
    assert_eq!(equals("f2i_zero", "", "0.0 as I64", "0"), 0);
    assert_eq!(equals("f2i_neg_zero", "", "-0.0 as I64", "0"), 0);
    assert_eq!(equals("f2i_tiny", "", "0.999 as I64", "0"), 0);
}

#[test]
fn float_to_integer_saturates_at_every_width() {
    assert_eq!(equals("sat_u8_hi", "", "300.7 as U8", "255"), 0);
    assert_eq!(equals("sat_u8_lo", "", "-1.5 as U8", "0"), 0);
    assert_eq!(equals("sat_i8_hi", "", "1000.0 as I8", "127"), 0);
    assert_eq!(equals("sat_i8_lo", "", "-1000.0 as I8", "-128"), 0);
    assert_eq!(equals("sat_i16_hi", "", "40000.0 as I16", "32767"), 0);
    assert_eq!(equals("sat_u16_hi", "", "70000.0 as U16", "65535"), 0);
    assert_eq!(
        equals("sat_i32_hi", "", "1000000000000.0 as I32", "2147483647"),
        0
    );
    assert_eq!(
        equals(
            "sat_i32_lo",
            "",
            "-1000000000000.0 as I32",
            "-2147483647 - 1"
        ),
        0
    );
    assert_eq!(
        equals("sat_u32_hi", "", "1000000000000.0 as U32", "4294967295"),
        0
    );
    assert_eq!(
        equals("sat_u32_f32", "", "5000000000.0f32 as U32", "4294967295"),
        0
    );
    assert_eq!(
        equals(
            "sat_i64_hi",
            "",
            "1000000000000000000000.0 as I64",
            "9223372036854775807"
        ),
        0
    );
    assert_eq!(
        equals(
            "sat_i64_lo",
            "",
            "-1000000000000000000000.0 as I64",
            "-9223372036854775807 - 1"
        ),
        0
    );
    assert_eq!(
        equals(
            "sat_u64_hi",
            "",
            "1000000000000000000000.0 as U64 as I64",
            "-1"
        ),
        0
    );
    assert_eq!(equals("sat_u64_lo", "", "-5.0 as U64 as I64", "0"), 0);
    let max64 = format!("{}.0", f64::MAX);
    assert_eq!(
        equals(
            "sat_f64_max_i64",
            "",
            &format!("{max64} as I64"),
            "9223372036854775807"
        ),
        0
    );
    let max32 = format!("{}.0f32", f32::MAX);
    assert_eq!(
        equals(
            "sat_f32_max_i64",
            "",
            &format!("{max32} as I64"),
            "9223372036854775807"
        ),
        0
    );
    assert_eq!(
        equals("sat_f32_max_i8", "", &format!("{max32} as I8"), "127"),
        0
    );
}

#[test]
fn float_to_integer_boundaries_are_exact() {
    // Largest binary64 below 2^63 converts exactly; 2^63 itself saturates.
    assert_eq!(
        equals(
            "bound_i64_exact",
            "",
            "9223372036854774784.0 as I64",
            "9223372036854774784"
        ),
        0
    );
    assert_eq!(
        equals(
            "bound_i64_pow63",
            "",
            "9223372036854775808.0 as I64",
            "9223372036854775807"
        ),
        0
    );
    assert_eq!(
        equals("bound_i32_exact", "", "2147483647.0 as I32", "2147483647"),
        0
    );
    assert_eq!(
        equals("bound_i32_next", "", "2147483648.0 as I32", "2147483647"),
        0
    );
    assert_eq!(
        equals(
            "bound_i32_min",
            "",
            "-2147483648.0 as I32",
            "-2147483647 - 1"
        ),
        0
    );
    assert_eq!(equals("bound_u8_exact", "", "255.0 as U8", "255"), 0);
    assert_eq!(equals("bound_u8_frac", "", "255.99 as U8", "255"), 0);
}

#[test]
fn float_to_float_casts_round_and_extend() {
    assert_eq!(equals("f32_to_f64", "", "2.5f32 as F64 as I64", "2"), 0);
    assert_eq!(equals("f64_to_f32", "", "7.75 as F32 as I64", "7"), 0);
    // binary32 rounding is visible after the round trip: 2^24 + 1 -> 2^24.
    assert_eq!(
        equals(
            "f64_to_f32_rounds",
            "",
            "16777217.0 as F32 as F64 as I64",
            "16777216"
        ),
        0
    );
    assert_eq!(
        equals("f64_keeps_2p24_plus_1", "", "16777217.0 as I64", "16777217"),
        0
    );
    // A finite binary64 beyond binary32 range becomes infinity, which saturates.
    let max64 = format!("{}.0", f64::MAX);
    assert_eq!(
        equals(
            "f64_to_f32_overflow",
            "",
            &format!("{max64} as F32 as I64"),
            "9223372036854775807"
        ),
        0
    );
    assert_eq!(equals("same_type_cast", "", "3.5 as F64 as I64", "3"), 0);
}

#[test]
fn float_casts_work_on_locals_and_call_results() {
    let src = "function half_up(v: F64) -> F64 begin\n    return v;\nend\nfunction main() -> I64 begin\n    let n: I64 = 300;\n    let f: F64 = n as F64;\n    let g: F64 = half_up(f);\n    let u: U8 = g as U8;\n    return u as I64;\nend\n";
    assert_eq!(exit_code("local_casts", src), 255);
}

#[test]
fn malay_aliases_work_for_float_cast_and_f32_type() {
    let src = "function main() -> I64 begin\n    let a: F32 = 6.5f32;\n    let b: F64 = a SEBAGAI F64;\n    return b SEBAGAI I64;\nend\n";
    assert_eq!(exit_code("malay", src), 6);
}

#[test]
fn float_cast_result_rejects_implicit_conversion() {
    assert_rejected(
        "cast_result_f64_to_f32",
        &main_returning("    let a: F32 = 1 as F64;\n    return 0;"),
        "ype",
    );
    assert_rejected(
        "cast_result_to_int",
        &main_returning("    let a: I64 = 1.5 as F64;\n    return 0;"),
        "ype",
    );
}

#[test]
fn non_numeric_float_casts_stay_invalid() {
    assert_rejected(
        "bool_to_f64",
        &main_returning("    let a: F64 = true as F64;\n    return 0;"),
        "nvalid cast",
    );
    assert_rejected(
        "f64_to_bool",
        &main_returning("    let a: Bool = 1.0 as Bool;\n    return 0;"),
        "nvalid cast",
    );
}

#[test]
fn existing_integer_programs_are_unchanged() {
    assert_eq!(exit_code("int_ret", &main_returning("    return 9;")), 9);
    assert_eq!(
        exit_code(
            "int_widths",
            &main_returning("    let a: U8 = 250;\n    let b: I32 = 100000;\n    return (a as I64) + (b as I64) - 100000;")
        ),
        250
    );
}
