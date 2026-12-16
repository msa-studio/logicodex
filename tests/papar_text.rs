//! Stage B PR-08 `PAPAR` / `print` text output (OUT-1).
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path. The pin tests at the top describe the
//! behaviour that must not change; they passed on baseline `80c856f`.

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

// PR-08: text output --------------------------------------------------------

fn expect_stdout(name: &str, body: &str, expected: &[u8]) {
    if !linux_x86_64() {
        return;
    }
    let (stdout, code, stderr) = run(name, &main_fn(body));
    assert_eq!(code, 0, "{name}: exit code");
    assert!(stderr.is_empty(), "{name}: stderr");
    assert_eq!(
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(expected),
        "{name}: stdout"
    );
}

#[test]
fn literal_prints_bytes_and_newline() {
    expect_stdout("literal", "    print(\"hello\");", b"hello\n");
}

#[test]
fn owned_text_prints_its_current_length_only() {
    expect_stdout(
        "owned",
        "    let s: STR[16] = \"hello\";\n    print(s);\n    text_append(s, \" world\");\n    print(s);",
        b"hello\nhello world\n",
    );
}

#[test]
fn full_capacity_text_prints_every_byte() {
    expect_stdout(
        "full",
        "    let s: STR[4] = \"abcd\";\n    print(s);",
        b"abcd\n",
    );
}

#[test]
fn empty_text_prints_only_a_newline() {
    expect_stdout(
        "empty",
        "    let s: STR[4] = \"\";\n    print(s);\n    print(\"\");",
        b"\n\n",
    );
}

#[test]
fn multi_byte_text_is_written_as_utf8_bytes() {
    expect_stdout(
        "multibyte",
        "    let s: STR[16] = \"a\u{e9}\u{20ac}\";\n    print(s);\n    print(\"\u{e9}\u{1f600}\");",
        "a\u{e9}\u{20ac}\n\u{e9}\u{1f600}\n".as_bytes(),
    );
}

#[test]
fn text_integer_and_repeats_keep_statement_order() {
    expect_stdout(
        "mixed",
        "    let s: STR[8] = \"x\";\n    print(1);\n    print(s);\n    print(\"y\");\n    print(2);\n    print(s);",
        b"1\nx\ny\n2\nx\n",
    );
}

#[test]
fn text_after_slice_and_integer_append_prints() {
    expect_stdout(
        "ops",
        "    let s: STR[16] = \"abc\";\n    let d: STR[16] = \"\";\n    text_slice(d, s, 1, 3);\n    text_append_i64(d, -5);\n    print(d);",
        b"bc-5\n",
    );
}

#[test]
fn malay_spelling_lowers_to_identical_ir() {
    let ir_of = |name: &str, body: &str| {
        let dir = build(name, &main_fn(body));
        let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
        let _ = fs::remove_dir_all(&dir);
        ir
    };
    let en = ir_of(
        "twin_en",
        "    LET s: STR[8] = \"hai\"; print(s); print(\"dunia\"); print(3);",
    );
    let ms = ir_of(
        "twin_ms",
        "    BINA s: TEKS[8] = \"hai\"; PAPAR(s); PAPAR(\"dunia\"); PAPAR(3);",
    );
    assert_eq!(en, ms, "Malay and English spellings must lower identically");
}

#[test]
fn closed_stdout_is_ignored_like_integer_print() {
    if !linux_x86_64() {
        return;
    }
    let dir = build(
        "closed",
        &main_fn("    print(1);\n    print(\"x\");\n    let s: STR[4] = \"y\";\n    print(s);"),
    );
    let status = Command::new("sh")
        .arg("-c")
        .arg("exec \"$1\" >&-")
        .arg("sh")
        .arg(dir.join("main"))
        .status()
        .expect("run with closed stdout");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn broken_pipe_matches_integer_print() {
    use std::os::unix::process::ExitStatusExt;
    if !linux_x86_64() {
        return;
    }
    let signal_of = |name: &str, line: &str| {
        let body = format!(
            "    let s: STR[4] = \"y\";\n    let i: I64 = 0;\n    while i < 20000 begin\n        {line}\n        i = i + 1;\n    end"
        );
        let dir = build(name, &main_fn(&body));
        let (reader, writer) = std::io::pipe().expect("pipe");
        drop(reader);
        let mut child = Command::new(dir.join("main"))
            .stdout(writer)
            .spawn()
            .expect("spawn");
        let status = child.wait().expect("wait");
        let _ = fs::remove_dir_all(&dir);
        status.signal()
    };
    let integer = signal_of("pipe_int", "print(i);");
    assert_eq!(signal_of("pipe_lit", "print(\"x\");"), integer);
    assert_eq!(signal_of("pipe_str", "print(s);"), integer);
}

#[test]
fn text_print_adds_no_undefined_symbols() {
    if !linux_x86_64() {
        return;
    }
    let undefined = |name: &str, body: &str| {
        let dir = build(name, &main_fn(body));
        let nm = Command::new("nm")
            .arg("-u")
            .arg(dir.join("main"))
            .output()
            .map(|n| String::from_utf8_lossy(&n.stdout).into_owned());
        let _ = fs::remove_dir_all(&dir);
        nm.unwrap_or_default()
    };
    assert_eq!(
        undefined(
            "nm_text",
            "    let s: STR[8] = \"a\";\n    print(s);\n    print(\"b\");"
        ),
        undefined("nm_int", "    print(1);")
    );
}

#[test]
fn text_print_lowers_to_one_write_syscall_per_statement() {
    let dir = build("write_ir", &main_fn("    print(\"hi\");"));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let _ = fs::remove_dir_all(&dir);
    if linux_x86_64() {
        assert_eq!(ir.matches("syscall").count(), 1, "{ir}");
        assert!(ir.contains("hi\\0A"), "{ir}");
    }
}

#[test]
fn semantic_gate_accepts_text_in_print_and_still_rejects_other_misuse() {
    let check = |name: &str, body: &str| {
        let dir = scratch(name);
        let path = dir.join("main.ldx");
        fs::write(&path, main_fn(body)).expect("write source");
        let out = logicodex(&["check"], &path);
        let _ = fs::remove_dir_all(&dir);
        (out.status.success(), render(&out))
    };
    let (ok, out) = check(
        "gate_ok",
        "    let s: STR[4] = \"a\";\n    print(s);\n    print(\"b\");",
    );
    assert!(ok, "{out}");
    let (ok, out) = check("gate_undef", "    print(missing);");
    assert!(!ok, "{out}");
}

#[test]
fn freestanding_owned_text_print_fails_closed() {
    let dir = scratch("fs_owned");
    let path = dir.join("main.ldx");
    fs::write(&path, main_fn("    let s: STR[4] = \"a\";\n    print(s);")).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--target", "freestanding", "-o"])
        .arg(dir.join("main.o"))
        .arg(&path)
        .output()
        .expect("compile freestanding");
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{}", render(&output));
    assert!(
        render(&output).contains("hosted Linux x86_64"),
        "{}",
        render(&output)
    );
}
