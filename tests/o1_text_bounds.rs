//! Card O1, row A5: no text operation reads or writes outside the text, also
//! for an empty text and at the last byte. AddressSanitizer of the pinned
//! Clang watches the emitted IR.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HELPERS: &str = r#"function slice(t: STR[], a: I64, b: I64) -> I64 begin
    let d: STR[8] = "";
    text_slice(d, t, a, b);
    return text_len(d);
end
function all(t: STR[]) -> I64 begin
    let d: STR[4] = "";
    text_copy(d, t);
    let n: I64 = text_len(d) * 10 + text_scalar_count(t);
    if t == "" begin n += 1000; end
    if t == d begin n += 2000; end
    text_append(d, t[0..0]);
    return n + text_len(t[text_len(t)..text_len(t)]);
end
function put(INOUT d: STR[]) -> I64 begin
    text_copy(d, "abc");
    text_push_byte(d, 100);
    return text_len(d);
end
"#;

fn succeed(command: &mut Command) -> Output {
    let output = command.output().expect("start command");
    assert!(output.status.success(), "{command:?}: {output:?}");
    output
}

/// Each condition must hold, and the program must stay inside its memory.
fn check(name: &str, lets: &str, conditions: &[&str]) {
    let dir = std::env::temp_dir().join(format!("ldx_o1_text_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    let mut source = format!("{HELPERS}function main() -> I64 begin\n{lets}\n");
    for (at, condition) in conditions.iter().enumerate() {
        let fails = condition.replace("==", "!=");
        source += &format!("    if {fails} begin return {}; end\n", at + 1);
    }
    source += "    return 0;\nend\n";
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    let at = |program: &Path| {
        let mut command = Command::new(program);
        command.current_dir(&dir);
        command
    };
    let compiler = Path::new(env!("CARGO_BIN_EXE_logicodex"));
    succeed(at(compiler).args(["compile", "p.ldx", "-o", "p", "--emit-ir"]));
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let watched: Vec<_> = ir
        .lines()
        .map(|line| match line.rfind(')') {
            Some(end) if line.starts_with("define ") => {
                format!("{}) sanitize_address{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_string(),
        })
        .collect();
    std::fs::write(dir.join("p.ll"), watched.join("\n")).expect("write IR");
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    let clang = PathBuf::from(prefix).join("bin/clang");
    succeed(at(&clang).args(["-w", "-O0", "-fsanitize=address", "p.ll", "-o", "p"]));
    let output = at(&dir.join("p"))
        .env("ASAN_OPTIONS", "detect_leaks=0")
        .output()
        .expect("run program");
    let _ = std::fs::remove_dir_all(&dir);
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(!report.contains("AddressSanitizer"), "{name}: {report}");
    assert_eq!(output.status.code(), Some(0), "{name}: failed condition");
}

#[test]
fn a_slice_of_an_empty_text_reads_nothing() {
    check("empty", "", &["slice(\"\", 0, 0) == 0"]);
}

#[test]
fn a_slice_of_an_empty_part_at_the_end_reads_nothing() {
    let lets = "    let s: STR[8] = \"abcdefgh\";";
    check("end", lets, &["slice(s[8..8], 0, 0) == 0"]);
    check("part", lets, &["all(s[8..8]) == 3000"]);
}

#[test]
fn half_full_text_copy_has_no_unwritten_byte_dependency() {
    let lets = "    let s: STR[8] = \"ab\";\n    let d: STR[8] = \"\";\n    text_copy(d, s);";
    check("half_full_copy", lets, &["text_len(d) == 2", "d == \"ab\""]);
}

#[test]
fn every_text_operation_stays_inside_at_the_limits() {
    let lets =
        "    let s: STR[4] = \"ab\";\n    let f: STR[4] = \"a€\";\n    let w: STR[4] = \"\";";
    check(
        "limits",
        lets,
        &[
            "all(\"\") == 3000",
            "all(f[4..4]) == 3000",
            "all(s) == 2022",
            "all(f) == 2042",
            "slice(f, 1, 4) == 3",
            "slice(f, 4, 4) == 0",
            "put(w) == 4",
            "text_byte_at(w, 3) == 100",
        ],
    );
}
