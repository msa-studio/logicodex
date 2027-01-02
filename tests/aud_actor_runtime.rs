//! Independent audit of 2026-12-31, findings F-01, F-02, F-04, F-05, F-06 and F-10:
//! a channel is never an integer, an actor owns its arguments, `join` waits for
//! every actor of the name, and a failure of the actor runtime stops the program.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_aud_actor_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn compiler(args: &[&str], source: &str) -> (PathBuf, Output) {
    let dir = folder();
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(&dir)
        .args(args)
        .output()
        .expect("run compiler");
    (dir, output)
}

fn build(source: &str) -> PathBuf {
    let args = ["compile", "main.ldx", "--profile", "actor", "-o", "program"];
    let (dir, output) = compiler(&args, source);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{source}\n{stderr}");
    dir
}

/// Exit code, output lines and error text of one run.
fn run(dir: &PathBuf) -> (Option<i32>, Vec<String>, String) {
    let ran = Command::new(dir.join("program")).output().expect("run");
    let lines = String::from_utf8_lossy(&ran.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    let stderr = String::from_utf8_lossy(&ran.stderr).into_owned();
    (ran.status.code(), lines, stderr)
}

fn prints(source: &str, expected: &[&str]) {
    let dir = build(source);
    let (code, lines, stderr) = run(&dir);
    assert_eq!((code, stderr.as_str()), (Some(0), ""), "{source}");
    assert_eq!(lines, expected, "{source}");
    let _ = std::fs::remove_dir_all(dir);
}

fn stops_with_1008(source: &str) {
    let dir = build(source);
    let (code, _, stderr) = run(&dir);
    assert_eq!(
        (code, stderr.as_str()),
        (Some(70), "logicodex-rt:1008\n"),
        "{source}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// `check` and `compile` both reject, with `text` in the message.
fn rejects(source: &str, text: &str) {
    for args in [
        &["check", "main.ldx"][..],
        &["compile", "main.ldx", "--profile", "actor", "-o", "program"][..],
    ] {
        let (dir, output) = compiler(args, source);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{source}\n{stderr}");
        assert!(stderr.contains(text), "{source}\n{stderr}");
        assert!(!stderr.contains("Internal compiler error"), "{stderr}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

const CHANNEL: &str = "let ch: Channel<Sender, Receiver, I64> = Channel::baru(4);\n";

// ---- F-01: an integer is never a channel, and a channel is never an integer ----

#[test]
fn an_integer_is_not_a_channel() {
    rejects(
        "let n: I64 = 4660;\nn.send(1);\n",
        "expected Channel, got I64",
    );
    rejects(
        "let n: I64 = 4660;\nprint n.recv();\n",
        "expected Channel, got I64",
    );
    rejects(
        "let ch: Channel<Sender, Receiver, I64> = 4660;\nch.send(1);\n",
        "Channel",
    );
    rejects(
        "actor w(ch: Channel<Sender, Receiver, I64>) begin ch.send(1); end\nspawn w(4660);\njoin w;\n",
        "Channel",
    );
    rejects(
        "function f(ch: Channel<Sender, Receiver, I64>) begin ch.send(1); end\nf(4660);\n",
        "Channel",
    );
    rejects(
        "function f() -> Channel<Sender, Receiver, I64> begin return 4660; end\nlet ch = f();\nch.send(1);\n",
        "Channel",
    );
    rejects(
        &format!("{CHANNEL}let n: I64 = 4660;\nch = n;\nch.send(1);\n"),
        "Channel",
    );
}

#[test]
fn a_channel_takes_no_arithmetic_and_becomes_no_integer() {
    for line in [
        "ch += 8;",
        "ch = ch + 8;",
        "let n: I64 = ch;",
        "let n: I64 = ch as I64;",
        "print ch;",
        "if ch == ch begin print 1; end",
        "if ch begin print 1; end",
        "ch.send(ch);",
        "let a: [I64; 2] = [1, ch];",
        "let a: [I64; 2] = [1, 2];\nprint a[ch];",
        "print 0 - ch;",
        "for i in 0..<ch begin print i; end",
    ] {
        rejects(&format!("{CHANNEL}{line}\n"), "Error");
    }
    rejects(
        "let n: I64 = 8;\nlet ch = n as Channel<Sender, Receiver, I64>;\n",
        "Error",
    );
}

#[test]
fn a_channel_passes_through_functions_and_actors() {
    prints(
        "function make(size: I64) -> Channel<Sender, Receiver, I64> begin return Channel::baru(size); end\n\
function put(ch: Channel<Sender, Receiver, I64>, n: I64) begin ch.send(n); end\n\
actor w(ch: Channel<Sender, Receiver, I64>, n: I64) begin put(ch, n); ch.send(n + 1); end\n\
let ch = make(1);\nlet other = ch;\nspawn w(other, 41);\n\
print ch.recv();\nprint other.recv();\njoin w;\n",
        &["41", "42"],
    );
}

// ---- F-02: the arguments live as long as the actor ----

#[test]
fn an_actor_keeps_its_arguments_after_the_function_returns() {
    let source = "actor w(n: I64, m: I64) begin sleep(1); print n * 1000 + m; end\n\
function go(n: I64) begin spawn w(n, n + 500); end\n\
function burn(n: I64) -> I64 begin\n    let xs: [I64; 64] = [999; 64];\n    let s: I64 = 0;\n\
    for i in 0..<64 begin s += xs[i]; end\n    return s + n;\nend\n\
let t: I64 = 0;\nfor i in 1..<40 begin go(i); t += burn(i); end\njoin w;\nprint t;\n";
    let dir = build(source);
    let total: i64 = (1..40).map(|i| 999 * 64 + i).sum();
    for _ in 0..10 {
        let (code, mut lines, stderr) = run(&dir);
        assert_eq!((code, stderr.as_str()), (Some(0), ""));
        assert_eq!(lines.pop(), Some(total.to_string()), "`join` waits for all");
        lines.sort();
        let mut expected: Vec<String> = (1..40)
            .map(|i: i64| (i * 1000 + i + 500).to_string())
            .collect();
        expected.sort();
        assert_eq!(lines, expected);
    }
    let _ = std::fs::remove_dir_all(dir);
}

// ---- F-04: `join` waits for every actor of the name ----

#[test]
fn join_waits_for_every_actor_of_the_name() {
    prints(
        "actor w(n: I64) begin sleep(n); print n; end\nactor v begin print 7; end\n\
spawn w(60);\nspawn w(5);\njoin w;\nprint 0;\nspawn v();\njoin v;\n",
        &["5", "60", "0", "7"],
    );
}

#[test]
fn join_again_or_without_an_actor_is_done_at_once() {
    prints(
        "actor w(n: I64) begin print n; end\njoin w;\nspawn w(5);\njoin w;\njoin w;\nspawn w(6);\njoin w;\n",
        &["5", "6"],
    );
}

#[test]
fn many_actors_leave_nothing_behind() {
    // More threads than a process may keep when none of them is released.
    prints(
        "actor w(ch: Channel<Sender, Receiver, I64>, n: I64) begin ch.send(n); end\n\
let ch = Channel::baru(1);\nlet sum: I64 = 0;\nlet i: I64 = 0;\n\
while i < 40000 begin spawn w(ch, i); sum += ch.recv(); i += 1; end\njoin w;\nprint sum;\n",
        &["799980000"],
    );
}

#[test]
fn an_unknown_actor_cannot_be_joined() {
    rejects("join nosuch;\nprint 1;\n", "nosuch");
}

// ---- F-05: a runtime failure is never ignored ----

#[test]
fn a_runtime_failure_stops_the_program() {
    for capacity in ["-1", "0", "9223372036854775807"] {
        stops_with_1008(&format!(
            "let ch: Channel<Sender, Receiver, I64> = Channel::baru({capacity});\nch.send(1);\nprint ch.recv();\n"
        ));
    }
    // An actor that waits for itself would never end.
    stops_with_1008("actor w begin join w; end\nspawn w();\njoin w;\nprint 1;\n");
}

// ---- F-06: what `check` accepts, `compile` builds ----

#[test]
fn spawn_and_join_meet_in_any_block_or_function() {
    prints(
        "actor w(n: I64) begin print n; end\nfunction no() -> Bool begin return false; end\n\
if no() begin spawn w(5); end\njoin w;\nprint 9;\n",
        &["9"],
    );
    prints(
        "actor w(n: I64) begin print n; end\nfunction go() -> I64 begin spawn w(5); return 0; end\n\
function wait() begin join w; end\nlet r: I64 = go();\nwait();\nprint r;\n",
        &["5", "0"],
    );
}

#[test]
fn every_scalar_type_reaches_the_actor() {
    prints(
        "enum Color begin Red; Green; end\n\
actor w(a: I8, b: U8, c: I16, d: U16, e: I32, f: U32) begin\n    print a; print b; print c; print d; print e; print f;\nend\n\
actor v(a: U64, b: Bool, c: F32, d: F64, e: Color) begin\n    print a; print b; print (c * 2.0f32) as I64; print (d * 2.0) as I64;\n\
    match e begin Color::Red => begin print 0; end, Color::Green => begin print 1; end end\nend\n\
let a: I8 = -128;\nlet b: U8 = 255;\nlet c: I16 = -32768;\nlet d: U16 = 65535;\nlet e: I32 = -7;\nlet f: U32 = 4294967295;\n\
spawn w(a, b, c, d, e, f);\njoin w;\n\
let g: U64 = 18446744073709551615u64;\nlet h: F32 = 1.5f32;\nlet i: F64 = -21.0;\nlet j: Color = Color::Green;\n\
spawn v(g, true, h, i, j);\njoin v;\n",
        &[
            "-128", "255", "-32768", "65535", "-7", "4294967295", "18446744073709551615", "1",
            "3", "-42", "1",
        ],
    );
}

// ---- F-10: the runtime functions are not open to `extern "C"` ----

#[test]
fn a_runtime_symbol_needs_permission_like_any_other() {
    for symbol in [
        "logicodex_spawn",
        "logicodex_channel_send",
        "logicodex_join",
    ] {
        rejects(
            &format!(
                "extern \"C\" fn {symbol}(a: I64) -> I64;\nunsafe begin print {symbol}(4660); end\n"
            ),
            symbol,
        );
    }
}
