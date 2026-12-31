//! D14 / BND-1 (A26b1-1): only a scalar passed by value may cross a thread
//! boundary. The boundaries are a `ChannelSend` value and a `Spawn` argument
//! (A26b4-1: `try_send` is rejected outright, see `channel_typing.rs`). Affine types report `AffineAcrossActorBoundary`;
//! every other non-scalar reports `TypeMismatch` with the
//! `non_scalar_across_actor_boundary` key.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Boundary {
    Send,
    Spawn,
}

const BOUNDARIES: [Boundary; 2] = [Boundary::Send, Boundary::Spawn];

impl Boundary {
    fn label_en(self) -> &'static str {
        match self {
            Boundary::Send => "channel send",
            Boundary::Spawn => "actor capture",
        }
    }

    fn label_ms(self) -> &'static str {
        match self {
            Boundary::Send => "hantar saluran",
            Boundary::Spawn => "tangkapan aktor",
        }
    }
}

/// One crossing value: the declarations it needs, its type, an initialiser.
struct Value {
    decls: &'static str,
    ty: &'static str,
    init: &'static str,
}

const STR: Value = Value {
    decls: "",
    ty: "STR[4]",
    init: "\"abc\"",
};
const AFFINE_STRUCT: Value = Value {
    decls: "struct Owned begin\n    name: STR[8];\n    age: I64;\nend\n",
    ty: "Owned",
    init: "Owned(\"ab\", 1)",
};
const OPTION_STR: Value = Value {
    decls: "",
    ty: "Option<STR[4]>",
    init: "Some(\"abc\")",
};
const COPY_STRUCT: Value = Value {
    decls: "struct Pair begin\n    x: I64;\n    y: I64;\nend\n",
    ty: "Pair",
    init: "Pair(3, 4)",
};
const ARRAY: Value = Value {
    decls: "",
    ty: "[I64; 3]",
    init: "[1, 2, 3]",
};
const OPTION_F64: Value = Value {
    decls: "",
    ty: "Option<F64>",
    init: "Some(1.5)",
};

const I64: Value = Value {
    decls: "",
    ty: "I64",
    init: "7",
};
const I32: Value = Value {
    decls: "",
    ty: "I32",
    init: "7",
};
const BOOL: Value = Value {
    decls: "",
    ty: "Bool",
    init: "true",
};
const F32: Value = Value {
    decls: "",
    ty: "F32",
    init: "1.5f32",
};
const F64: Value = Value {
    decls: "",
    ty: "F64",
    init: "1.5",
};
const OPTION_I64: Value = Value {
    decls: "",
    ty: "Option<I64>",
    init: "Some(7)",
};
const RESULT_I64: Value = Value {
    decls: "",
    ty: "Result<I64, I64>",
    init: "Ok(7)",
};
const HANDLE: Value = Value {
    decls: "",
    ty: "Channel<Sender, Receiver, I64>",
    init: "Channel::baru(1)",
};

fn program(boundary: Boundary, value: &Value) -> String {
    let crossing = match boundary {
        Boundary::Send => "    ch.send(v);\n",
        Boundary::Spawn => "    SPAWN worker(v);\n",
    };
    let actor = if boundary == Boundary::Spawn {
        format!("ACTOR worker(p: {}) MULA\n    PAPAR 1;\nTAMAT\n", value.ty)
    } else {
        String::new()
    };
    format!(
        "{decls}{actor}function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    let v: {ty} = {init};\n{crossing}    return 0;\nend\n",
        decls = value.decls,
        ty = value.ty,
        init = value.init,
    )
}

