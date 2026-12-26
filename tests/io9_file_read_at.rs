//! Stage B PR-28b IO-9 `file_read_at` (A28-2 section 2), through the
//! production CLI on the canonical source -> HIR -> `semantic_gate` -> LLVM
//! path.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("logicodex_{name}_{}_{unique}", std::process::id()));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

fn hosted_linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// Exit-code mapping used by the test programs: `Ok(n)` is `n`, `Err(tag)` is
/// `100 + tag` in IO-2 order.
const CODE_FN: &str = "function code(r: Result<I64, IoError>) -> I64 begin
    match r begin
        Ok(n) => begin return n; end,
        Err(e) => begin
            match e begin
                IoError::NotFound => begin return 100; end,
                IoError::PermissionDenied => begin return 101; end,
                IoError::TooLarge => begin return 102; end,
                IoError::InvalidUtf8 => begin return 103; end,
                IoError::EndOfInput => begin return 104; end,
                IoError::Interrupted => begin return 105; end,
                IoError::Other => begin return 106; end
            end
        end
    end
    return 0;
end
";

fn program(body: &str) -> String {
    format!("{CODE_FN}function main() -> I64 begin\n{body}\nend\n")
}

fn compile(dir: &Path, source: &str, extra: &[&str], object_only: bool) -> Output {
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("compile")
        .args(extra);
    if object_only {
        command
            .arg("--object-only")
            .arg("-o")
            .arg(dir.join("main.o"));
    }
    command.arg(&path).output().expect("run logicodex")
}

/// Compile natively in `dir` and return the executable path.
fn build_in(dir: &Path, source: &str, extra: &[&str]) -> PathBuf {
    let output = compile(dir, source, extra, false);
    assert!(
        output.status.success(),
        "compile failed\n{}",
        render(&output)
    );
    dir.join("main")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
}

fn run_with_stdin(exe: &Path, stdin: &[u8]) -> Ran {
    use std::io::Write;
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn program");
    {
        let mut pipe = child.stdin.take().expect("stdin pipe");
        let _ = pipe.write_all(stdin);
    }
    let out = child.wait_with_output().expect("wait for program");
    Ran {
        code: out.status.code().expect("exit code"),
        stdout: out.stdout,
    }
}

