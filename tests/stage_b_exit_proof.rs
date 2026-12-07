//! Stage B PR-28 exit proof (EXIT-1).
//!
//! `examples/stage_b_exit_proof.ldx` reads a path from stdin, reads that
//! file, counts lines/words/bytes, builds an uppercase ASCII copy of the
//! first line, and prints a deterministic report. This test builds the
//! program through the production CLI, runs it against fixture files, and
//! compares its exact stdout against golden files for the success case and
//! every error path (missing file, too large, invalid UTF-8). It also
//! proves the English and Malay dictionary spellings of the program lower
//! to identical LLVM IR and produce identical runtime output.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixtures_dir() -> PathBuf {
    repo_root().join("tests/fixtures/stage_b_exit_proof")
}

fn golden(name: &str) -> String {
    fs::read_to_string(fixtures_dir().join(name)).expect("read golden file")
}

fn fixture_path(name: &str) -> PathBuf {
    fixtures_dir().join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_exit_proof_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

/// Compile `program` (a path under `examples/`) natively; return the exe path.
fn build(dir: &Path, program: &str) -> PathBuf {
    let exe = dir.join("exe");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", repo_root().join("lib"))
        .args(["compile", "--grant", "storage.read", "-o"])
        .arg(&exe)
        .arg(repo_root().join(program))
        .output()
        .expect("run logicodex compile");
    assert!(
        output.status.success(),
        "compile failed\n{}",
        render(&output)
    );
    exe
}

/// Emit LLVM IR for `program`; return the IR text.
///
/// The source is copied to `candidate.ldx` in a fresh per-variant directory
/// (compiled with that directory as cwd) so the IR's `ModuleID` and
/// `source_filename` do not depend on the original file name or path.
fn emit_ir(dir: &Path, program: &str) -> String {
    let stem = Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("program file stem");
    let work = dir.join(stem);
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).expect("create variant dir");
    fs::copy(repo_root().join(program), work.join("candidate.ldx")).expect("copy source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(&work)
        .env("LOGICODEX_STD", repo_root().join("lib"))
        .args([
            "compile",
            "--grant",
            "storage.read",
            "--emit-ir",
            "-o",
            "out",
        ])
        .arg("candidate.ldx")
        .output()
        .expect("run logicodex compile --emit-ir");
    assert!(output.status.success(), "{}", render(&output));
    fs::read_to_string(work.join("out.ll")).expect("read emitted IR")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
}

fn run_with_path_on_stdin(exe: &Path, path_line: &str) -> Ran {
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn exit-proof program");
    {
        let mut pipe = child.stdin.take().expect("stdin pipe");
        let _ = writeln!(pipe, "{path_line}");
    }
    let out = child.wait_with_output().expect("wait for program");
    Ran {
        code: out.status.code().expect("exit code"),
        stdout: out.stdout,
    }
}

fn hosted_linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// Run the built exit-proof binary against `fixture_file` and assert its
/// stdout equals `golden_file` and its exit code equals `expected_code`.
fn check_case(exe: &Path, fixture_file: &str, golden_file: &str, expected_code: i32) {
    let ran = run_with_path_on_stdin(exe, &fixture_path(fixture_file).to_string_lossy());
    let stdout = String::from_utf8(ran.stdout).expect("stdout is UTF-8");
    assert_eq!(
        stdout,
        golden(golden_file),
        "stdout mismatch for {fixture_file}"
    );
    assert_eq!(
        ran.code, expected_code,
        "exit code mismatch for {fixture_file}"
    );
}

#[test]
fn success_report_matches_golden() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("success");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_success.txt", "golden_success.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn file_without_trailing_newline_is_counted_correctly() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("no_trailing_newline");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(
        &exe,
        "input_no_trailing_newline.txt",
        "golden_no_trailing_newline.txt",
        0,
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_file_reports_all_zero() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("empty");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_empty.txt", "golden_empty.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_reports_not_found_error() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("missing");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    let absent = fixtures_dir().join("input_does_not_exist.txt");
    assert!(!absent.exists(), "fixture must be absent: {absent:?}");
    let ran = run_with_path_on_stdin(&exe, &absent.to_string_lossy());
    let stdout = String::from_utf8(ran.stdout).expect("stdout is UTF-8");
    assert_eq!(stdout, golden("golden_missing_file.txt"));
    assert_eq!(ran.code, 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn too_large_file_reports_too_large_error() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("too_large");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_too_large.txt", "golden_too_large.txt", 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn invalid_utf8_file_reports_invalid_utf8_error() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("invalid_utf8");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_invalid_utf8.bin", "golden_invalid_utf8.txt", 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn english_and_malay_spellings_lower_to_identical_ir() {
    let dir = scratch("ir_identity");
    let en_ir = emit_ir(&dir, "examples/stage_b_exit_proof.ldx");
    let ms_ir = emit_ir(&dir, "examples/stage_b_exit_proof_ms.ldx");
    assert_eq!(
        en_ir, ms_ir,
        "English and Malay spellings must lower identically"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn english_and_malay_spellings_produce_identical_runtime_output() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("runtime_identity");
    let en_exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    let ms_dir = scratch("runtime_identity_ms");
    let ms_exe = build(&ms_dir, "examples/stage_b_exit_proof_ms.ldx");
    for (fixture, expected_code) in [
        ("input_success.txt", 0),
        ("input_no_trailing_newline.txt", 0),
        ("input_empty.txt", 0),
        ("input_too_large.txt", 1),
        ("input_invalid_utf8.bin", 1),
    ] {
        let en_ran = run_with_path_on_stdin(&en_exe, &fixture_path(fixture).to_string_lossy());
        let ms_ran = run_with_path_on_stdin(&ms_exe, &fixture_path(fixture).to_string_lossy());
        assert_eq!(
            en_ran.stdout, ms_ran.stdout,
            "stdout mismatch for {fixture}"
        );
        assert_eq!(en_ran.code, expected_code, "en exit code for {fixture}");
        assert_eq!(ms_ran.code, expected_code, "ms exit code for {fixture}");
    }
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&ms_dir);
}
