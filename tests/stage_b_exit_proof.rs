//! Stage B PR-28b exit proof (EXIT-1 completion, A28-2 section 3).
//!
//! `examples/stage_b_exit_proof.ldx` reads a path from stdin, streams that
//! file through `file_read_at` in fixed-size chunks, counts lines/words/
//! bytes, builds an uppercase ASCII copy of the first line, and prints a
//! deterministic report. A file larger than one chunk succeeds. This test
//! builds the program through the production CLI, runs it against fixture
//! files, and compares its exact stdout against golden files for the
//! success case, the chunk-boundary case, and every error path (missing
//! file, invalid UTF-8, an over-long path on stdin). It also proves the
//! English and Malay dictionary spellings of the program lower to
//! identical LLVM IR and produce identical runtime output.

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
fn file_over_4096_bytes_now_streams_and_succeeds() {
    // EXIT-1 completion (A28-2 section 3): the PR-28a single-buffer
    // baseline returned ERROR:FILE:-3 (TooLarge) for this 5000-byte file.
    // Streaming through file_read_at must now succeed.
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("too_large");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_too_large.txt", "golden_too_large.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn chunk_boundary_word_and_scalar_are_counted_correctly() {
    // A fixture with a long word straddling the 64-byte chunk boundary and
    // a 3-byte UTF-8 scalar straddling a later chunk boundary.
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("boundary");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_boundary.txt", "golden_boundary.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn first_line_cap_backs_off_a_scalar_it_would_otherwise_split() {
    // The 255-byte FIRST_UPPER cap is not a scalar boundary by itself (it
    // is an arbitrary byte count), unlike the newline and full-chunk-length
    // cuts used elsewhere. A 3-byte UTF-8 scalar (the Euro sign) starts at
    // byte 254 of the first line, so bytes 254/255/256 are its 3 bytes and
    // the naive 255-byte cap would land on byte 255 — the scalar's middle
    // byte. Without the boundary back-off this traps on
    // `text.slice.not_on_boundary` (runtime error 1004) instead of
    // printing a cleanly capped line; with it, the cap backs off to byte
    // 254 and excludes the whole scalar.
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("cap_boundary");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_cap_boundary.txt", "golden_cap_boundary.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn first_line_cap_does_not_resume_after_a_mid_chunk_scalar_drop() {
    // The scalar back-off above drops a 4-byte emoji inside one chunk,
    // leaving `room` > 0 even though the real first line is not finished.
    // A later chunk starting with plain ASCII bytes must NOT be appended
    // after the gap the cap created — that would make FIRST_UPPER a
    // non-prefix of the real first line (e.g. 252 'A' followed by stray
    // 'B's with the dropped emoji silently skipped over). `first_capped`
    // must latch once the cap triggers and stay latched for every later
    // chunk, even across a 64-byte chunk-read boundary.
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("cap_gap");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    check_case(&exe, "input_cap_gap.txt", "golden_cap_gap.txt", 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn path_too_long_on_stdin_is_io8_too_large() {
    // IO-8: a path too long for the stdin buffer replaces the old
    // whole-file TooLarge case as the TooLarge-producing error path.
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("path_too_long");
    let exe = build(&dir, "examples/stage_b_exit_proof.ldx");
    let long_path = format!("/tmp/{}", "x".repeat(1100));
    let ran = run_with_path_on_stdin(&exe, &long_path);
    let stdout = String::from_utf8(ran.stdout).expect("stdout is UTF-8");
    assert_eq!(stdout, golden("golden_path_too_long.txt"));
    assert_eq!(ran.code, 1);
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
        ("input_too_large.txt", 0),
        ("input_invalid_utf8.bin", 1),
        ("input_boundary.txt", 0),
        ("input_cap_boundary.txt", 0),
        ("input_cap_gap.txt", 0),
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
