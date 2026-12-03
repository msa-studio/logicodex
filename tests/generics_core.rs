//! PR-11 Generics core (RFC-B-GEN GN-1..GN-4, GN-6, D13).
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
        "logicodex_generics_{name}_{}_{unique}",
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
