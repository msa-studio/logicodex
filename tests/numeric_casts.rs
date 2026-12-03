//! PR-14 typed integer literals and explicit casts (NU-2, NU-3, NU-4).
//!
//! Every test runs through the production CLI (source -> HIR -> `semantic_gate`
//! -> LLVM); native-run tests observe real exit codes and compile-fail tests
//! observe the catalog diagnostics. F32/F64 values are PR-15: float casts are
//! rejected here, not implemented.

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
        "logicodex_numcasts_{name}_{}_{unique}",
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

/// Native compile + run: exit code of the produced program.
fn exit_code(name: &str, source: &str) -> i32 {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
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

// 0. Pins: behavior that must not change ------------------------------------

#[test]
fn pin_unsuffixed_literal_defaults_to_i64() {
    assert_eq!(exit_code("pin_i64", &main_returning("    return 9;")), 9);
    // Beyond i32: only an I64 default holds this and survives a shift back.
    let src = main_returning("    let a: I64 = 4294967296;\n    return a / 1073741824;");
    assert_eq!(exit_code("pin_i64_wide", &src), 4);
}

#[test]
fn pin_unsuffixed_literal_fits_narrow_context() {
    let src = main_returning("    let a: U8 = 250;\n    return a;");
    assert_eq!(exit_code("pin_u8_ctx", &src), 250);
}

#[test]
fn pin_unsuffixed_i64_overflow_is_a_lex_error() {
    let src = main_returning("    return 9223372036854775808;");
    let (ok, text) = check("pin_overflow", &src);
    assert!(!ok, "{text}");
    assert!(text.contains("9223372036854775808"), "{text}");
}

#[test]
fn pin_field_access_after_integer_grammar() {
    let src = "struct P begin\n    x: I64;\n    y: I64;\nend\nfunction main() -> I64 begin\n    let p: P = P(3, 4);\n    return p.x + p.y;\nend\n";
    assert_eq!(exit_code("pin_field", src), 7);
}

#[test]
fn pin_division_by_constant_zero_is_rejected() {
    assert_rejected(
        "pin_div0",
        &main_returning("    let a: I64 = 4;\n    return a / 0;"),
        "ivision",
    );
}

// 1. NU-2 typed literals -----------------------------------------------------

/// Program that returns 1 when `ty` literal `lit` equals itself after one more
/// round trip through a local, 2 otherwise: proves the literal is accepted at
/// its exact boundary and keeps its type.
fn boundary_accepts(ty: &str, lit: &str) -> i32 {
    let src = main_returning(&format!(
        "    let a: {ty} = {lit};\n    let b: {ty} = {lit};\n    if a == b begin\n        return 1;\n    end\n    return 2;"
    ));
    exit_code(&format!("lit_{ty}_{}", lit.replace('-', "m")), &src)
}

#[test]
fn typed_literals_accept_every_boundary() {
    for (ty, min, max) in [
        ("I8", "-128i8", "127i8"),
        ("U8", "0u8", "255u8"),
        ("I16", "-32768i16", "32767i16"),
        ("U16", "0u16", "65535u16"),
        ("I32", "-2147483648i32", "2147483647i32"),
        ("U32", "0u32", "4294967295u32"),
        ("I64", "-9223372036854775808i64", "9223372036854775807i64"),
        ("U64", "0u64", "18446744073709551615u64"),
    ] {
        assert_eq!(boundary_accepts(ty, min), 1, "{ty} min {min}");
        assert_eq!(boundary_accepts(ty, max), 1, "{ty} max {max}");
    }
}

#[test]
fn typed_literal_values_are_exact() {
    // 255u8 is 255 (zero-extended), -1i8 stays negative, u64 max wraps to 0 on +1.
    assert_eq!(
        exit_code(
            "v_u8",
            &main_returning("    let a: U8 = 255u8;\n    return a;")
        ),
        255
    );
    let neg = main_returning(
        "    let a: I8 = -1i8;\n    if a < 0 begin\n        return 1;\n    end\n    return 2;",
    );
    assert_eq!(exit_code("v_i8", &neg), 1);
    let wrap = main_returning(
        "    let a: U64 = 18446744073709551615u64;\n    let b: U64 = a + 1u64;\n    if b == 0u64 begin\n        return 1;\n    end\n    return 2;",
    );
    assert_eq!(exit_code("v_u64", &wrap), 1);
}

#[test]
fn out_of_range_typed_literals_are_rejected_not_truncated() {
    for (ty, lit) in [
        ("U8", "256u8"),
        ("U8", "-1u8"),
        ("I8", "128i8"),
        ("I8", "-129i8"),
        ("U16", "65536u16"),
        ("I16", "32768i16"),
        ("I16", "-32769i16"),
        ("I32", "2147483648i32"),
        ("I32", "-2147483649i32"),
        ("U32", "4294967296u32"),
        ("I64", "9223372036854775808i64"),
        ("U64", "-1u64"),
    ] {
        let src = main_returning(&format!("    let a: {ty} = {lit};\n    return 0;"));
        let (ok, text) = check(&format!("oor_{ty}"), &src);
        assert!(!ok, "{lit} must be rejected\n{text}");
        assert!(
            text.contains("out of range") && text.contains("di luar julat"),
            "{lit}: catalog diagnostic expected\n{text}"
        );
    }
}

#[test]
fn typed_literal_beyond_u64_is_rejected() {
    let src = main_returning("    let a: U64 = 18446744073709551616u64;\n    return 0;");
    let (ok, text) = check("beyond_u64", &src);
    assert!(!ok, "{text}");
    assert!(text.contains("18446744073709551616u64"), "{text}");
}

#[test]
fn malformed_suffixes_are_not_typed_literals() {
    for lit in ["10i33", "10u128", "10i32x", "10I32"] {
        let src = main_returning(&format!("    let a: I64 = {lit};\n    return 0;"));
        let (ok, text) = check("bad_suffix", &src);
        assert!(!ok, "{lit} must not compile\n{text}");
    }
}

#[test]
fn typed_literal_zero_divisor_is_rejected() {
    assert_rejected(
        "typed_div0",
        &main_returning("    let a: U8 = 4u8;\n    let b: U8 = a / 0u8;\n    return 0;"),
        "ivision",
    );
}

// 2. NU-3 explicit casts -----------------------------------------------------

fn cast_returns(name: &str, body: &str) -> i32 {
    exit_code(name, &main_returning(body))
}

#[test]
fn integer_to_integer_casts_wrap_in_twos_complement() {
    // narrowing truncates: 300 -> 44; 4294967297 -> 1 as U32
    assert_eq!(
        cast_returns("c_300_u8", "    let a: U8 = 300 as U8;\n    return a;"),
        44
    );
    assert_eq!(
        cast_returns(
            "c_wide_u32",
            "    let a: U32 = 4294967297 as U32;\n    return a;"
        ),
        1
    );
    // sign reinterpretation: 255u8 as I8 is -1; -1 as U8 is 255
    let neg = "    let a: I8 = 255u8 as I8;\n    if a < 0 begin\n        return 1;\n    end\n    return 2;";
    assert_eq!(cast_returns("c_u8_i8", neg), 1);
    assert_eq!(
        cast_returns("c_neg_u8", "    let a: U8 = (-1) as U8;\n    return a;"),
        255
    );
    // widening extends by the *source* signedness: -1i8 -> U16 is 65535, 200u8 -> I64 is 200
    assert_eq!(
        cast_returns(
            "c_i8_u16",
            "    let a: U16 = -1i8 as U16;\n    return a / 256;"
        ),
        255
    );
    assert_eq!(
        cast_returns("c_u8_i64", "    let a: I64 = 200u8 as I64;\n    return a;"),
        200
    );
    // -1i8 -> I64 stays -1; I64 -> U64 and back is the same bits
    let wide = "    let a: I64 = -1i8 as I64;\n    if a < 0 begin\n        return 1;\n    end\n    return 2;";
    assert_eq!(cast_returns("c_i8_i64", wide), 1);
    let round = "    let a: I64 = -5;\n    let b: U64 = a as U64;\n    let back: I64 = b as I64;\n    return back + 10;";
    assert_eq!(cast_returns("c_roundtrip", round), 5);
    // U32 -> I32 wraps negative
    let wrap = "    let a: I32 = 4294967295u32 as I32;\n    if a < 0 begin\n        return 1;\n    end\n    return 2;";
    assert_eq!(cast_returns("c_u32_i32", wrap), 1);
}

#[test]
fn cast_works_on_locals_and_chains() {
    let src = "    let big: I64 = 513;\n    let a: U8 = big as U8;\n    return a;";
    assert_eq!(cast_returns("c_local", src), 1);
    assert_eq!(
        cast_returns("c_chain", "    let a: I8 = 300 as U8 as I8;\n    return a;"),
        44
    );
    assert_eq!(
        cast_returns(
            "c_same",
            "    let a: I64 = 7;\n    let b: I64 = a as I64;\n    return b;"
        ),
        7
    );
}

#[test]
fn malay_alias_sebagai_is_the_same_cast() {
    let src = main_returning("    let a: U8 = 300 SEBAGAI U8;\n    return a;");
    assert_eq!(exit_code("c_sebagai", &src), 44);
    let upper = main_returning("    let a: U8 = 300 AS U8;\n    return a;");
    assert_eq!(exit_code("c_as_upper", &upper), 44);
}

#[test]
fn cast_binds_tighter_than_multiplication() {
    // 2 * ((130 as I8) as I64) = 2 * -126 = -252 (negative); loose binding would give 4.
    let src = "    let r: I64 = 2 * 130 as I8 as I64;\n    if r < 0 begin\n        return 1;\n    end\n    return 2;";
    assert_eq!(cast_returns("c_prec", src), 1);
}

// 3. No implicit numeric conversion ----------------------------------------

#[test]
fn implicit_conversion_of_new_surface_values_is_rejected() {
    for (name, body) in [
        ("binding_literal", "    let a: I64 = 5u8;\n    return a;"),
        ("binding_cast", "    let a: I64 = 5 as U8;\n    return a;"),
        ("return_literal", "    return 5u8;"),
        (
            "assign",
            "    let a: I64 = 1;\n    a = 5i32;\n    return a;",
        ),
        (
            "operand_literals",
            "    let a: I64 = 5u8 + 6i32;\n    return a;",
        ),
        (
            "operand_cast",
            "    let a: I64 = 5;\n    let b: I64 = (a as U8) + a;\n    return b;",
        ),
        (
            "comparison",
            "    let a: I64 = 5;\n    if a < 5u8 begin\n        return 1;\n    end\n    return 2;",
        ),
        (
            "equality",
            "    let a: I64 = 5;\n    if a == 5u8 begin\n        return 1;\n    end\n    return 2;",
        ),
    ] {
        let (ok, text) = check(name, &main_returning(body));
        assert!(!ok, "{name}: expected rejection\n{text}");
        assert!(
            text.contains("conversion") || text.contains("mismatch") || text.contains("operand"),
            "{name}: expected a catalog diagnostic\n{text}"
        );
    }
}

#[test]
fn implicit_conversion_at_call_arguments_is_rejected() {
    let src = "function take(x: I64) -> I64 begin\n    return x;\nend\nfunction main() -> I64 begin\n    return take(5u8);\nend\n";
    assert_rejected("call_arg", src, "mplicit");
}

#[test]
fn matching_typed_values_are_accepted() {
    let src = main_returning(
        "    let a: U8 = 5u8;\n    let b: U8 = a + 6u8;\n    let wide: I64 = b as I64;\n    return wide;",
    );
    assert_eq!(exit_code("typed_match", &src), 11);
}

// 4. Invalid casts -----------------------------------------------------------

#[test]
fn non_numeric_casts_are_rejected() {
    assert_rejected(
        "bool_cast",
        &main_returning("    let a: I64 = true as I64;\n    return a;"),
        "nvalid cast",
    );
    assert_rejected(
        "i64_to_bool",
        &main_returning("    let a: I64 = 1;\n    let b: Bool = a as Bool;\n    return 0;"),
        "nvalid cast",
    );
}

#[test]
fn float_casts_are_deferred_to_pr15() {
    // F32/F64 values and float conversion lowering are PR-15; PR-14 keeps them
    // rejected rather than guessing host float semantics.
    assert_rejected(
        "int_to_f64",
        &main_returning("    let a: I64 = 1;\n    let b: F64 = a as F64;\n    return 0;"),
        "nvalid cast",
    );
    assert_rejected(
        "f64_to_int",
        "function f(v: F64) -> I64 begin\n    return v as I64;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
        "nvalid cast",
    );
}

#[test]
#[ignore = "PR-15: needs F32/F64 values (NU-3 float->int saturates, NaN -> 0)"]
fn float_to_integer_saturates_and_nan_is_zero() {
    unreachable!("blocked on PR-15 float value lowering");
}

#[test]
#[ignore = "PR-15: needs F32/F64 values (NU-3 integer->float rounds to nearest)"]
fn integer_to_float_rounds_to_nearest() {
    unreachable!("blocked on PR-15 float value lowering");
}
