//! Stage B PR-16 `core.array` Stage 1 (AR-1..AR-4).
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path. Native-run tests observe real exit
//! codes and the D1 emergency record on stderr.

#[path = "support/ldx_categories.inc"]
mod ldx;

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
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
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
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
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
    // DEFECT-PIN-INVERTED (SR-3 / A26b2-1 Q26B2-4): LG-001 fixed; the same
    // program now compiles (callee-copy ABI). Old: compile failed with
    // "Call parameter type does not match function signature".
    let source = "function first(xs: [I64; 3]) -> I64 begin\n    return xs[0];\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    return first(xs);\nend\n";
    let (check_ok, out) = check("pin_let_param", source);
    assert!(check_ok, "{out}");
    let (ok, out, _) = compile("pin_let_param", source);
    assert!(ok, "LG-001 fixed: by-value array parameter compiles\n{out}");
    assert!(
        !out.contains("Call parameter type does not match function signature"),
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
    let source = "function main() -> I64 begin\n    let a: U8 = 10;\n    let b: U8 = 20;\n    let xs: [U8; 2] = [a, b];\n    xs[0] = 1;\n    return (xs[0] + xs[1]) as I64;\nend\n";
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
        out.contains("Arrays of owned text (STR[N]) are not supported in Stage B"),
        "{out}"
    );
}

// AR-3 `array_len` -----------------------------------------------------------------

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\n    return 0;\nend\n")
}

#[test]
fn array_len_is_a_compile_time_constant() {
    let source = main_fn(
        "    let xs: [I64; 5] = [1, 2, 3, 4, 5];\n    if array_len(xs) != 5 begin return 11; end\n    let n: I64 = array_len(xs);\n    if n != 5 begin return 12; end\n    if xs[array_len(xs) - 1] != 5 begin return 13; end",
    );
    let (ir, code, _) = run_native("len_const", &source);
    assert_eq!(code, 0);
    assert!(ir.contains("[5 x i64]"), "{ir}");
}

#[test]
fn array_len_does_not_read_or_consume_the_array() {
    let source = main_fn(
        "    let xs: [I64; 3] = [4, 5, 6];\n    let n: I64 = array_len(xs);\n    xs[0] = 9;\n    if array_len(xs) != n begin return 11; end\n    if xs[0] != 9 begin return 12; end",
    );
    assert_eq!(run_native("len_no_use", &source).1, 0);
}

#[test]
fn array_len_preserves_integer_widths() {
    let source = "function main() -> I64 begin\n    let a: U8 = 10;\n    let b: U8 = 20;\n    let xs: [U8; 2] = [a, b];\n    let w: I16 = 1;\n    let ys: [I16; 4] = [w, w, w, w];\n    return array_len(xs) + array_len(ys) * 10;\nend\n";
    let (ir, code, _) = run_native("len_widths", source);
    assert_eq!(code, 42);
    assert!(ir.contains("[2 x i8]") && ir.contains("[4 x i16]"), "{ir}");
}

#[test]
fn array_len_of_let_local_and_ubah_parameter() {
    let source = "function fill(UBAH xs: [I64; 4]) -> I64 begin\n    let i: I64 = 0;\n    while i < array_len(xs) begin\n        xs[i] = i + 1;\n        i = i + 1;\n    end\n    return array_len(xs);\nend\nfunction main() -> I64 begin\n    let xs: [I64; 4] = [0, 0, 0, 0];\n    let n: I64 = fill(xs);\n    return n * 10 + xs[3];\nend\n";
    assert_eq!(run_native("len_ubah", source).1, 44);
}

#[test]
fn array_len_length_comes_from_the_type_not_the_literal() {
    let source =
        main_fn("    let xs: [I64; 1] = [7];\n    if array_len(xs) != 1 begin return 11; end");
    assert_eq!(run_native("len_one", &source).1, 0);
}

#[test]
fn array_len_rejects_non_arrays_and_wrong_arity() {
    assert_rejected(
        "len_int",
        &main_fn("    let x: I64 = 3;\n    let n: I64 = array_len(x);"),
        "TypeMismatch",
    );
    assert_rejected(
        "len_literal_array",
        &main_fn("    let n: I64 = array_len([1, 2]);"),
        "TypeMismatch",
    );
    assert_rejected(
        "len_no_args",
        &main_fn("    let n: I64 = array_len();"),
        "TypeMismatch",
    );
    assert_rejected(
        "len_two_args",
        &main_fn("    let xs: [I64; 2] = [1, 2];\n    let n: I64 = array_len(xs, xs);"),
        "TypeMismatch",
    );
}