/// One `file_read_at` per offset, each appending `code:content|` to a log that
/// is written to stdout. Returns the log.
fn read_at_log(name: &str, content: &[u8], capacity: u32, offsets: &[&str]) -> String {
    let mut body = format!(
        "    let buf: STR[{capacity}] = \"\";\n    let log: STR[512] = \"\";\n    let off: I64 = 0;\n"
    );
    for offset in offsets {
        body.push_str(&format!(
            "    if true begin\n        off = {offset};\n        let r: I64 = code(file_read_at(\"@DIR@/f.bin\", off, buf));\n        text_append_i64(log, r);\n        text_append(log, \":\");\n        text_append(log, buf);\n        text_append(log, \"|\");\n    end\n"
        ));
    }
    body.push_str("    let w: I64 = code(stdout_write(log));\n    return w;");
    let dir = scratch(name);
    let data = dir.join("data");
    fs::create_dir_all(&data).expect("data dir");
    fs::write(data.join("f.bin"), content).expect("seed");
    let source = program(&body).replace("@DIR@", data.to_str().expect("utf-8 path"));
    let exe = build_in(&dir, &source, &["--grant", "storage.read"]);
    let ran = run_with_stdin(&exe, b"");
    let _ = fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

#[test]
fn three_byte_scalar_across_the_buffer_end_is_excluded_not_an_error() {
    if !hosted_linux_x86_64() {
        return;
    }
    // "ab" + U+20AC (E2 82 AC) + "cd": the scalar occupies bytes 2..5.
    let content = "ab\u{20AC}cd".as_bytes();
    // N = 4: the window `ab E2 82` ends inside the scalar, file has more data.
    assert_eq!(read_at_log("cut4", content, 4, &["0"]), "2:ab|");
    // N = 5: the scalar fits whole.
    assert_eq!(read_at_log("fit5", content, 5, &["0"]), "5:ab\u{20AC}|");
    // N = 3: only `ab E2` fits; still not an error.
    assert_eq!(read_at_log("cut3", content, 3, &["0"]), "2:ab|");
}

#[test]
fn offsets_start_middle_eof_and_beyond() {
    if !hosted_linux_x86_64() {
        return;
    }
    let out = read_at_log("offsets", b"0123456789", 4, &["0", "3", "10", "11", "500"]);
    assert_eq!(out, "4:0123|4:3456|0:|0:|0:|");
    // A short tail: fewer than N bytes remain.
    let out = read_at_log("tail", b"0123456789", 4, &["8"]);
    assert_eq!(out, "2:89|");
}

#[test]
fn negative_offset_is_other_before_any_syscall() {
    if !hosted_linux_x86_64() {
        return;
    }
    let out = read_at_log("negative", b"abc", 4, &["0 - 1", "0 - 9999"]);
    assert_eq!(out, "106:|106:|");
    // The path is never opened: a missing file still reports `Other`, not
    // `NotFound`, for a negative offset.
    let source = program(
        "    let buf: STR[4] = \"\";\n    let r: I64 = code(file_read_at(\"/nonexistent/ldx/none\", 0 - 1, buf));\n    return r;",
    );
    let dir = scratch("negative_missing");
    let exe = build_in(&dir, &source, &["--grant", "storage.read"]);
    let ran = run_with_stdin(&exe, b"");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(ran.code, 106);
}

#[test]
fn invalid_utf8_inside_the_window_is_invalid_utf8() {
    if !hosted_linux_x86_64() {
        return;
    }
    let out = read_at_log("invalid_mid", b"ab\xFFcd", 8, &["0"]);
    assert_eq!(out, "103:|");
    // A lead byte followed by a non-continuation byte inside the window.
    let out = read_at_log("invalid_lead", b"a\xE2Abcd", 8, &["0"]);
    assert_eq!(out, "103:|");
    // The offset can start the window after the bad byte.
    let out = read_at_log("invalid_skip", b"ab\xFFcd", 8, &["3"]);
    assert_eq!(out, "2:cd|");
}

#[test]
fn scalar_truncated_at_eof_is_invalid_utf8() {
    if !hosted_linux_x86_64() {
        return;
    }
    // The file ends after two of the three bytes of U+20AC.
    let out = read_at_log("eof_cut", b"ab\xE2\x82", 8, &["0"]);
    assert_eq!(out, "103:|");
    // EOF exactly at the buffer end is EOF, not buffer-end: still invalid.
    let out = read_at_log("eof_at_n", b"ab\xE2\x82", 4, &["0"]);
    assert_eq!(out, "103:|");
}

#[test]
fn no_complete_scalar_fits_is_too_large() {
    if !hosted_linux_x86_64() {
        return;
    }
    // U+1F600 is 4 bytes; N = 3 cannot hold it and more data follows.
    let content = "\u{1F600}x".as_bytes();
    assert_eq!(read_at_log("too_large3", content, 3, &["0"]), "102:|");
    assert_eq!(read_at_log("too_large1", content, 1, &["0"]), "102:|");
    // N = 4 holds it.
    assert_eq!(read_at_log("fits4", content, 4, &["0"]), "4:\u{1F600}|");
}

#[test]
fn missing_file_is_not_found_and_buf_is_empty() {
    if !hosted_linux_x86_64() {
        return;
    }
    let source = program(
        "    let buf: STR[4] = \"seed\";\n    let r: I64 = code(file_read_at(\"/nonexistent/ldx/none\", 0, buf));\n    if text_len(buf) != 0 begin return 90; end\n    return r;",
    );
    let dir = scratch("missing");
    let exe = build_in(&dir, &source, &["--grant", "storage.read"]);
    let ran = run_with_stdin(&exe, b"");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(ran.code, 100);
}

#[test]
fn malay_name_lowers_to_the_same_program() {
    let english = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = file_read_at(\"p\", 0, buf);\n    return 0;\nend\n";
    let malay = english.replace("file_read_at", "fail_baca_pada");
    let dir = scratch("malay");
    let a = compile(&dir, english, &["--grant", "storage.read"], true);
    assert!(a.status.success(), "{}", render(&a));
    let b = compile(&dir, &malay, &["--grant", "storage.read"], true);
    let _ = fs::remove_dir_all(&dir);
    assert!(b.status.success(), "{}", render(&b));
}

#[test]
fn offset_must_be_i64() {
    let source = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let o: I32 = 0;\n    let r: Result<I64, IoError> = file_read_at(\"p\", o, buf);\n    return 0;\nend\n";
    let dir = scratch("offset_type");
    let out = compile(&dir, source, &["--grant", "storage.read"], true);
    let _ = fs::remove_dir_all(&dir);
    assert!(!out.status.success(), "{}", render(&out));
    assert!(render(&out).contains("TypeMismatch"), "{}", render(&out));
}

#[test]
fn no_grant_is_denied_at_compile_time() {
    let source = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = file_read_at(\"p\", 0, buf);\n    return 0;\nend\n";
    let dir = scratch("deny");
    let denied = compile(&dir, source, &[], true);
    let granted = compile(&dir, source, &["--grant", "storage.read"], true);
    let write_only = compile(&dir, source, &["--grant", "storage.write"], true);
    let _ = fs::remove_dir_all(&dir);
    let text = render(&denied);
    assert!(!denied.status.success(), "{text}");
    assert!(
        text.contains("IoCapabilityDenied") && text.contains("storage.read"),
        "{text}"
    );
    assert!(granted.status.success(), "{}", render(&granted));
    assert!(!write_only.status.success(), "{}", render(&write_only));
}

#[test]
fn freestanding_and_wasm_are_rejected_as_class_u() {
    let source = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = file_read_at(\"p\", 0, buf);\n    return 0;\nend\n";
    for target in ["freestanding", "wasm"] {
        let dir = scratch("target_reject");
        let out = compile(
            &dir,
            source,
            &["--target", target, "--grant", "storage.read,storage.write"],
            true,
        );
        let _ = fs::remove_dir_all(&dir);
        let text = render(&out);
        assert!(!out.status.success(), "{target}\n{text}");
        assert!(text.contains("IoUnavailableOnTarget"), "{target}\n{text}");
    }
}

#[test]
fn streaming_reassembles_the_file_byte_for_byte() {
    if !hosted_linux_x86_64() {
        return;
    }
    // More than 3 x N bytes with 2-, 3- and 4-byte scalars that straddle
    // chunk boundaries, so chunks come back shorter than N.
    let unit = "ab\u{00E9}\u{20AC}\u{1F600}z\n";
    let content = unit.repeat(12);
    let capacity = 16u32;
    assert!(content.len() > 3 * capacity as usize);
    let source = program(&format!(
        "    let buf: STR[{capacity}] = \"\";
    let off: I64 = 0;
    let rounds: I64 = 0;
    while rounds < 1000 begin
        let n: I64 = code(file_read_at(\"@DIR@/f.bin\", off, buf));
        if n < 0 begin return 1; end
        if n == 0 begin return 0; end
        let w: I64 = code(stdout_write(buf));
        off = off + n;
        rounds = rounds + 1;
    end
    return 2;"
    ));
    let dir = scratch("stream");
    let data = dir.join("data");
    fs::create_dir_all(&data).expect("data dir");
    fs::write(data.join("f.bin"), content.as_bytes()).expect("seed");
    let source = source.replace("@DIR@", data.to_str().expect("utf-8 path"));
    let exe = build_in(&dir, &source, &["--grant", "storage.read"]);
    let ran = run_with_stdin(&exe, b"");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(ran.code, 0);
    assert_eq!(ran.stdout, content.as_bytes());
}
