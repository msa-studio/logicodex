//! Stage B PR-17 files and I/O (IO-1..IO-7, D15) and amendment A17-1 gate.
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path.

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
        "logicodex_io_{name}_{}_{unique}",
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

const PLAIN: &str = "function main() -> I64 begin\n    return 0;\nend\n";

/// `check` a plain program in a scratch dir, with an optional manifest.
fn check_plain(name: &str, manifest: Option<&str>, args: &[&str]) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, PLAIN).expect("write source");
    if let Some(text) = manifest {
        fs::write(dir.join("logicodex.toml"), text).expect("write manifest");
    }
    let output = logicodex(args, &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

#[test]
fn unknown_grant_is_a_cli_error() {
    let (ok, out) = check_plain("grant_unknown", None, &["check", "--grant", "unknown.cap"]);
    assert!(!ok, "{out}");
    assert!(out.contains("unknown capability `unknown.cap`"), "{out}");
}

#[test]
fn known_grants_are_accepted_by_check_and_compile() {
    let (ok, out) = check_plain(
        "grant_known",
        None,
        &["check", "--grant", "storage.read,storage.write"],
    );
    assert!(ok, "{out}");
    let dir = scratch("grant_compile");
    let path = dir.join("main.ldx");
    fs::write(&path, PLAIN).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(["compile", "--grant", "storage.read", "--object-only", "-o"])
        .arg(dir.join("main.o"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    assert!(output.status.success(), "{}", render(&output));
}

#[test]
fn unknown_manifest_capability_key_is_a_manifest_error() {
    let (ok, out) = check_plain(
        "manifest_unknown",
        Some("[capabilities]\nnetwork = true\n"),
        &["check"],
    );
    assert!(!ok, "{out}");
    assert!(out.contains("network"), "{out}");
}

#[test]
fn manifest_storage_keys_are_accepted() {
    let (ok, out) = check_plain(
        "manifest_known",
        Some("[capabilities]\nstorage_read = true\nstorage_write = true\n"),
        &["check"],
    );
    assert!(ok, "{out}");
}

// ---------------------------------------------------------------------------
// Native behaviour (IO-3..IO-7, D15, AUD-1 edge tests). Every program is built
// by the production CLI and executed; results are observed as exit codes and
// real stdout, stderr and files.
// ---------------------------------------------------------------------------

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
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

/// Compile `source` natively in `dir` and return the executable path.
fn build_in(dir: &Path, source: &str, extra: &[&str]) -> PathBuf {
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("compile")
        .args(extra)
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "compile failed\n{}",
        render(&output)
    );
    dir.join("main")
}

fn run_with_stdin(exe: &Path, stdin: &[u8]) -> Ran {
    use std::io::Write;
    use std::process::Stdio;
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
        stderr: out.stderr,
    }
}

/// Build and run `source` with `--grant storage.read,storage.write`.
fn run_granted(name: &str, source: &str, stdin: &[u8]) -> Ran {
    let dir = scratch(name);
    let exe = build_in(&dir, source, &["--grant", "storage.read,storage.write"]);
    let ran = run_with_stdin(&exe, stdin);
    let _ = fs::remove_dir_all(&dir);
    ran
}

/// Like `run_granted`, with a scratch directory the program may name as `@DIR@`.
fn run_in_dir(
    name: &str,
    template: &str,
    prepare: impl FnOnce(&Path),
    stdin: &[u8],
) -> (Ran, PathBuf) {
    let dir = scratch(name);
    let data = dir.join("data");
    fs::create_dir_all(&data).expect("data dir");
    prepare(&data);
    let source = template.replace("@DIR@", data.to_str().expect("utf-8 path"));
    let exe = build_in(&dir, &source, &["--grant", "storage.read,storage.write"]);
    let ran = run_with_stdin(&exe, stdin);
    (ran, dir)
}

fn finish(dir: PathBuf) {
    let _ = fs::remove_dir_all(dir);
}

// console: stdout_write / stderr_write --------------------------------------

#[test]
fn stdout_and_stderr_write_report_the_byte_count_without_any_grant() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("console");
    let source = program(
        "    let a: I64 = code(stdout_write(\"out\"));\n    let b: I64 = code(stderr_write(\"error\"));\n    return a * 10 + b;",
    );
    let exe = build_in(&dir, &source, &[]);
    let ran = run_with_stdin(&exe, b"");
    finish(dir);
    assert_eq!(ran.code, 35, "3 and 5 bytes");
    assert_eq!(ran.stdout, b"out");
    assert_eq!(ran.stderr, b"error");
}