#[test]
fn array_len_rejects_text_element_arrays_per_fut_29() {
    let param = "function f(UBAH xs: [STR[4]; 2]) -> I64 begin\n    return array_len(xs);\nend\nfunction main() -> I64 begin\n    return 0;\nend\n";
    assert_rejected("len_text_param", param, "TypeMismatch");
    let local = main_fn(
        "    let a: STR[4] = \"a\";\n    let b: STR[4] = \"b\";\n    let xs: [STR[4]; 2] = [a, b];\n    let n: I64 = array_len(xs);",
    );
    assert_rejected("len_text_local", &local, "TypeMismatch");
}

#[test]
fn array_len_malay_alias_lives_only_in_the_dictionary() {
    let dict = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("dict/core_map.json"))
        .expect("read dictionary");
    assert!(dict.contains("\"canonical\": \"array_len\""));
    assert!(dict.contains("\"primary_ms\": \"tatasusunan_panjang\""));
    for file in [
        "src/hir.rs",
        "src/hir/builtins.rs",
        "src/hir/context.rs",
        "src/hir/model.rs",
        "src/hir/symbols.rs",
        "src/semantic_gate.rs",
        "src/semantic_gate/arrays.rs",
        "src/semantic_gate/callables.rs",
        "src/semantic_gate/context.rs",
        "src/semantic_gate/control_flow.rs",
        "src/semantic_gate/ffi.rs",
        "src/semantic_gate/generics.rs",
        "src/semantic_gate/io.rs",
        "src/semantic_gate/metadata.rs",
        "src/semantic_gate/numerics.rs",
        "src/semantic_gate/ownership.rs",
        "src/semantic_gate/tests.rs",
        "src/semantic_gate/text.rs",
        "src/semantic_gate/types.rs",
        "src/semantic_gate/validated.rs",
        "src/codegen.rs",
    ] {
        let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file))
            .expect("read source");
        assert!(!source.contains("tatasusunan_panjang"), "{file}");
    }
}

// Bounds contract through the normal import path (AR-2, AR-4) -------------------

/// Importing programs use top-level statements; `main` would be a duplicate.
fn run_imported(name: &str, source: &str) -> (i32, String, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        run.status.code().expect("exit code"),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
    )
}

#[test]
fn imported_core_array_supports_array_len_and_in_bounds_access() {
    let source = "import core.array;\nfunction probe() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    let i: I64 = array_len(xs) - 1;\n    return xs[i];\nend\nPAPAR probe();\n";
    let (code, stdout, _) = run_imported("import_ok", source);
    assert_eq!((code, stdout.trim()), (0, "30"));
}

#[test]
fn imported_core_array_bounds_failure_is_runtime_1001() {
    if !linux_x86_64() {
        return;
    }
    let source = "import core.array;\nfunction probe() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    let i: I64 = array_len(xs);\n    return xs[i];\nend\nPAPAR probe();\n";
    let (code, _, stderr) = run_imported("import_oob", source);
    assert_eq!((code, stderr.as_str()), (70, "logicodex-rt:1001\n"));
    let negative = "import core.array;\nfunction probe() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    let i: I64 = 0 - 1;\n    xs[i] = 1;\n    return 0;\nend\nPAPAR probe();\n";
    let (code, _, stderr) = run_imported("import_oob_neg", negative);
    assert_eq!((code, stderr.as_str()), (70, "logicodex-rt:1001\n"));
}

#[test]
fn constant_index_out_of_range_is_rejected_at_compile_time() {
    assert_rejected(
        "const_oob",
        "import core.array;\nfunction probe() -> I64 begin\n    let xs: [I64; 3] = [10, 20, 30];\n    return xs[3];\nend\nPAPAR probe();\n",
        "IndexOutOfBounds",
    );
}

#[test]
fn malay_alias_resolves_to_array_len() {
    let source = "function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    return tatasusunan_panjang(xs);\nend\n";
    assert_eq!(run_native("malay_alias", source).1, 3);
}
