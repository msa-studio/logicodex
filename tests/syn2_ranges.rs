//! SYN-2 (`OD-SYNTAX-01`, section 4): `a..<b` stops before `b`, `a..=b` includes
//! it, and `a..b` is an error that names both. Every program runs as built and
//! with `--no-optimize`, and is compared with a model in this file.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_syn2_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn compiler(source: &str, arguments: &[&str]) -> (PathBuf, Output) {
    let dir = folder();
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(&dir)
        .args(arguments)
        .output()
        .expect("run compiler");
    (dir, output)
}

/// Output lines, exit code and error text, the same with and without the passes.
fn run(source: &str) -> (Vec<String>, Option<i32>, String) {
    let mut first = None;
    for extra in [&[][..], &["--no-optimize"]] {
        let arguments = [&["compile", "main.ldx", "-o", "program"], extra].concat();
        let (dir, built) = compiler(source, &arguments);
        let text = String::from_utf8_lossy(&built.stderr).into_owned();
        assert!(built.status.success(), "{source}\n{text}");
        let ran = Command::new("timeout")
            .arg("20")
            .arg(dir.join("program"))
            .output()
            .expect("run program");
        let lines = String::from_utf8_lossy(&ran.stdout);
        let found = (
            lines.lines().map(str::to_string).collect(),
            ran.status.code(),
            String::from_utf8_lossy(&ran.stderr).into_owned(),
        );
        let _ = std::fs::remove_dir_all(dir);
        if let Some(first) = &first {
            assert_eq!(first, &found, "{source}");
        }
        first = Some(found);
    }
    first.expect("two runs")
}

