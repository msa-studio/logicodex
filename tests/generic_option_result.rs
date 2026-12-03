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
    assert!(!ir.contains("Option<"), "scalar forms create no instance\n{ir}");
    assert!(!ir.contains("Result<"), "scalar forms create no instance\n{ir}");
}
