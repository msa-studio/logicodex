//! Stage B PR-08 `PAPAR` / `print` text output (OUT-1).
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path. The pin tests at the top describe the
//! behaviour that must not change; they passed on baseline `80c856f`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_papar_{name}_{}_{unique}",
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

fn logicodex(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\n    return 0;\nend\n")
}

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// Compile hosted; returns the scratch dir holding `main`.
fn build(name: &str, source: &str) -> PathBuf {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    dir
}

/// Hosted compile and run: (stdout bytes, exit code, stderr).
fn run(name: &str, source: &str) -> (Vec<u8>, i32, Vec<u8>) {
    let dir = build(name, source);
    let out = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        out.stdout,
        out.status.code().expect("exit code"),
        out.stderr,
    )
}

/// Freestanding object compile: (IR text, undefined symbols).
fn freestanding(name: &str, source: &str) -> (String, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{name}: {}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .map(|n| String::from_utf8_lossy(&n.stdout).into_owned())
        .unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    (ir, nm)
}

// Pins: unchanged by PR-08 -------------------------------------------------

const INTEGERS: &str =
    "    print(42);\n    print(-7);\n    print(0);\n    print(9223372036854775807);\n    print(-9223372036854775807 - 1);";

#[test]
fn integer_print_is_byte_identical() {
    if !linux_x86_64() {
        return;
    }
    let (stdout, code, stderr) = run("int", &main_fn(INTEGERS));
    assert_eq!(code, 0);
    assert!(stderr.is_empty());
    assert_eq!(
        stdout,
        b"42\n-7\n0\n9223372036854775807\n-9223372036854775808\n"
    );
}

#[test]
fn integer_print_lowers_to_the_runtime_print_function_only() {
    let dir = build("int_ir", &main_fn("    print(42);"));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        ir.contains("call void @logicodex_print_i64(i64 42)"),
        "{ir}"
    );
    assert!(!ir.contains("syscall"), "{ir}");
}

#[test]
fn freestanding_print_is_unchanged() {
    let (ir, undefined) = freestanding("fs_print", &main_fn("    print(7);\n    print(\"hi\");"));
    assert!(ir.contains("call void @logicodex_print_i64(i64 7)"), "{ir}");
    // A literal keeps its previous freestanding lowering.
    assert!(ir.contains("call void @logicodex_print_i64(i64 2)"), "{ir}");
    assert!(
        !ir.contains("syscall") && !ir.contains("print_text"),
        "{ir}"
    );
    assert_eq!(undefined.trim(), "U logicodex_print_i64");
}
