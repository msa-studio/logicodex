//! Card O1, hardware variables: each access in the source reaches the device
//! once, in the width of its type, also after `default<O2>`; every other use is
//! rejected.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_hw_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn logicodex(dir: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run compiler");
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into(),
    )
}

/// `body` in a zone, after the declaration of `reg`.
fn zone(ty: &str, address: u32, body: &str) -> String {
    format!("function main() begin\n    HARDWARE reg: {ty} = ADDRESS {address};\n    HW_ZONE begin\n{body}\n    end;\nend\n")
}

/// The accesses to the register in the emitted IR, such as `store i16 align 2`.
/// All of them must be volatile.
fn accesses(name: &str, source: &str) -> Vec<String> {
    let dir = folder(name);
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    let (ok, out) = logicodex(&dir, &["compile", "p.ldx", "-o", "p", "--emit-ir"]);
    assert!(ok, "{name}: {out}\n{source}");
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let _ = std::fs::remove_dir_all(&dir);
    hardware_accesses(name, &ir)
}

fn hardware_accesses(name: &str, ir: &str) -> Vec<String> {
    ir.lines()
        .map(str::trim)
        .filter(|line| line.contains("inttoptr (i64 4") || line.contains("ptr %array_"))
        .filter(|line| line.contains("store ") || line.contains(" load "))
        .map(|line| {
            assert!(line.contains(" volatile "), "{name}: not volatile: {line}");
            let op = if line.starts_with("store") {
                "store"
            } else {
                "load"
            };
            let ty = line.split(" volatile ").nth(1).expect("type");
            let ty = ty.split([' ', ',']).next().expect("type");
            let align = line.rsplit("align ").next().expect("alignment");
            format!("{op} {ty} {align}")
        })
        .collect()
}

fn codes(name: &str, source: &str) -> Vec<String> {
    let dir = folder(name);
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    let (ok, out) = logicodex(&dir, &["check", "p.ldx"]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !ok && !out.contains("Internal compiler error"),
        "{name}: {out}"
    );
    let codes = out.lines().filter_map(|line| line.strip_prefix("code: "));
    codes.map(str::to_string).collect()
}

#[test]
fn an_access_has_the_width_of_its_type() {
    for (ty, llvm, bytes) in [
        ("I8", "i8", 1),
        ("U8", "i8", 1),
        ("I16", "i16", 2),
        ("U16", "i16", 2),
        ("I32", "i32", 4),
        ("U32", "i32", 4),
        ("I64", "i64", 8),
        ("U64", "i64", 8),
    ] {
        let body = "        reg = 1;\n        let a = reg;";
        assert_eq!(
            accesses(&format!("width_{ty}"), &zone(ty, 4096, body)),
            [
                format!("store {llvm} {bytes}"),
                format!("load {llvm} {bytes}")
            ],
        );
    }
    let odd = zone("I32", 4098, "        reg = 1;");
    assert_eq!(accesses("odd", &odd), ["store i32 2"]);
}

#[test]
fn each_access_in_the_source_happens_once() {
    let arm = |v: &str| format!("{v} => begin print(1); end");
    let arms = format!("{}, {}, {}", arm("1"), arm("2"), arm("_"));
    let cases = [
        ("twice", "I64", "reg = 1;\nreg = 1;".to_string(), 2),
        ("add", "I64", "reg = reg + reg;".to_string(), 3),
        ("compound", "I64", "reg += 1;".to_string(), 2),
        ("match", "I64", format!("match reg begin {arms} end"), 1),
        (
            "match_any",
            "I64",
            format!("match reg begin {} end", arm("_")),
            1,
        ),
        (
            "match_item",
            "[U8; 4]",
            format!("match reg[1] begin {arms} end"),
            1,
        ),
        (
            "for",
            "I64",
            "for i in 0..<reg begin\nprint(i);\nend".to_string(),
            1,
        ),
        ("poll", "I64", "while reg == 0 begin\nend".to_string(), 1),
        (
            "item",
            "[U16; 4]",
            "reg[0] = 1;\nreg[0] = 2;\nlet a = reg[3];".to_string(),
            3,
        ),
        ("item_compound", "[U16; 4]", "reg[1] += 1;".to_string(), 2),
        (
            "item_loop",
            "[U8; 4]",
            "for i in 0..<4 begin\nreg[i] = 1;\nend".to_string(),
            1,
        ),
        ("generic", "I64", "let a = Some(reg);".to_string(), 1),
    ];
    for (name, ty, body, count) in cases {
        let found = accesses(name, &zone(ty, 4096, &body));
        assert_eq!(found.len(), count, "{name}: {found:?}");
    }
}