#[test]
fn malay_aliases_lower_to_the_same_program() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("malay");
    let source = program(
        "    let n: I64 = code(stdout_tulis(\"ya\"));\n    let m: I64 = code(stderr_tulis(\"tidak\"));\n    return n * 10 + m;",
    );
    let exe = build_in(&dir, &source, &[]);
    let ran = run_with_stdin(&exe, b"");
    finish(dir);
    assert_eq!(ran.code, 25);
    assert_eq!(ran.stdout, b"ya");
    assert_eq!(ran.stderr, b"tidak");
}

#[test]
fn unannotated_call_and_match_forms_work() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("unnamed");
    let source = "function main() -> I64 begin
    match stdout_write(\"abc\") begin
        Ok(n) => begin return n; end,
        Err(e) => begin return 99; end
    end
end
";
    let exe = build_in(&dir, source, &[]);
    let ran = run_with_stdin(&exe, b"");
    finish(dir);
    assert_eq!(ran.code, 3);
    assert_eq!(ran.stdout, b"abc");
}

#[test]
fn text_buffers_are_written_and_not_consumed() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("text_arg");
    let source = program(
        "    let t: STR[8] = \"abcd\";\n    let a: I64 = code(stdout_write(t));\n    let b: I64 = code(stdout_write(t));\n    return a + b + text_len(t);",
    );
    let exe = build_in(&dir, &source, &[]);
    let ran = run_with_stdin(&exe, b"");
    finish(dir);
    assert_eq!(ran.code, 12);
    assert_eq!(ran.stdout, b"abcdabcd");
}

#[test]
fn empty_text_writes_zero_bytes() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("empty_write");
    let source = program("    return code(stdout_write(\"\"));");
    let exe = build_in(&dir, &source, &[]);
    let ran = run_with_stdin(&exe, b"");
    finish(dir);
    assert_eq!(ran.code, 0);
    assert!(ran.stdout.is_empty());
}

/// A closed stdout is an `Err(Other)` value (`EBADF`), not a runtime failure.
#[test]
fn write_to_a_closed_descriptor_is_other_not_a_failure() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("closed_stdout");
    let source = program("    return code(stdout_write(\"x\"));");
    let exe = build_in(&dir, &source, &[]);
    let status = Command::new("sh")
        .arg("-c")
        .arg(format!("exec '{}' >&-", exe.display()))
        .status()
        .expect("run with closed stdout");
    finish(dir);
    assert_eq!(status.code(), Some(106));
}

// files: success -------------------------------------------------------------

#[test]
fn file_write_then_read_round_trips() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program(
        "    let w: I64 = code(file_write_text(\"@DIR@/a.txt\", \"hello\"));
    let buf: STR[16] = \"\";
    let r: I64 = code(file_read_text(\"@DIR@/a.txt\", buf));
    if w != 5 begin return 90; end
    if r != 5 begin return 91; end
    if text_len(buf) != 5 begin return 92; end
    let _x: I64 = code(stdout_write(buf));
    return 0;",
    );
    let (ran, dir) = run_in_dir("roundtrip", &template, |_| {}, b"");
    let written = fs::read(dir.join("data/a.txt")).expect("file written");
    finish(dir);
    assert_eq!(ran.code, 0);
    assert_eq!(ran.stdout, b"hello");
    assert_eq!(written, b"hello");
}

#[test]
fn file_write_truncates_and_creates_mode_0644() {
    if !hosted_linux_x86_64() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let template = program("    return code(file_write_text(\"@DIR@/t.txt\", \"ab\"));");
    let (ran, dir) = run_in_dir(
        "truncate",
        &template,
        |data| fs::write(data.join("t.txt"), b"long old content").expect("seed"),
        b"",
    );
    let after = fs::read(dir.join("data/t.txt")).expect("read back");
    let template = program("    return code(file_write_text(\"@DIR@/new.txt\", \"x\"));");
    let (fresh, dir2) = run_in_dir("create", &template, |_| {}, b"");
    let mode = fs::metadata(dir2.join("data/new.txt"))
        .expect("created")
        .permissions()
        .mode()
        & 0o777;
    finish(dir);
    finish(dir2);
    assert_eq!(ran.code, 2);
    assert_eq!(after, b"ab");
    assert_eq!(fresh.code, 1);
    // The process umask can only clear bits; 0644 is the requested ceiling.
    assert_eq!(mode & !0o644, 0, "mode {mode:o}");
}

#[test]
fn file_read_empty_file_is_ok_zero() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program(
        "    let buf: STR[4] = \"zz\";\n    let r: I64 = code(file_read_text(\"@DIR@/e.txt\", buf));\n    if text_len(buf) != 0 begin return 90; end\n    return r;",
    );
    let (ran, dir) = run_in_dir(
        "empty_file",
        &template,
        |data| fs::write(data.join("e.txt"), b"").expect("seed"),
        b"",
    );
    finish(dir);
    assert_eq!(ran.code, 0);
}

