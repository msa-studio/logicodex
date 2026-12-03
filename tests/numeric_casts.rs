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