#[test]
fn an_access_outside_a_zone_is_rejected() {
    let main = |body: &str| {
        format!("function main() begin\n    HARDWARE reg: I64 = ADDRESS 4096;\n{body}\nend\n")
    };
    for (name, body) in [
        ("write", "reg = 1;"),
        ("read", "let a = reg;"),
        ("poll", "while reg == 0 begin\nend"),
        ("unsafe", "unsafe begin\nreg = 1;\nend;"),
        ("after", "HW_ZONE begin\nreg = 1;\nend;\nreg = 2;"),
        ("match", "match reg begin _ => begin print(1); end end"),
    ] {
        assert_eq!(codes(name, &main(body)), ["LDX-0244"], "{name}");
    }
    let actor = "actor w() begin\n    HARDWARE reg: I64 = ADDRESS 4096;\n    reg = 1;\nend\nfunction main() begin\n    spawn w();\nend\n";
    assert_eq!(codes("actor", actor), ["LDX-0244"]);
    // A later local of the same name is an ordinary variable.
    let hidden = main("if true begin\nlet reg = 1;\nprint(reg);\nend");
    assert_eq!(accesses("hidden", &hidden).len(), 0);
}

#[test]
fn a_register_is_an_integer_or_an_array_of_integers() {
    for ty in [
        "BOOL",
        "F32",
        "F64",
        "STR[8]",
        "R",
        "Option<I64>",
        "[BOOL; 2]",
        "[[I64; 2]; 2]",
        "FN() -> I64",
    ] {
        let source = format!(
            "struct R begin\n    a: I64;\nend\n{}",
            zone(ty, 4096, "        print(1);")
        );
        assert_eq!(codes("type", &source), ["LDX-0243"], "{ty}");
    }
}

#[test]
fn a_register_is_not_a_place_for_others_to_change() {
    let helpers = "function change(INOUT x: I64) begin\n    x = 1;\nend\nfunction view(x: []I64) begin\nend\nfunction whole(x: [I64; 2]) begin\nend\n";
    for (name, ty, body) in [
        ("inout", "I64", "change(reg);"),
        ("swap", "I64", "let v = 2;\nswap(v, reg);"),
        ("replace", "I64", "let v = replace(reg, 2);"),
        ("view", "[I64; 2]", "view(reg);"),
        ("part", "[I64; 2]", "view(reg[0..<1]);"),
        ("by_value", "[I64; 2]", "whole(reg);"),
        ("copy", "[I64; 2]", "let v = reg;"),
        ("fill", "[I64; 2]", "let v = [1, 2];\nreg = v;"),
        ("item", "[I64; 2]", "let v = 2;\nswap(reg[0], v);"),
    ] {
        let source = format!("{helpers}{}", zone(ty, 4096, body));
        assert_eq!(codes(name, &source), ["LDX-0245"], "{name}");
    }
}

/// The program of the O1 report: no device access may disappear or be merged.
#[test]
fn the_native_object_keeps_every_access() {
    let source = include_str!("support/o1_hardware_access.ldx");
    assert_eq!(
        accesses("report", source),
        [
            "store i64 8",
            "store i64 8",
            "store i64 8",
            "load i64 8",
            "load i64 8"
        ]
    );
    let dir = folder("object");
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    let (ok, out) = logicodex(&dir, &["compile", "p.ldx", "-o", "p"]);
    assert!(ok, "{out}");
    let code = Command::new("objdump")
        .args(["-d", "--disassemble=main", "p"])
        .current_dir(&dir)
        .output()
        .expect("run objdump");
    let text = String::from_utf8_lossy(&code.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    let found = text.lines().filter(|line| line.contains("0x1000")).count();
    assert_eq!(found, 5, "{text}");
}