#[test]
fn file_exists_reports_presence() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program(
        "    if file_exists(\"@DIR@/here.txt\") begin\n        if file_exists(\"@DIR@/gone.txt\") begin return 2; end\n        return 0;\n    end\n    return 1;",
    );
    let (ran, dir) = run_in_dir(
        "exists",
        &template,
        |data| fs::write(data.join("here.txt"), b"x").expect("seed"),
        b"",
    );
    finish(dir);
    assert_eq!(ran.code, 0);
}

// files: exact N / N + 1, UTF-8, precedence (IO-4, IO-5, D15) ------------------

fn read_case(name: &str, capacity: u32, content: &[u8]) -> (i32, Vec<u8>) {
    let template = program(&format!(
        "    let buf: STR[{capacity}] = \"\";\n    let r: I64 = code(file_read_text(\"@DIR@/f.bin\", buf));\n    let _x: I64 = code(stdout_write(buf));\n    return r;"
    ));
    let content = content.to_vec();
    let (ran, dir) = run_in_dir(
        name,
        &template,
        move |data| {
            fs::write(data.join("f.bin"), &content).expect("seed");
        },
        b"",
    );
    finish(dir);
    (ran.code, ran.stdout)
}

#[test]
fn read_of_exactly_n_bytes_succeeds_and_n_plus_one_is_too_large() {
    if !hosted_linux_x86_64() {
        return;
    }
    assert_eq!(
        read_case("exact_n", 8, b"12345678"),
        (8, b"12345678".to_vec())
    );
    // N + 1: `TooLarge`, and the buffer is left empty (no partial content).
    assert_eq!(read_case("n_plus_1", 8, b"123456789"), (102, Vec::new()));
    // Far larger than N.
    assert_eq!(read_case("huge", 4, &[b'a'; 5000]), (102, Vec::new()));
}

#[test]
fn read_of_zero_capacity_buffer() {
    if !hosted_linux_x86_64() {
        return;
    }
    // STR[0] is not a valid capacity; the smallest buffer is exercised instead.
    assert_eq!(read_case("cap1_ok", 1, b"a"), (1, b"a".to_vec()));
    assert_eq!(read_case("cap1_big", 1, b"ab"), (102, Vec::new()));
}

#[test]
fn read_validates_utf8_and_too_large_takes_precedence() {
    if !hosted_linux_x86_64() {
        return;
    }
    // Valid multi-byte scalars: 2, 3 and 4 byte forms.
    let valid = "a\u{e9}\u{20ac}\u{1f600}".as_bytes();
    assert_eq!(
        read_case("utf8_ok", 16, valid),
        (valid.len() as i32, valid.to_vec())
    );
    let invalid: [&[u8]; 9] = [
        &[0xFF],                   // never valid
        &[0xC0, 0x80],             // overlong NUL
        &[0xC1, 0xBF],             // overlong
        &[0xE0, 0x80, 0x80],       // overlong 3-byte
        &[0xED, 0xA0, 0x80],       // surrogate U+D800
        &[0xF4, 0x90, 0x80, 0x80], // above U+10FFFF
        &[0xF0, 0x80, 0x80, 0x80], // overlong 4-byte
        &[0xE2, 0x82],             // truncated at end of file
        &[0x80],                   // lone continuation
    ];
    for (index, bytes) in invalid.iter().enumerate() {
        assert_eq!(
            read_case(&format!("utf8_bad_{index}"), 16, bytes),
            (103, Vec::new()),
            "{bytes:02x?}"
        );
    }
    // Both apply (invalid bytes and more than N): `TooLarge` wins.
    assert_eq!(
        read_case("precedence", 2, &[0xFF, 0xFF, 0xFF, 0xFF]),
        (102, Vec::new())
    );
    // Exactly N bytes of invalid content: only the UTF-8 check applies.
    assert_eq!(read_case("exact_bad", 2, &[0xFF, 0xFF]), (103, Vec::new()));
}

