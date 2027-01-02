//! DIAG-1: messages say what is wrong and what to do, in words of the language.
//! Every row goes through the real program; the texts are those of
//! `docs/governance/reviews/diag-1-malay-review.md`.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

fn json(path: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
    serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("parse")
}

fn run(command: &str, source: &str, arguments: &[&str]) -> (bool, String) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_diag1_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(&dir)
        .args([command, "main.ldx"])
        .args(arguments)
        .output()
        .expect("run compiler");
    let text = [output.stdout, output.stderr].concat();
    let _ = std::fs::remove_dir_all(dir);
    (output.status.success(), String::from_utf8(text).unwrap())
}

/// `source` gives exactly the codes, and each text in both languages.
fn says(source: &str, codes: &[&str], english: &str, malay: &str) {
    for (language, expected) in [("en", english), ("ms", malay)] {
        let (accepted, text) = run("check", source, &["--lang", language]);
        assert!(!accepted, "{source}\n{text}");
        let found: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("code: "))
            .collect();
        assert_eq!(found, codes, "{source}\n{text}");
        assert!(text.contains(expected), "{source}\n{text}");
    }
}

const STRUCTS: &str = "struct Inner begin n: I64; end
struct Outer begin inner: Inner; end
let s: Outer = Outer(Inner(1));
";

#[test]
fn a_call_on_a_value_names_the_missing_field() {
    for (call, field, base) in [
        ("s.zz(1)", "zz", "Outer"),
        ("s.zz()", "zz", "Outer"),
        ("s.inner.zz(1)", "zz", "Inner"),
        ("s.qq.zz(1)", "qq", "Outer"),
    ] {
        says(
            &format!("{STRUCTS}print {call};\n"),
            &["LDX-0093"],
            &format!("Struct field `{field}` was not found on {base}"),
            &format!("Medan struct `{field}` tidak ditemui pada {base}"),
        );
    }
    says(
        &format!("{STRUCTS}print s.inner(1);\n"),
        &["LDX-0215"],
        "Field `inner` of type Inner is not a function",
        "bukan fungsi",
    );
    says(
        "let t: STR[8] = \"a\";\nprint t.len();\n",
        &["LDX-0066"],
        "Field access base must be a struct, got STR[8]",
        "STR[8]",
    );
    // No local of that name: it can be a module that is not imported.
    says(
        "print other.zz(1);\n",
        &["LDX-0125"],
        "Function `other.zz` was not found",
        "Fungsi `other.zz` tidak ditemui",
    );
}

#[test]
fn a_statement_keeps_its_name() {
    let (_, text) = run("check", "sleep(\"a\");\n", &["--lang", "en"]);
    assert!(text.contains("Function `sleep` argument 1"), "{text}");
    assert!(!text.contains("logicodex_"), "{text}");
}

#[test]
fn an_actor_program_is_told_about_the_profile() {
    let source = "actor w(n: I64) begin print n; end\nspawn w(5);\njoin w;\n";
    let (accepted, text) = run("compile", source, &["--lang", "both"]);
    assert!(!accepted, "{text}");
    assert!(
        text.contains("tambah `--profile actor` pada arahan compile"),
        "{text}"
    );
    assert!(
        text.contains("this program uses `spawn`; actors and channels need the actor profile: add `--profile actor` to the compile command"),
        "{text}"
    );
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    assert!(run("compile", source, &["--profile", "actor"]).0);
}

