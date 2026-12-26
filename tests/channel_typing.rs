//! A26b4-1 (F-CHAN-TYPE-001): Stage B channels are `I64`-message only.
//! Declarations with another `Msg` are rejected in HIR, a send must be exactly
//! `I64`, and `try_send` / `try_recv` have no runtime backend (`timeout_recv` keeps its
//! pre-existing HIR rejection, F-CHAN-TIMEOUT-001).

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn run(args: &[&str], source: &str) -> (bool, String) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("ldx_chan_typing_{}_{unique}", std::process::id()));
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env(
            "LOGICODEX_STD",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(&path)
        .output()
        .expect("spawn");
    let _ = fs::remove_dir_all(&dir);
    (
        output.status.success(),
        format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            ldx::categories(&String::from_utf8_lossy(&output.stderr))
        ),
    )
}

fn check(source: &str) -> (bool, String) {
    run(&["check"], source)
}

fn codes(text: &str) -> Vec<&str> {
    text.lines()
        .map(|line| line.strip_prefix("Error: ").unwrap_or(line))
        .filter_map(|line| line.strip_prefix("code: "))
        .collect()
}

fn main_with(body: &str) -> String {
    format!(
        "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n{body}    return 0;\nend\n"
    )
}

#[test]
fn non_i64_message_annotation_is_rejected_on_let() {
    for msg in ["I32", "F64", "Bool"] {
        let source = format!(
            "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, {msg}> = Channel::baru(2);\n    return 0;\nend\n"
        );
        let (ok, text) = check(&source);
        assert!(!ok, "{msg}: accepted\n{text}");
        assert_eq!(codes(&text), vec!["UnsupportedConstruct"], "{msg}\n{text}");
        assert!(
            text.contains(&format!(
                "Error: channel message type {msg} is not supported in Stage B; channels carry I64 messages only"
            )),
            "{msg}\n{text}"
        );
    }
}

#[test]
fn non_i64_message_annotation_is_rejected_on_actor_param() {
    let source = "ACTOR worker(ch: Channel<Sender, Receiver, F64>) MULA\n    PAPAR 1;\nTAMAT\nfunction main() -> I64 begin\n    return 0;\nend\n";
    let (ok, text) = check(source);
    assert!(!ok, "{text}");
    assert_eq!(codes(&text), vec!["UnsupportedConstruct"], "{text}");
    assert!(text.contains("channel message type F64"), "{text}");
}

#[test]
fn text_message_type_does_not_reach_the_gate() {
    // `STR[8]` is not a parseable channel message type; it is rejected by the
    // parser, so it never reaches HIR (parser is outside A26b4-1 scope).
    let source = "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, STR[8]> = Channel::baru(2);\n    return 0;\nend\n";
    let (ok, text) = check(source);
    assert!(!ok, "{text}");
}

#[test]
fn unannotated_and_i64_channels_stay_valid() {
    let (ok, text) = check(
        "function main() -> I64 begin\n    let ch = Channel::baru(2);\n    ch.send(1);\n    let got: I64 = ch.recv();\n    return got;\nend\n",
    );
    assert!(ok, "{text}");
    let (ok, text) = check(&main_with(
        "    ch.send(1);\n    let got: I64 = ch.recv();\n",
    ));
    assert!(ok, "{text}");
}

#[test]
fn send_of_non_i64_values_is_rejected() {
    for (ty, init, key) in [
        (
            "I32",
            "7",
            "Implicit integer conversion is not allowed: expected Primitive(I64)",
        ),
        ("F64", "1.5", "Binding type mismatch: expected"),
        ("Bool", "true", "Binding type mismatch: expected"),
    ] {
        let source = main_with(&format!("    let v: {ty} = {init};\n    ch.send(v);\n"));
        let (ok, text) = check(&source);
        assert!(!ok, "{ty}: accepted\n{text}");
        assert_eq!(codes(&text), vec!["TypeMismatch"], "{ty}\n{text}");
        assert!(text.contains(key), "{ty}\n{text}");
    }
}

#[test]
fn send_of_i64_values_and_literals_is_accepted() {
    let (ok, text) = check(&main_with(
        "    let v: I64 = 0 - 3;\n    ch.send(v);\n    ch.send(-7);\n    ch.send(9223372036854775807);\n",
    ));
    assert!(ok, "{text}");
}

#[test]
fn try_send_and_try_recv_are_rejected() {
    for (op, body) in [
        ("try_send", "    ch.try_send(1);\n"),
        ("try_recv", "    let g = ch.try_recv();\n"),
    ] {
        let (ok, text) = check(&main_with(body));
        assert!(!ok, "{op}: accepted\n{text}");
        assert_eq!(codes(&text), vec!["UnsupportedConstruct"], "{op}\n{text}");
        assert!(
            text.contains(&format!(
                "Error: channel operation `{op}` has no runtime backend in Stage B; use blocking send and receive"
            )),
            "{op}\n{text}"
        );
    }
}

/// A26b4-3: `timeout_recv` keeps its pre-existing HIR rejection
/// (`hir.function_not_found`, F-CHAN-TIMEOUT-001); the gate adds nothing.
#[test]
fn timeout_recv_keeps_pre_existing_rejection() {
    let (ok, text) = check(&main_with("    let g = ch.timeout_recv(10);\n"));
    assert!(!ok, "{text}");
    assert_eq!(codes(&text), vec!["UnknownFunction"], "{text}");
    assert!(
        !text.contains("channel operation"),
        "gate must not reject timeout_recv: {text}"
    );
}

/// A26b4-2 Blocker 5: the send check follows the gate's `Unknown`-skip convention
/// (R-UNK-1), so a send whose value is `Unknown` must be rejected upstream, never
/// accepted. Existing upstream code and key; no channel-specific strict rule.
#[test]
fn send_of_unknown_value_is_rejected_upstream() {
    for (label, body, code, text_part) in [
        (
            "unresolved name",
            "    ch.send(nope);\n",
            "UnknownName",
            "nope",
        ),
        (
            "call with no registered callable",
            "    ch.send(nope(1));\n",
            "UnknownFunction",
            "nope",
        ),
    ] {
        let (ok, text) = check(&main_with(body));
        assert!(!ok, "{label}: ACCEPTED (R-UNK-1 broken)\n{text}");
        assert_eq!(codes(&text), vec![code], "{label}\n{text}");
        assert!(text.contains(text_part), "{label}\n{text}");
    }
}