fn refused(source: &str) -> String {
    let (dir, output) = compiler(source, &["check", "main.ldx", "--lang", "en"]);
    let _ = std::fs::remove_dir_all(dir);
    assert!(!output.status.success(), "accepted: {source}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn both_loops_count_as_the_model_does() {
    // The bounds are parameters, so that no loop is solved while compiling.
    let mut source = String::from(
        "function below(a: I64, b: I64) begin for i in a..<b begin print i; end print 7000; end
function upto(a: I64, b: I64) begin for i in a..=b begin print i; end print 8000; end
",
    );
    let mut expected = Vec::new();
    for a in -3_i64..=3 {
        for b in -3_i64..=3 {
            source.push_str(&format!("below({a}, {b});\nupto({a}, {b});\n"));
            expected.extend((a..b).chain([7000]).map(|n| n.to_string()));
            expected.extend((a..=b).chain([8000]).map(|n| n.to_string()));
        }
    }
    assert_eq!(run(&source), (expected, Some(0), String::new()));
}

/// An included end can be the largest value: nothing behind it is formed.
#[test]
fn a_closed_loop_ends_at_the_limits_of_every_type() {
    let mut source = String::new();
    let mut expected = Vec::new();
    macro_rules! limits {
        ($($name:literal $ty:ty),*) => {$(
            let (low, high) = (<$ty>::MIN, <$ty>::MAX);
            source.push_str(&format!(
                "function top_{0}(a: {0}, b: {0}) begin for i in a..=b begin print i; end end\n\
                 top_{0}({1}{5}, {2}{5});\ntop_{0}({3}{5}, {4}{5});\n\
                 top_{0}({2}{5}, {2}{5});\ntop_{0}({2}{5}, {3}{5});\n",
                $name, high - 2, high, low, low + 1, stringify!($ty)
            ));
            for range in [high - 2..=high, low..=low + 1, high..=high, high..=low] {
                expected.extend(range.map(|n| n.to_string()));
            }
        )*};
    }
    limits!("I8" i8, "I16" i16, "I32" i32, "I64" i64, "U8" u8, "U16" u16, "U32" u32, "U64" u64);
    assert_eq!(run(&source), (expected, Some(0), String::new()));
}

#[test]
fn continue_break_nesting_and_malay_words_work_in_a_closed_loop() {
    let source = "UNTUK i DALAM 1..=5 MULA
    JIKA i == 2 MULA LANGKAU; TAMAT
    JIKA i == 5 MULA HENTI; TAMAT
    UNTUK j DALAM i..=i + 1 MULA PAPAR i * 10 + j; TAMAT
TAMAT
";
    let expected = ["11", "12", "33", "34", "44", "45"].map(str::to_string);
    assert_eq!(run(source), (expected.to_vec(), Some(0), String::new()));
}

/// Each bound runs once, from left to right, before the first turn.
#[test]
fn bounds_run_once_and_in_order() {
    let source = "function say(n: I64) -> I64 begin print n + 100; return n; end
for i in say(1)..=say(2) begin print i; end
for i in say(1)..<say(2) begin print i; end
function size(x: []I64) -> I64 begin return array_len(x); end
let a: [I64; 4] = [1, 2, 3, 4];
print size(a[say(1)..=say(2)]);
";
    let expected = ["101", "102", "1", "2", "101", "102", "1", "101", "102", "2"];
    assert_eq!(run(source).0, expected);
}

const PARTS: &str = "function digits(x: []I64) -> I64 begin
    let n: I64 = 0;
    for i in 0..<array_len(x) begin n = n * 10 + x[i]; end
    return n * 10 + array_len(x);
end
function below(x: []I64, a: I64, b: I64) -> I64 begin return digits(x[a..<b]); end
function upto(x: []I64, a: I64, b: I64) -> I64 begin return digits(x[a..=b]); end
function size(t: STR[]) -> I64 begin print t; return text_len(t); end
function text_open(t: STR[], a: I64, b: I64) -> I64 begin return size(t[a..<b]); end
function text_closed(t: STR[], a: I64, b: I64) -> I64 begin return size(t[a..=b]); end
let list: [I64; 4] = [1, 2, 3, 4];
let word: STR[16] = \"a\u{e9}\u{20ac}z\";
";

#[test]
fn array_parts_are_those_of_the_model_or_stop_with_1001() {
    let list = [1_i64, 2, 3, 4];
    let value = |part: &[i64]| part.iter().fold(0, |n, x| n * 10 + x) * 10 + part.len() as i64;
    let (mut good, mut expected) = (String::from(PARTS), Vec::new());
    for a in 0..=5_usize {
        for b in 0..=5_usize {
            // Rust accepts `3..=2` as empty; here a start behind its end is wrong.
            let closed = if a <= b { list.get(a..=b) } else { None };
            for (name, part) in [("below", list.get(a..b)), ("upto", closed)] {
                match part {
                    Some(part) => {
                        good.push_str(&format!("print {name}(list, {a}, {b});\n"));
                        expected.push(value(part).to_string());
                    }
                    None => {
                        let (_, code, error) =
                            run(&format!("{PARTS}print {name}(list, {a}, {b});\n"));
                        assert_eq!(
                            (code, error.as_str()),
                            (Some(70), "logicodex-rt:1001\n"),
                            "{name} {a} {b}"
                        );
                    }
                }
            }
        }
    }
    assert_eq!(run(&good), (expected, Some(0), String::new()));
}

#[test]
fn text_parts_are_those_of_the_model_or_stop_with_1003_or_1004() {
    let word = "a\u{e9}\u{20ac}z";
    let (mut good, mut expected) = (String::from(PARTS), Vec::new());
    for a in 0..=8_usize {
        for b in [a.wrapping_sub(1), a, a + 1, a + 2, 6, 7] {
            if b > 8 {
                continue;
            }
            for (name, end, inside) in [
                ("text_open", b, b <= word.len()),
                ("text_closed", b + 1, b < word.len()),
            ] {
                let call = format!("print {name}(word, {a}, {b});\n");
                if a <= b && inside && word.is_char_boundary(a) && word.is_char_boundary(end) {
                    good.push_str(&call);
                    expected.push(word[a..end].to_string());
                    expected.push((end - a).to_string());
                } else {
                    let number = if a <= b && inside { 1004 } else { 1003 };
                    let (_, code, error) = run(&format!("{PARTS}{call}"));
                    let record = format!("logicodex-rt:{number}\n");
                    assert_eq!((code, error), (Some(70), record), "{name} {a} {b}");
                }
            }
        }
    }
    assert_eq!(run(&good), (expected, Some(0), String::new()));
}

#[test]
fn extreme_bounds_of_a_part_stop_the_program() {
    for (range, number) in [
        ("0, 9223372036854775807", 1001),
        ("0 - 1, 1", 1001),
        ("1, 0 - 1", 1001),
    ] {
        for name in ["below", "upto"] {
            let (_, code, error) = run(&format!("{PARTS}print {name}(list, {range});\n"));
            let record = format!("logicodex-rt:{number}\n");
            assert_eq!((code, error), (Some(70), record), "{name} {range}");
        }
    }
}

#[test]
fn a_constant_part_outside_an_array_is_found_while_compiling() {
    let source = |range: &str| {
        format!(
            "function f(x: []I64) -> I64 begin return 1; end\n\
             let a: [I64; 3] = [1, 2, 3];\nprint f(a[{range}]);\n"
        )
    };
    for range in ["0..<4", "0..=3", "2..<1", "2..=1", "3..=3"] {
        let text = refused(&source(range));
        assert!(text.contains("code: LDX-0238"), "{text}");
        assert!(text.contains(&format!("`[{range}]`")), "{text}");
    }
    for range in ["0..<3", "0..=2", "3..<3", "2..=2"] {
        let (dir, output) = compiler(&source(range), &["check", "main.ldx"]);
        let _ = std::fs::remove_dir_all(dir);
        assert!(output.status.success(), "{range}: {output:?}");
    }
}

#[test]
fn the_old_spelling_names_both_new_ones() {
    for (source, place) in [
        ("for i in 1..4 begin print i; end\n", "1:11-1:13"),
        ("for i in 1 .. 4 begin print i; end\n", "1:12-1:14"),
        ("for i in 1...4 begin print i; end\n", "1:11-1:13"),
        ("for i in 1..<=4 begin print i; end\n", "1:11-1:13"),
        ("for i in 1..==4 begin print i; end\n", "1:11-1:13"),
        ("for i in 1.. <4 begin print i; end\n", "1:11-1:13"),
        ("for i in 1.. =4 begin print i; end\n", "1:11-1:13"),
        (
            "let a: [I64; 3] = [1, 2, 3];\nprint array_len(a[0..2]);\n",
            "2:20-2:22",
        ),
    ] {
        let text = refused(source);
        assert!(text.contains("code: LDX-0249"), "{source}\n{text}");
        assert!(
            text.contains(&format!("main.ldx:{place}")),
            "{source}\n{text}"
        );
        assert!(
            text.contains("write `..<` to stop before the end, or `..=` to include the end"),
            "{source}\n{text}"
        );
    }
}

#[test]
fn the_new_signs_stand_beside_every_kind_of_bound() {
    let source = "struct P begin low: I64; high: I64; end
let p: P = P(1, 3);
let a: [I64; 2] = [2, 3];
let n: I64 = 2;
for i in p.low..<p.high begin print i; end
for i in p.low..=p.high begin print i; end
for i in a[0]..=a[1] begin print i; end
for i in n..<n + 2 begin print i; end
for i in -2..=-1 begin print i; end
for i in 1 ..= 2 begin print i; end
for i in (n)..<(4) begin print i; end
if 1 < 2 begin print 1.0 < 2.0; end
";
    let expected = [
        "1", "2", "1", "2", "3", "2", "3", "2", "3", "-2", "-1", "1", "2", "2", "3",
    ];
    assert_eq!(run(source).0[..15], expected);
}

#[test]
fn wrong_bounds_are_reported_as_for_an_open_range() {
    for bounds in ["true..{}false", "x..{}y"] {
        let source = |sign: &str| {
            format!(
                "let x: I64 = 3; let y: I32 = 5;\nfor i in {} begin print 1; end\n",
                bounds.replace("{}", sign)
            )
        };
        let (open, closed) = (refused(&source("<")), refused(&source("=")));
        assert!(open.contains("code: LDX-0029"), "{open}");
        assert_eq!(open, closed);
    }
}