/// The advice of each message is true: the second program follows it.
#[test]
fn the_advice_works() {
    let rows = [
        (
            "function f(t: STR[8]) -> I64 begin let b: STR[8] = t; return 1; end\n",
            "LDX-0031",
            "take it with SINK",
            "function f(SINK t: STR[8]) -> I64 begin let b: STR[8] = t; return text_len(b); end\n",
        ),
        (
            "function f(t: STR[8]) -> I64 begin text_push_byte(t, 65); return 1; end\n",
            "LDX-0032",
            "take it with UBAH/INOUT to change it",
            "function f(UBAH t: STR[8]) -> I64 begin text_push_byte(t, 65); return 1; end\n",
        ),
        (
            "function f(t: STR[8]) -> I64 begin t = \"a\"; return 1; end\n",
            "LDX-0033",
            "take it with UBAH/INOUT",
            "function f(UBAH t: STR[8]) -> I64 begin t = \"a\"; return 1; end\n",
        ),
        (
            "function f(t: STR[8]) -> STR[8] begin return t; end\n",
            "LDX-0034",
            "take it with SINK",
            "function f(SINK t: STR[8]) -> STR[8] begin return t; end\n",
        ),
        (
            "struct P begin t: STR[8]; end\nlet a: P = P(\"x\");\nlet b: STR[8] = a.t;\n",
            "LDX-0085",
            "copy the text with `text_copy`",
            "struct P begin t: STR[8]; end\nlet a: P = P(\"x\");\nlet b: STR[8] = \"\";\ntext_copy(b, a.t);\n",
        ),
        (
            "function f(a: [STR[8]; 2]) -> I64 begin return 1; end\n",
            "LDX-0097",
            "put the text in a struct",
            "struct P begin t: STR[8]; end\nlet a: [P; 2] = [P(\"x\"), P(\"y\")];\nprint text_len(a[1].t);\n",
        ),
        (
            "function f(a: [I64; 2]) -> I64 begin return a[0]; end\nprint f([1, 2]);\n",
            "LDX-0026",
            "put it in a `let` first",
            "function f(a: [I64; 2]) -> I64 begin return a[0]; end\nlet x: [I64; 2] = [1, 2];\nprint f(x);\n",
        ),
        (
            "let a: STR[8] = \"x\";\nlet b: STR[8] = a;\nprint text_len(a);\n",
            "LDX-0021",
            "use the variable that holds it now",
            "let a: STR[8] = \"x\";\nlet b: STR[8] = a;\nprint text_len(b);\n",
        ),
        (
            "let c: Channel<Sender, Receiver, I64> = Channel::baru(1);\nactor w() begin c.send(1); end\nspawn w();\n",
            "LDX-0114",
            "pass it to the actor as an argument",
            "let c: Channel<Sender, Receiver, I64> = Channel::baru(1);\nactor w(c: Channel<Sender, Receiver, I64>) begin c.send(1); end\nspawn w(c);\nprint c.recv();\njoin w;\n",
        ),
    ];
    for (wrong, code, advice, right) in rows {
        let (accepted, text) = run("check", wrong, &["--lang", "en"]);
        assert!(!accepted, "{wrong}");
        assert!(text.contains(&format!("code: {code}")), "{wrong}\n{text}");
        assert!(text.contains(advice), "{wrong}\n{text}");
        let (accepted, text) = run("check", right, &["--lang", "en"]);
        assert!(accepted, "{right}\n{text}");
    }
}

/// Words that only people who build the compiler know. The two messages with
/// `HIR` report damaged metadata, which no source program can cause.
#[test]
fn no_message_uses_words_of_the_compiler() {
    let english = json("dict/messages.json");
    let malay = json("dict/lang/ms.json");
    let malay = malay.get("messages").unwrap_or(&malay);
    let mut checked = 0;
    for (key, entry) in english["messages"].as_object().expect("messages") {
        if entry["class"] != "U" || key.starts_with("semantic_gate.callable_") {
            continue;
        }
        checked += 1;
        for text in [&entry["en"], &malay[key]] {
            let text = text.as_str().unwrap_or_default();
            for word in [
                "Stage ",
                "Phase ",
                "B.1b",
                "HIR",
                "ffine",
                "afin ",
                "ggregat",
                "logicodex_",
            ] {
                assert!(!text.contains(word), "{key}: `{word}` in: {text}");
            }
        }
    }
    assert!(checked > 200, "{checked}");
}

#[test]
fn the_texts_are_those_of_the_review() {
    let english = json("dict/messages.json");
    let malay = json("dict/lang/ms.json");
    let malay = malay.get("messages").unwrap_or(&malay);
    let path = "docs/governance/reviews/diag-1-malay-review.md";
    let review = std::fs::read_to_string(path).expect("read review");
    let mut rows = 0;
    for line in review.lines() {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
        let [code, en, ms] = cells[..] else { continue };
        let Some(code) = code.strip_prefix("`LDX-").and_then(|c| c.strip_suffix('`')) else {
            continue;
        };
        let (key, entry) = english["messages"]
            .as_object()
            .expect("messages")
            .iter()
            .find(|(_, entry)| entry["id"] == format!("LDX-{code}"))
            .expect("code in the catalog");
        rows += 1;
        let en = en.replace(" (not produced in the check)", "");
        assert_eq!(entry["en"], en, "{key}");
        if ms != "(no change)" {
            assert_eq!(malay[key], ms, "{key}");
        }
    }
    assert_eq!(rows, 21);
}

/// A finding of LEX-BC that card O1 repaired: names that the C start code uses.
#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn a_function_may_have_a_name_of_the_c_start_code() {
    for name in ["_start", "_init", "__data_start", "_end"] {
        let source = format!("function {name}() -> I64 begin return 7; end\nprint {name}();\n");
        let (built, text) = run("compile", &source, &["--lang", "en"]);
        assert!(built, "{name}\n{text}");
    }
}