// files: open failures -------------------------------------------------------

#[test]
fn read_of_a_missing_file_is_not_found_and_buf_is_empty() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program(
        "    let buf: STR[8] = \"seed\";\n    let r: I64 = code(file_read_text(\"@DIR@/absent.txt\", buf));\n    if text_len(buf) != 0 begin return 90; end\n    return r;",
    );
    let (ran, dir) = run_in_dir("missing", &template, |_| {}, b"");
    finish(dir);
    assert_eq!(ran.code, 100);
}

#[test]
fn write_into_a_missing_directory_is_not_found() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program("    return code(file_write_text(\"@DIR@/nodir/x.txt\", \"a\"));");
    let (ran, dir) = run_in_dir("write_missing_dir", &template, |_| {}, b"");
    finish(dir);
    assert_eq!(ran.code, 100);
}

#[test]
fn directory_paths_fail_with_other_and_exist_for_the_probe() {
    if !hosted_linux_x86_64() {
        return;
    }
    // `open(dir, O_RDONLY)` succeeds and `read` fails with EISDIR; `open(dir,
    // O_WRONLY)` fails with EISDIR. Both are `Other`. `file_exists` is "open
    // for read succeeds", so a directory exists.
    let template = program(
        "    let buf: STR[8] = \"\";
    let rdv: I64 = code(file_read_text(\"@DIR@/sub\", buf));
    let wrv: I64 = code(file_write_text(\"@DIR@/sub\", \"x\"));
    if rdv != 106 begin return 90; end
    if wrv != 106 begin return 91; end
    if text_len(buf) != 0 begin return 92; end
    if file_exists(\"@DIR@/sub\") begin return 0; end
    return 93;",
    );
    let (ran, dir) = run_in_dir(
        "directory",
        &template,
        |data| fs::create_dir_all(data.join("sub")).expect("subdir"),
        b"",
    );
    finish(dir);
    assert_eq!(ran.code, 0);
}

#[test]
fn permission_denied_maps_for_read_write_and_probe() {
    if !hosted_linux_x86_64() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let root = Command::new("id").arg("-u").output().expect("id");
    if String::from_utf8_lossy(&root.stdout).trim() == "0" {
        eprintln!("skipped: root bypasses file permission checks");
        return;
    }
    let template = program(
        "    let buf: STR[8] = \"\";
    let rdv: I64 = code(file_read_text(\"@DIR@/locked/secret.txt\", buf));
    let wrv: I64 = code(file_write_text(\"@DIR@/locked/secret.txt\", \"x\"));
    let fresh: I64 = code(file_write_text(\"@DIR@/locked/new.txt\", \"x\"));
    if rdv != 101 begin return 90; end
    if wrv != 101 begin return 91; end
    if fresh != 101 begin return 92; end
    if file_exists(\"@DIR@/locked/secret.txt\") begin return 93; end
    return 0;",
    );
    let (ran, dir) = run_in_dir(
        "permission",
        &template,
        |data| {
            let locked = data.join("locked");
            fs::create_dir_all(&locked).expect("locked dir");
            let secret = locked.join("secret.txt");
            fs::write(&secret, b"x").expect("seed");
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).expect("chmod file");
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).expect("chmod dir");
        },
        b"",
    );
    // Restore so the scratch directory can be removed.
    let locked = dir.join("data/locked");
    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o700));
    let _ = fs::set_permissions(locked.join("secret.txt"), fs::Permissions::from_mode(0o600));
    finish(dir);
    assert_eq!(
        ran.code,
        0,
        "{}",
        ldx::categories(&String::from_utf8_lossy(&ran.stderr))
    );
}

#[test]
fn nul_in_a_path_and_an_over_long_path_are_other_without_a_syscall() {
    if !hosted_linux_x86_64() {
        return;
    }
    // A NUL byte through `text_push_byte(0)`; a path of 4096 bytes (the scratch
    // limit, including its NUL, is 4096) through a loop.
    let template = program(
        "    let nul: STR[256] = \"@DIR@/a\";
    text_push_byte(nul, 0);
    text_push_byte(nul, 98);
    let long: STR[4096] = \"\";
    let i: I64 = 0;
    while i < 4096 begin
        text_push_byte(long, 97);
        i = i + 1;
    end
    let buf: STR[8] = \"\";
    let a: I64 = code(file_read_text(nul, buf));
    let b: I64 = code(file_write_text(nul, \"x\"));
    let rc: I64 = code(file_read_text(long, buf));
    let rd: I64 = code(file_write_text(long, \"x\"));
    if a != 106 begin return 90; end
    if b != 106 begin return 91; end
    if rc != 106 begin return 92; end
    if rd != 106 begin return 93; end
    if file_exists(nul) begin return 94; end
    if file_exists(long) begin return 95; end
    return 0;",
    );
    let (ran, dir) = run_in_dir("bad_paths", &template, |_| {}, b"");
    // No file named `a` was created next to the NUL-truncated prefix.
    let leaked = dir.join("data").join("a").exists();
    finish(dir);
    assert_eq!(ran.code, 0);
    assert!(!leaked, "NUL path must not reach open()");
}

// stdin (IO-4) ----------------------------------------------------------------

fn stdin_log(name: &str, input: &[u8], capacity: u32) -> (i32, String) {
    // Each read appends `code:content|` to a log written to stdout at the end.
    let step = "    let r: I64 = code(stdin_read_line(buf));
    text_append_i64(log, r);
    text_append(log, \":\");
    text_append(log, buf);
    text_append(log, \"|\");
";
    let body = format!(
        "    let buf: STR[{capacity}] = \"\";\n    let log: STR[128] = \"\";\n{step}{step}{step}    let w: I64 = code(stdout_write(log));\n    return w;"
    );
    let dir = scratch(name);
    let exe = build_in(&dir, &program(&body), &[]);
    let ran = run_with_stdin(&exe, input);
    finish(dir);
    (ran.code, String::from_utf8_lossy(&ran.stdout).into_owned())
}

#[test]
fn stdin_reads_lines_without_the_newline() {
    if !hosted_linux_x86_64() {
        return;
    }
    // "ab", "" (a bare newline is an empty line, not EOF), then EOF.
    let (_, out) = stdin_log("lines", b"ab\n\n", 8);
    assert_eq!(out, "2:ab|0:|104:|");
}

#[test]
fn stdin_final_line_without_newline_is_a_line() {
    if !hosted_linux_x86_64() {
        return;
    }
    let (_, out) = stdin_log("no_newline", b"x\nlast", 8);
    assert_eq!(out, "1:x|4:last|104:|");
}

#[test]
fn stdin_empty_input_is_end_of_input() {
    if !hosted_linux_x86_64() {
        return;
    }
    let dir = scratch("stdin_empty");
    let source = program(
        "    let buf: STR[8] = \"seed\";\n    let r: I64 = code(stdin_read_line(buf));\n    if text_len(buf) != 0 begin return 90; end\n    return r;",
    );
    let exe = build_in(&dir, &source, &[]);
    let empty = run_with_stdin(&exe, b"");
    let closed = Command::new("sh")
        .arg("-c")
        .arg(format!("exec '{}' <&-", exe.display()))
        .status()
        .expect("run with closed stdin");
    finish(dir);
    assert_eq!(empty.code, 104, "empty stdin pipe");
    // A closed stdin is `EBADF`: `Other`, never `EndOfInput`.
    assert_eq!(closed.code(), Some(106));
}

#[test]
fn stdin_exact_n_succeeds_and_n_plus_one_is_too_large_discarding_the_rest_of_the_line() {
    if !hosted_linux_x86_64() {
        return;
    }
    // N = 4: "abcd\n" fits exactly.
    let (_, out) = stdin_log("stdin_exact", b"abcd\nz\n", 4);
    assert_eq!(out, "4:abcd|1:z|104:|");
    // "abcdef": `TooLarge` leaves buf empty and, per IO-8 (A28-2), the rest of
    // that line is discarded, so `xy` is the next line.
    let (_, out) = stdin_log("stdin_over", b"abcdef\nxy\n", 4);
    assert_eq!(out, "102:|2:xy|104:|");
}

#[test]
fn stdin_invalid_utf8_is_reported_and_leaves_later_lines() {
    if !hosted_linux_x86_64() {
        return;
    }
    let (_, out) = stdin_log("stdin_utf8", b"\xff\xfe\nok\n", 8);
    assert_eq!(out, "103:|2:ok|104:|");
}

// D15 Affine rules -----------------------------------------------------------

#[test]
fn buffer_is_usable_after_ok_and_err_and_text_is_not_consumed() {
    if !hosted_linux_x86_64() {
        return;
    }
    let template = program(
        "    let buf: STR[8] = \"\";
    let text: STR[8] = \"data\";
    let w: I64 = code(file_write_text(\"@DIR@/d.txt\", text));
    let okv: I64 = code(file_read_text(\"@DIR@/d.txt\", buf));
    let again: I64 = code(file_read_text(\"@DIR@/d.txt\", buf));
    let bad: I64 = code(file_read_text(\"@DIR@/none.txt\", buf));
    let last: I64 = code(file_read_text(\"@DIR@/d.txt\", buf));
    text_append(buf, \"!\");
    if text_len(text) != 4 begin return 90; end
    if w != 4 begin return 91; end
    if okv != 4 begin return 92; end
    if again != 4 begin return 93; end
    if bad != 100 begin return 94; end
    if last != 4 begin return 95; end
    return text_len(buf);",
    );
    let (ran, dir) = run_in_dir("d15_usable", &template, |_| {}, b"");
    finish(dir);
    assert_eq!(ran.code, 5);
}

#[test]
fn read_buffer_must_be_a_mutable_text_place_not_a_literal_or_rvalue() {
    let (ok, out) = check_plain_source(
        "function main() -> I64 begin\n    let r: Result<I64, IoError> = stdin_read_line(\"x\");\n    return 0;\nend\n",
    );
    assert!(!ok, "{out}");
    let (ok, out) = check_plain_source(
        "function main() -> I64 begin\n    let n: I64 = 3;\n    let r: Result<I64, IoError> = stdin_read_line(n);\n    return 0;\nend\n",
    );
    assert!(!ok, "{out}");
}

#[test]
fn same_place_as_buf_and_path_is_rejected() {
    let (ok, out) = check_plain_source(
        "function main() -> I64 begin\n    let buf: STR[8] = \"a\";\n    let r: Result<I64, IoError> = file_read_text(buf, buf);\n    return 0;\nend\n",
    );
    assert!(!ok, "{out}");
}

#[test]
fn wrong_arity_and_wrong_argument_types_are_rejected() {
    for source in [
        "function main() -> I64 begin\n    let r: Result<I64, IoError> = stdout_write();\n    return 0;\nend\n",
        "function main() -> I64 begin\n    let r: Result<I64, IoError> = stdout_write(\"a\", \"b\");\n    return 0;\nend\n",
        "function main() -> I64 begin\n    let r: Result<I64, IoError> = stdout_write(5);\n    return 0;\nend\n",
        "function main() -> I64 begin\n    let b: Bool = file_exists();\n    return 0;\nend\n",
    ] {
        let (ok, out) = check_plain_source(source);
        assert!(!ok, "{source}\n{out}");
    }
}

fn check_plain_source(source: &str) -> (bool, String) {
    let dir = scratch("check_source");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check", "--grant", "storage.read,storage.write"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

// gate through the CLI (A17-1 section 5) ---------------------------------------

const ALL_INTRINSICS: &str = "function main() -> I64 begin
    let buf: STR[8] = \"\";
    let a: Result<I64, IoError> = file_read_text(\"/tmp/x\", buf);
    let b: Result<I64, IoError> = file_write_text(\"/tmp/x\", \"y\");
    let g: Bool = file_exists(\"/tmp/x\");
    let d: Result<I64, IoError> = stdin_read_line(buf);
    let e: Result<I64, IoError> = stdout_write(\"o\");
    let f: Result<I64, IoError> = stderr_write(\"e\");
    return 0;
end
";

fn compile_source(
    name: &str,
    source: &str,
    args: &[&str],
    manifest: Option<&str>,
) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    if let Some(text) = manifest {
        fs::write(dir.join("logicodex.toml"), text).expect("write manifest");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("compile")
        .args(args)
        .arg("--object-only")
        .arg("-o")
        .arg(dir.join("main.o"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

#[test]
fn freestanding_and_wasm_compile_of_every_intrinsic_is_rejected() {
    for name in [
        "file_read_text",
        "file_write_text",
        "file_exists",
        "stdin_read_line",
        "stdout_write",
        "stderr_write",
    ] {
        let source = match name {
            "file_read_text" => "let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = file_read_text(\"p\", buf);".to_string(),
            "file_write_text" => "let r: Result<I64, IoError> = file_write_text(\"p\", \"t\");".to_string(),
            "file_exists" => "let r: Bool = file_exists(\"p\");".to_string(),
            "stdin_read_line" => "let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = stdin_read_line(buf);".to_string(),
            other => format!("let r: Result<I64, IoError> = {other}(\"t\");"),
        };
        let source = format!("function main() -> I64 begin\n    {source}\n    return 0;\nend\n");
        for target in ["freestanding", "wasm"] {
            let (ok, out) = compile_source(
                "target_reject",
                &source,
                &["--target", target, "--grant", "storage.read,storage.write"],
                None,
            );
            assert!(!ok, "{name} on {target} must be rejected\n{out}");
            assert!(
                out.contains("IoUnavailableOnTarget"),
                "{name} on {target}\n{out}"
            );
        }
    }
}

#[test]
fn storage_intrinsics_need_a_grant_from_the_flag_or_the_manifest() {
    let read = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let r: Result<I64, IoError> = file_read_text(\"p\", buf);\n    return 0;\nend\n";
    let write = "function main() -> I64 begin\n    let r: Result<I64, IoError> = file_write_text(\"p\", \"t\");\n    return 0;\nend\n";
    let exists =
        "function main() -> I64 begin\n    let r: Bool = file_exists(\"p\");\n    return 0;\nend\n";
    for (source, grant, key, other_key) in [
        (read, "storage.read", "storage_read", "storage_write"),
        (exists, "storage.read", "storage_read", "storage_write"),
        (write, "storage.write", "storage_write", "storage_read"),
    ] {
        let (ok, out) = compile_source("deny", source, &[], None);
        assert!(!ok, "{out}");
        assert!(
            out.contains("IoCapabilityDenied") && out.contains(grant),
            "{out}"
        );
        let (ok, out) = compile_source("flag", source, &["--grant", grant], None);
        assert!(ok, "{out}");
        let manifest = format!("[capabilities]\n{key} = true\n");
        let (ok, out) = compile_source("manifest", source, &[], Some(&manifest));
        assert!(ok, "{out}");
        // The other storage grant does not cover this intrinsic.
        let (ok, out) = compile_source(
            "other",
            source,
            &["--grant", other_key.replace('_', ".").as_str()],
            None,
        );
        assert!(!ok, "{out}");
    }
}

#[test]
fn console_intrinsics_need_no_grant_on_hosted_linux() {
    if !hosted_linux_x86_64() {
        return;
    }
    let source = "function main() -> I64 begin\n    let buf: STR[8] = \"\";\n    let a: Result<I64, IoError> = stdin_read_line(buf);\n    let b: Result<I64, IoError> = stdout_write(\"o\");\n    let g: Result<I64, IoError> = stderr_write(\"e\");\n    return 0;\nend\n";
    let (ok, out) = compile_source("console_grant", source, &[], None);
    assert!(ok, "{out}");
}

// object evidence (IO-1, IO-6) --------------------------------------------------

fn undefined_symbols(object: &Path) -> Vec<String> {
    let out = Command::new("nm")
        .arg("-u")
        .arg(object)
        .output()
        .expect("run nm");
    assert!(out.status.success(), "nm failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().last().map(str::to_string))
        .collect()
}

fn object_of(name: &str, source: &str, args: &[&str]) -> (Vec<String>, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("compile")
        .args(args)
        .arg("--object-only")
        .arg("--emit-ir")
        .arg("-o")
        .arg(&object)
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(output.status.success(), "{}", render(&output));
    let symbols = undefined_symbols(&object);
    let ir = fs::read_to_string(dir.join("main.ll")).unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    (symbols, ir)
}

#[test]
fn hosted_io_object_gains_no_undefined_symbol_allocator_or_libc_call() {
    if !hosted_linux_x86_64() {
        return;
    }
    let plain = "function main() -> I64 begin\n    return 0;\nend\n";
    let (baseline, _) = object_of("nm_plain", plain, &[]);
    let (with_io, ir) = object_of(
        "nm_io",
        ALL_INTRINSICS,
        &["--grant", "storage.read,storage.write"],
    );
    assert_eq!(with_io, baseline, "I/O adds no undefined symbol");
    for forbidden in [
        "malloc", "free", "memcpy", "memset", "read", "write", "open", "close",
    ] {
        assert!(
            !with_io.iter().any(|symbol| symbol == forbidden),
            "libc `{forbidden}`: {with_io:?}"
        );
        assert!(!ir.contains(&format!("@{forbidden}(")), "{forbidden}");
    }
}

#[test]
fn freestanding_object_without_io_is_unchanged() {
    let plain = "function main() -> I64 begin\n    return 0;\nend\n";
    let (symbols, ir) = object_of("nm_free", plain, &["--target", "freestanding"]);
    assert!(symbols.is_empty(), "{symbols:?}");
    assert!(!ir.contains("__ldx_io"), "{ir}");
}

#[test]
fn only_the_four_syscall_numbers_of_io_6_are_emitted_and_through_one_asm_site() {
    if !hosted_linux_x86_64() {
        return;
    }
    let (_, ir) = object_of(
        "syscall_table",
        ALL_INTRINSICS,
        &["--grant", "storage.read,storage.write"],
    );
    assert_eq!(
        ir.matches("call i64 asm sideeffect \"syscall\"").count(),
        1,
        "{ir}"
    );
    // Every raw syscall goes through `__ldx_io_retry` (read/write/open) or the
    // one `close` call: collect the constant numbers handed to them.
    let mut numbers = std::collections::BTreeSet::new();
    for line in ir.lines() {
        let line = line.trim();
        for callee in ["@__ldx_io_retry(i64 ", "@__ldx_io_syscall(i64 "] {
            if let Some(rest) = line.split(callee).nth(1) {
                let number: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if !number.is_empty() {
                    numbers.insert(number.parse::<u64>().expect("number"));
                }
            }
        }
    }
    assert_eq!(numbers, [0u64, 1, 2, 3].into_iter().collect(), "{ir}");
    // `open` flags and mode of IO-6: O_RDONLY, O_WRONLY|O_CREAT|O_TRUNC, 0644.
    assert!(ir.contains("i64 577, i64 420"), "0x241 and 0o644: {ir}");
}

// partial writes through a pipe (AUD-1 2.5.2) ---------------------------------

/// 100 KiB written to a pipe whose reader drains a few bytes at a time and
/// stalls while the pipe is full: every `stdout_write` must deliver all its
/// bytes. The write loop itself is exercised with scripted short writes by the
/// `write_loop_*` unit tests in `src/codegen.rs`.
#[test]
fn large_writes_to_a_slowly_drained_pipe_arrive_complete() {
    if !hosted_linux_x86_64() {
        return;
    }
    use std::io::Read;
    use std::process::Stdio;
    let dir = scratch("slow_pipe");
    let source = program(
        "    let chunk: STR[4096] = \"\";
    let i: I64 = 0;
    while i < 4096 begin
        text_push_byte(chunk, 120);
        i = i + 1;
    end
    let sent: I64 = 0;
    let round: I64 = 0;
    while round < 25 begin
        sent = sent + code(stdout_write(chunk));
        round = round + 1;
    end
    if sent != 102400 begin return 1; end
    return 0;",
    );
    let exe = build_in(&dir, &source, &[]);
    let mut child = Command::new(&exe)
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut pipe = child.stdout.take().expect("pipe");
    let mut total = 0usize;
    let mut buf = [0u8; 4096];
    let mut small_reads = 0;
    loop {
        // Tiny reads with stalls first, so the writer blocks on a full pipe.
        let want = if small_reads < 40 { 7 } else { buf.len() };
        if small_reads < 40 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            small_reads += 1;
        }
        let n = pipe.read(&mut buf[..want]).expect("read pipe");
        if n == 0 {
            break;
        }
        assert!(buf[..n].iter().all(|b| *b == b'x'));
        total += n;
    }
    let status = child.wait().expect("wait");
    finish(dir);
    assert_eq!(total, 102_400);
    assert_eq!(status.code(), Some(0));
}
