//! Stage B PR-16 `core.array` Stage 1 (AR-1..AR-4).
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path. Native-run tests observe real exit
//! codes and the D1 emergency record on stderr.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_array1_{name}_{}_{unique}",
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
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

#[allow(dead_code)]
fn assert_rejected(name: &str, source: &str, code: &str) {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure\n{out}");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
}

/// Compile only: (success, rendered output, IR text when written).
fn compile(name: &str, source: &str) -> (bool, String, Option<String>) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    let ir = fs::read_to_string(dir.join("main.ll")).ok();
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output), ir)
}

/// Native compile + run: (IR text, exit code, stderr).
fn run_native(name: &str, source: &str) -> (String, i32, String) {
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
    (
        ir,
        run.status.code().expect("exit code"),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

// Pinned behavior that exists before PR-16 and must not change ------------------

#[test]
fn pin_inout_array_parameter_mutates_caller_storage() {
    let source = "function setfirst(UBAH xs: [I64; 3]) begin\n    xs[0] = 7;\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    setfirst(xs);\n    return xs[0] + xs[2];\nend\n";
    let (_, code, _) = run_native("pin_ubah", source);
    assert_eq!(code, 37);
}

#[test]
fn pin_by_value_array_parameter_is_still_a_codegen_barrier() {
    let source = "function first(xs: [I64; 3]) -> I64 begin\n    return xs[0];\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    return first(xs);\nend\n";
    let (check_ok, out) = check("pin_let_param", source);
    assert!(check_ok, "{out}");
    let (ok, out, _) = compile("pin_let_param", source);
    assert!(!ok, "by-value array ABI is outside PR-16\n{out}");
    assert!(
        out.contains("Call parameter type does not match function signature"),
        "{out}"
    );
}

#[test]
fn pin_bounds_failure_is_runtime_1001() {
    if !linux_x86_64() {
        return;
    }
    let local = "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 5;\n    return a[i];\nend\n";
    let (_, code, stderr) = run_native("pin_oob_local", local);
    assert_eq!((code, stderr.as_str()), (70, "logicodex-rt:1001\n"));
    let param = "function get(UBAH xs: [I64; 2], i: I64) -> I64 begin\n    return xs[i];\nend\nfunction main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    return get(a, 5);\nend\n";
    let (_, code, stderr) = run_native("pin_oob_param", param);
    assert_eq!((code, stderr.as_str()), (70, "logicodex-rt:1001\n"));
}

#[test]
fn pin_narrow_integer_array_widths() {
    let source = "function main() -> I64 begin\n    let a: U8 = 10;\n    let b: U8 = 20;\n    let xs: [U8; 2] = [a, b];\n    xs[0] = 1;\n    return xs[0] + xs[1];\nend\n";
    let (ir, code, _) = run_native("pin_u8_array", source);
    assert_eq!(code, 21);
    assert!(ir.contains("[2 x i8]"), "{ir}");
}

#[test]
fn pin_text_element_arrays_stay_rejected_at_codegen() {
    let source = "function main() -> I64 begin\n    let a: STR[4] = \"a\";\n    let b: STR[4] = \"b\";\n    let xs: [STR[4]; 2] = [a, b];\n    return 0;\nend\n";
    let (ok, out, _) = compile("pin_text_array", source);
    assert!(!ok, "{out}");
    assert!(
        out.contains("owned text (STR[N]) array elements are not lowered in Stage B"),
        "{out}"
    );
}
