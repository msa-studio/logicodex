//! Stage B PR-28b IO-8 (A28-2 section 1): an over-long `stdin_read_line` line
//! is discarded through its newline (or EOF), so the next call starts at the
//! following line.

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
    text.push_str(&String::from_utf8_lossy(&output.stderr));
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
    Ran { stdout: out.stdout }
}

/// Three reads, each appending `code:content|` to a log written to stdout.
fn stdin_log(name: &str, input: &[u8], capacity: u32) -> String {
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
    let _ = fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

#[test]
fn overlong_line_is_discarded_and_the_next_line_is_read_whole() {
    if !hosted_linux_x86_64() {
        return;
    }
    // N = 4: "abcdefghij" is over-long; its rest and newline are dropped.
    assert_eq!(
        stdin_log("overlong_then_line", b"abcdefghij\nok\n", 4),
        "102:|2:ok|104:|"
    );
    // Exactly N + 1 bytes: the newline directly follows the first byte over.
    assert_eq!(
        stdin_log("overlong_n_plus_1", b"abcde\nxy\n", 4),
        "102:|2:xy|104:|"
    );
}

#[test]
fn overlong_last_line_without_newline_is_too_large_then_end_of_input() {
    if !hosted_linux_x86_64() {
        return;
    }
    assert_eq!(
        stdin_log("overlong_eof", b"abcdefghij", 4),
        "102:|104:|104:|"
    );
    assert_eq!(
        stdin_log("overlong_after_line", b"ok\nabcdefghij", 4),
        "2:ok|102:|104:|"
    );
}

#[test]
fn exact_n_line_is_unaffected() {
    if !hosted_linux_x86_64() {
        return;
    }
    assert_eq!(stdin_log("exact_n", b"abcd\nz\n", 4), "4:abcd|1:z|104:|");
}
