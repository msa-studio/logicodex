//! LEX-HF-6 (`OD-LEX-HF5-STORAGE-01` section 2, DF-13): loops must not grow the stack.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Enough turns that even 8 bytes a turn exceed an 8 MiB stack.
const TURNS: u64 = 3_000_000;

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf6_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn assert_output(name: &str, source: &str, expected: &[u64]) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(["compile", "--profile", "actor", "-o"])
        .arg(dir.join("main"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&run.stdout);
    let got: Vec<&str> = stdout.split_whitespace().collect();
    let expected: Vec<String> = expected.iter().map(u64::to_string).collect();
    assert_eq!(run.status.code(), Some(0), "{name}: {:?}", run.status);
    assert_eq!(got, expected, "{name}");
}

/// `main` running `body` once per turn with `i` from 0, then printing `n`.
fn counted(decls: &str, setup: &str, body: &str) -> String {
    format!(
        "{decls}function main() -> I64 begin\n    let n: I64 = 0;\n    let i: I64 = 0;\n{setup}    while i < {TURNS} begin\n{body}        i = i + 1;\n    end\n    print n;\n    return 0;\nend\n"
    )
}

#[test]
fn let_of_an_integer_in_a_loop() {
    let source = counted("", "", "        let x = 1;\n        n = n + x;\n");
    assert_output("let_i64", &source, &[TURNS]);
}

#[test]
fn typed_let_of_text_in_a_loop() {
    let source = counted(
        "",
        "",
        "        let t: STR[8] = \"a\";\n        n = n + text_len(t);\n",
    );
    assert_output("let_text", &source, &[TURNS]);
}

#[test]
fn typed_let_of_an_array_in_a_loop() {
    let source = counted(
        "",
        "",
        "        let a: [I64; 2] = [1, 0];\n        n = n + a[0];\n",
    );
    assert_output("let_array", &source, &[TURNS]);
}

#[test]
fn typed_let_of_a_struct_in_a_loop() {
    let source = counted(
        "struct P begin\n    x: I64;\nend\n",
        "",
        "        let p: P = P(1);\n        n = n + p.x;\n",
    );
    assert_output("let_struct", &source, &[TURNS]);
}

#[test]
fn option_payload_binding_in_a_loop() {
    let source = counted(
        "",
        "    let o: Option<I64> = Some(1);\n",
        "        match o begin\n            Some(v) => begin n = n + v; end,\n            None => begin n = 0; end\n        end\n",
    );
    assert_output("match_option", &source, &[TURNS]);
}

#[test]
fn generic_enum_payload_binding_in_a_loop() {
    let source = counted(
        "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n",
        "    let m: Maybe<I64> = Maybe::Just(1);\n",
        "        match m begin\n            Maybe::Just(v) => begin n = n + v; end,\n            Maybe::Nothing => begin n = 0; end\n        end\n",
    );
    assert_output("match_generic", &source, &[TURNS]);
}

#[test]
fn stdout_write_result_binding_in_a_loop() {
    let source = counted(
        "",
        "",
        "        match stdout_write(\"\") begin\n            Ok(w) => begin n = n + w + 1; end,\n            Err(e) => begin n = 0; end\n        end\n",
    );
    assert_output("match_result", &source, &[TURNS]);
}

const CHANNEL: &str = "    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n";

#[test]
fn recv_in_a_loop_body() {
    let source = counted(
        "",
        CHANNEL,
        "        ch.send(1);\n        n = n + ch.recv();\n",
    );
    assert_output("recv_body", &source, &[TURNS]);
}

#[test]
fn recv_in_a_while_condition() {
    let source = format!(
        "function main() -> I64 begin\n    let n: I64 = 0;\n{CHANNEL}    ch.send(1);\n    while ch.recv() > 0 begin\n        n = n + 1;\n        if n < {TURNS} begin\n            ch.send(1);\n        end\n        if n == {TURNS} begin\n            ch.send(0);\n        end\n    end\n    print n;\n    return 0;\nend\n"
    );
    assert_output("recv_condition", &source, &[TURNS]);
}

#[test]
fn let_and_recv_in_an_unconditional_loop_with_break_and_continue() {
    let source = format!(
        "function main() -> I64 begin\n    let n: I64 = 0;\n    let i: I64 = 0;\n{CHANNEL}    loop begin\n        let step = 1;\n        i = i + step;\n        ch.send(step);\n        let got: I64 = ch.recv();\n        if i > {TURNS} begin\n            break;\n        end\n        if got == 1 begin\n            n = n + got;\n            continue;\n        end\n        n = 0;\n    end\n    print n;\n    return 0;\nend\n"
    );
    assert_output("loop_break_continue", &source, &[TURNS]);
}

#[test]
fn let_in_nested_loops() {
    let source = counted(
        "",
        "",
        "        let outer = 1;\n        let j: I64 = 0;\n        loop begin\n            if j == 2 begin\n                break;\n            end\n            let inner: STR[8] = \"a\";\n            j = j + text_len(inner);\n        end\n        n = n + outer;\n",
    );
    assert_output("nested", &source, &[TURNS]);
}

#[test]
fn a_shadowed_name_in_an_inner_block_keeps_its_own_value() {
    let source = "function main() -> I64 begin\n    let i: I64 = 0;\n    while i < 2 begin\n        let x = 10;\n        if i < 2 begin\n            let x = 20;\n            print x;\n        end\n        print x;\n        i = i + 1;\n    end\n    return 0;\nend\n";
    assert_output("shadow", source, &[20, 10, 20, 10]);
}

#[test]
fn freestanding_loop_storage_adds_no_undefined_symbol() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    fs::write(
        &path,
        "struct P begin\n    x: I64;\nend\nfunction main() -> I64 begin\n    let i: I64 = 0;\n    while i < 3 begin\n        let p: P = P(1);\n        let t: STR[8] = \"a\";\n        let a: [I64; 2] = [1, 2];\n        i = i + p.x;\n    end\n    return i;\nend\n",
    )
    .expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    let _ = fs::remove_dir_all(&dir);
}