/// The same program with Malay keyword spellings.
fn malay(source: &str) -> String {
    source
        .replace("function ", "FUNGSI ")
        .replace(" begin\n", " MULA\n")
        .replace("\nend\n", "\nTAMAT\n")
        .replace("    let ", "    BINA ")
        .replace("    return ", "    PULANG ")
        .replace("struct ", "BENTUK ")
}

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ldx_actor_boundary_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// `check` the source: (accepted, combined stdout+stderr).
fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .env(
            "LOGICODEX_STD",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("check")
        .arg(&path)
        .output()
        .expect("spawn check");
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

fn codes(text: &str) -> Vec<&str> {
    text.lines()
        .map(|line| line.strip_prefix("Error: ").unwrap_or(line))
        .filter_map(|line| line.strip_prefix("code: "))
        .collect()
}

fn assert_rejected(boundary: Boundary, value: &Value, code: &str, key_text_en: &str) {
    let name = format!("{boundary:?}_{}", value.ty.len());
    let source = program(boundary, value);
    let (accepted, text) = check(&name, &source);
    assert!(
        !accepted,
        "{boundary:?} {}: accepted\n{source}\n{text}",
        value.ty
    );
    // Exactly one boundary diagnostic, with the expected code.
    assert_eq!(
        codes(&text),
        vec![code],
        "{boundary:?} {}\n{source}\n{text}",
        value.ty
    );
    assert!(
        text.contains(key_text_en),
        "{boundary:?} {}\n{text}",
        value.ty
    );
    assert!(text.contains(boundary.label_en()), "label en\n{text}");
    assert!(text.contains(boundary.label_ms()), "label ms\n{text}");
    // Malay keyword spelling gives the identical result.
    let (accepted_ms, text_ms) = check(&name, &malay(&source));
    assert!(!accepted_ms, "malay spelling accepted\n{text_ms}");
    assert_eq!(codes(&text_ms), vec![code], "{text_ms}");
}

fn assert_accepted(boundary: Boundary, value: &Value) {
    let name = format!("ok_{boundary:?}_{}", value.ty.len());
    let source = program(boundary, value);
    let (accepted, text) = check(&name, &source);
    assert!(
        accepted,
        "{boundary:?} {}: rejected\n{source}\n{text}",
        value.ty
    );
    let (accepted_ms, text_ms) = check(&name, &malay(&source));
    assert!(accepted_ms, "malay spelling rejected\n{text_ms}");
}

const AFFINE_TEXT: &str = "Owned value of type";
const SCALAR_TEXT: &str = "Value of type";

#[test]
fn affine_values_are_rejected_at_every_boundary() {
    for boundary in BOUNDARIES {
        for value in [&STR, &AFFINE_STRUCT, &OPTION_STR] {
            assert_rejected(boundary, value, "AffineAcrossActorBoundary", AFFINE_TEXT);
        }
    }
}

#[test]
fn non_scalar_copy_values_are_rejected_at_every_boundary() {
    for boundary in BOUNDARIES {
        for value in [&COPY_STRUCT, &ARRAY, &OPTION_F64, &OPTION_I64, &RESULT_I64] {
            assert_rejected(boundary, value, "TypeMismatch", SCALAR_TEXT);
        }
    }
}

const SCALARS: [&Value; 6] = [&I64, &I32, &BOOL, &F32, &F64, &HANDLE];

#[test]
fn scalar_values_are_accepted_at_the_spawn_boundary() {
    for value in SCALARS {
        assert_accepted(Boundary::Spawn, value);
    }
}

/// A26b4-1: a channel send carries `I64` only (the handle is an `I64`).
#[test]
fn only_i64_values_are_accepted_at_the_send_boundary() {
    assert_accepted(Boundary::Send, &I64);
    // A channel is a type of its own: a message is never one.
    for value in [&I32, &BOOL, &F32, &F64, &OPTION_I64, &RESULT_I64, &HANDLE] {
        let source = program(Boundary::Send, value);
        let (accepted, text) = check("send_non_i64", &source);
        assert!(!accepted, "{}: accepted\n{text}", value.ty);
        assert_eq!(codes(&text), vec!["TypeMismatch"], "{}\n{text}", value.ty);
    }
}

#[test]
fn an_affine_value_gets_no_second_type_diagnostic() {
    // Q26B1-3: affine reports only the boundary diagnostic.
    let (_, text) = check("one_diag", &program(Boundary::Send, &STR));
    assert_eq!(codes(&text).len(), 1, "{text}");
}

#[test]
fn one_diagnostic_per_offending_spawn_argument() {
    let source = "ACTOR worker(a: STR[4], b: I64, arr: [I64; 2]) MULA\n    PAPAR 1;\nTAMAT\nfunction main() -> I64 begin\n    let a: STR[4] = \"abc\";\n    let arr: [I64; 2] = [1, 2];\n    SPAWN worker(a, 1, arr);\n    return 0;\nend\n";
    let (accepted, text) = check("per_arg", source);
    assert!(!accepted, "{text}");
    assert_eq!(
        codes(&text),
        vec!["AffineAcrossActorBoundary", "TypeMismatch"],
        "{text}"
    );
}

fn compile_and_run(name: &str, source: &str) -> String {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write");
    let exe = dir.join("prog");
    let built = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .env(
            "LOGICODEX_STD",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(["compile", "--profile", "actor", "-o"])
        .arg(&exe)
        .arg(&path)
        .output()
        .expect("compile");
    assert!(
        built.status.success(),
        "{source}\n{}",
        ldx::categories(&String::from_utf8_lossy(&built.stderr))
    );
    let run = Command::new(&exe).output().expect("run");
    let _ = fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&run.stdout).trim().to_string()
}

/// B-Q1 spot check: accepted programs compile and run across the thread. A
/// spawn argument of a scalar type other than `I64` or a channel handle is
/// accepted by the gate but not yet supported by spawn codegen (recorded as
/// F-SPAWN-ABI-001 in the PR), so the spawn run uses I64 and a handle.
#[test]
fn accepted_scalar_spawn_and_send_compile_and_run() {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    let spawn = "ACTOR worker(ch: Channel<Sender, Receiver, I64>, n: I64) MULA\n    ch.send(n);\nTAMAT\nfunction main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    SPAWN worker(ch, 41);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    JOIN worker;\n    return 0;\nend\n";
    assert_eq!(compile_and_run("run_spawn", spawn), "41");
    // A26b4-1: a channel send carries I64 only (round-trip incl. extremes).
    for (init, expected) in [
        ("0", "0"),
        ("-5", "-5"),
        ("9223372036854775807", "9223372036854775807"),
        ("-9223372036854775807 - 1", "-9223372036854775808"),
    ] {
        let send = format!(
            "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    let v: I64 = {init};\n    ch.send(v);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    return 0;\nend\n"
        );
        assert_eq!(compile_and_run("run_send", &send), expected, "{init}");
    }
}
