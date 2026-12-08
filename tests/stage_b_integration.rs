//! Stage B integration suite (A28-2 §4): at least 12 programs, each
//! combining at least 2 of the required areas, covering every area at least
//! once across the suite. Each program is compiled and run through the real
//! production CLI with its documented flags; stdout is compared against a
//! committed golden file and the exit code is asserted against a real run
//! (never assumed). See `tests/fixtures/stage_b_integration/README.md` for
//! two compiler quirks found while building this suite and deliberately
//! avoided (not fixed -- out of scope per A28-2 §6/§7).
//!
//! Area coverage (program -> areas):
//!   p01 Option/Result generics + numeric widths/casts/F64
//!   p02 text intrinsics w/ fixed arrays + struct STR[N] + Copy array by value
//!   p03 (Malay) struct STR[N] fields + numeric casts
//!   p04 I64 channels (--profile actor) + Option/Result generics
//!   p05 file I/O via file_read_at, with error paths + text intrinsics
//!   p06 (Malay) stdin_read_line (IO-8) + numeric casts
//!   p07 std.path + text intrinsics w/ fixed arrays
//!   p08 (Malay) runtime failure (exit 70, D1) + struct STR[N] fields
//!   p09 `logicodex test` + Option/Result generics
//!   p10 --target freestanding --emit-ir + Option/Result + numeric casts
//!   p11 --target wasm --emit-ir + Option/Result generics
//!   p12 (Malay) I64 channels (--profile actor) + numeric casts

#[path = "support/mod.inc"]
mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use support::corpus::root;

fn fixtures_dir() -> PathBuf {
    root().join("tests/fixtures/stage_b_integration")
}

fn golden(name: &str) -> String {
    fs::read_to_string(fixtures_dir().join("goldens").join(format!("{name}.out")))
        .unwrap_or_else(|e| panic!("read golden {name}: {e}"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "logicodex_stage_b_integration_{name}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(out: &Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

fn logicodex() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    cmd.env("LOGICODEX_STD", root().join("lib"));
    cmd
}

/// Compiles `source_path` (already on disk) with `extra_args`, links a native
/// executable at `exe`, and asserts the compile succeeded.
fn compile_native(source_path: &Path, exe: &Path, extra_args: &[&str]) {
    let out = logicodex()
        .arg("compile")
        .args(extra_args)
        .arg(source_path)
        .arg("-o")
        .arg(exe)
        .output()
        .expect("spawn logicodex compile");
    assert!(
        out.status.success(),
        "compile {} failed:\n{}",
        source_path.display(),
        render(&out)
    );
}

/// Runs `exe` with `stdin`, returns (exit code, stdout, stderr).
fn run(exe: &Path, stdin: Option<&str>) -> (i32, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn program");
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .expect("child stdin")
            .write_all(input.as_bytes())
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait for program");
    (
        out.status.code().expect("exit code"),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Compiles the named fixture natively (no extra flags), runs it with no
/// stdin, and asserts exit code 0 and the matching golden stdout.
fn compile_run_assert(name: &str, file: &str) {
    let dir = scratch(name);
    let exe = dir.join(name);
    compile_native(&fixtures_dir().join(file), &exe, &[]);
    let (code, stdout, stderr) = run(&exe, None);
    assert_eq!(code, 0, "{name}: exit code\nstderr:\n{stderr}");
    assert_eq!(stdout, golden(name), "{name}: stdout");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p01_option_result_numeric_f64() {
    compile_run_assert("p01", "p01_option_result_numeric_f64.ldx");
}

#[test]
fn p02_text_fixed_arrays_struct_copy() {
    compile_run_assert("p02", "p02_text_fixed_arrays_struct_copy.ldx");
}

#[test]
fn p03_struct_str_numeric_ms() {
    compile_run_assert("p03", "p03_struct_str_numeric_ms.ldx");
}

#[test]
fn p04_actor_channel_option() {
    let dir = scratch("p04");
    let exe = dir.join("p04");
    compile_native(
        &fixtures_dir().join("p04_actor_channel_option.ldx"),
        &exe,
        &["--profile", "actor"],
    );
    let (code, stdout, stderr) = run(&exe, None);
    assert_eq!(code, 0, "p04: exit code\nstderr:\n{stderr}");
    assert_eq!(stdout, golden("p04"), "p04: stdout");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p05_file_read_at_errors() {
    let dir = scratch("p05");
    let data_path = fixtures_dir().join("data/p05_input.txt");
    let template = fs::read_to_string(fixtures_dir().join("p05_file_read_at_errors.ldx"))
        .expect("read p05 template");
    let source = template.replace(
        "__STAGE_B_INPUT_FILE__",
        data_path.to_str().expect("utf8 path"),
    );
    let source_path = dir.join("p05_file_read_at_errors.ldx");
    fs::write(&source_path, &source).expect("write substituted p05 source");
    let exe = dir.join("p05");
    compile_native(&source_path, &exe, &["--grant", "storage.read"]);
    let (code, stdout, stderr) = run(&exe, None);
    assert_eq!(code, 0, "p05: exit code\nstderr:\n{stderr}");
    assert_eq!(stdout, golden("p05"), "p05: stdout");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p06_stdin_read_line_numeric_ms() {
    let dir = scratch("p06");
    let exe = dir.join("p06");
    compile_native(
        &fixtures_dir().join("p06_stdin_read_line_numeric_ms.ldx"),
        &exe,
        &[],
    );
    let (code, stdout, stderr) = run(&exe, Some("ok\nthis-line-is-way-too-long-to-fit\n"));
    assert_eq!(code, 0, "p06: exit code\nstderr:\n{stderr}");
    assert_eq!(stdout, golden("p06"), "p06: stdout");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p07_std_path_text() {
    compile_run_assert("p07", "p07_std_path_text.ldx");
}

#[test]
fn p08_runtime_failure_d1_struct_ms() {
    let dir = scratch("p08");
    let exe = dir.join("p08");
    compile_native(
        &fixtures_dir().join("p08_runtime_failure_d1_struct_ms.ldx"),
        &exe,
        &[],
    );
    let (code, stdout, stderr) = run(&exe, None);
    assert_eq!(
        code, 70,
        "p08: exit code (D1) \nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert_eq!(stdout, golden("p08"), "p08: stdout must be empty");
    assert!(
        stderr.contains("logicodex-rt:1001"),
        "p08: expected a D1 record on stderr, got:\n{stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p09_test_function_option_result() {
    let out = logicodex()
        .arg("test")
        .arg(fixtures_dir().join("p09_test_function_option_result.ldx"))
        .output()
        .expect("spawn logicodex test");
    assert!(
        out.status.success(),
        "p09: `logicodex test` must pass:\n{}",
        render(&out)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).into_owned(),
        golden("p09"),
        "p09: stdout"
    );
}

#[test]
fn p10_freestanding_option_numeric() {
    // Native run is the golden-stdout vehicle (freestanding has no runnable
    // hosted executable); the freestanding compile is asserted separately.
    compile_run_assert("p10", "p10_freestanding_option_numeric.ldx");

    let dir = scratch("p10_fs");
    let out_path = dir.join("p10_fs");
    let out = logicodex()
        .args(["compile", "--target", "freestanding", "--emit-ir"])
        .arg(fixtures_dir().join("p10_freestanding_option_numeric.ldx"))
        .arg("-o")
        .arg(&out_path)
        .output()
        .expect("spawn logicodex compile --target freestanding");
    assert!(
        out.status.success(),
        "p10: --target freestanding --emit-ir must succeed:\n{}",
        render(&out)
    );
    assert!(
        dir.join("p10_fs.ll").exists(),
        "p10: freestanding IR file must be written"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p11_wasm_result_generics() {
    // Native run is the golden-stdout vehicle (wasm has no runnable hosted
    // executable); the wasm compile is asserted separately.
    compile_run_assert("p11", "p11_wasm_result_generics.ldx");

    let dir = scratch("p11_wasm");
    let out_path = dir.join("p11_wasm");
    let out = logicodex()
        .args(["compile", "--target", "wasm", "--emit-ir"])
        .arg(fixtures_dir().join("p11_wasm_result_generics.ldx"))
        .arg("-o")
        .arg(&out_path)
        .output()
        .expect("spawn logicodex compile --target wasm");
    assert!(
        out.status.success(),
        "p11: --target wasm --emit-ir must succeed:\n{}",
        render(&out)
    );
    assert!(
        dir.join("p11_wasm.ll").exists(),
        "p11: wasm IR file must be written"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p12_actor_channel_numeric_ms() {
    let dir = scratch("p12");
    let exe = dir.join("p12");
    compile_native(
        &fixtures_dir().join("p12_actor_channel_numeric_ms.ldx"),
        &exe,
        &["--profile", "actor"],
    );
    let (code, stdout, stderr) = run(&exe, None);
    assert_eq!(code, 0, "p12: exit code\nstderr:\n{stderr}");
    assert_eq!(stdout, golden("p12"), "p12: stdout");
    let _ = fs::remove_dir_all(&dir);
}

/// Sanity: the suite really has at least 12 distinct program fixtures (A28-2
/// §4), each a real `.ldx` file under this directory.
#[test]
fn suite_has_at_least_twelve_programs() {
    let count = fs::read_dir(fixtures_dir())
        .expect("read fixtures dir")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|e| e.to_str()) == Some("ldx"))
        .count();
    assert!(
        count >= 12,
        "expected at least 12 .ldx programs, got {count}"
    );
}
