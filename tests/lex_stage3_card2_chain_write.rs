//! LEX-BC Stage 3 Card 2: writes through field/index chains use the same
//! address path as reads, evaluate each component once, and preserve neighbors.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn malay(source: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(match word.as_str() {
            "public" => "AWAM",
            "function" => "FUNGSI",
            "struct" => "BENTUK",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "INOUT" => "UBAH",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

fn run(name: &str, files: &[(&str, String)]) -> (bool, String) {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ldx_card2_{name}_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, source) in files {
        std::fs::write(dir.join(file), source).unwrap();
    }
    let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", dir.join("main.ldx").to_str().unwrap()])
        .output()
        .unwrap();
    if !compile.status.success() {
        let text = String::from_utf8_lossy(&compile.stderr).into_owned();
        let _ = std::fs::remove_dir_all(&dir);
        return (false, text);
    }
    let output = Command::new(dir.join("main")).output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&dir);
    (output.status.success(), text)
}

#[test]
fn chain_writes_preserve_neighbors_and_work_in_both_languages() {
    let source = r#"
struct P begin v: [I64; 3]; end
let pv: [I64; 3] = [1, 2, 3];
let p: P = P(pv);
p.v[1] = 9;
p.v[2] += 4;
let m: [[I64; 3]; 2] = [[10, 11, 12], [20, 21, 22]];
m[1][0] = 99;
m[0][2] -= 3;
let a: [P; 2] = [p, p];
a[1].v[0] = 77;
print p.v[0]; print p.v[1]; print p.v[2];
print a[0].v[0]; print a[1].v[0]; print a[1].v[1]; print a[1].v[2];
print m[0][0]; print m[0][1]; print m[0][2];
print m[1][0]; print m[1][1]; print m[1][2];
"#;
    for (name, source) in [("en", source.to_string()), ("ms", malay(source))] {
        let (ok, stdout) = run(name, &[("main.ldx", source)]);
        assert!(ok, "{name} failed: {stdout}");
        assert_eq!(stdout, "1\n9\n7\n1\n77\n9\n7\n10\n11\n9\n99\n21\n22\n");
    }
}

#[test]
fn chain_write_through_inout_reaches_caller() {
    let source = r#"
struct P begin v: [I64; 3]; end
function bump(INOUT p: P) -> I64 begin
    p.v[1] += 5;
    return p.v[1];
end
let pv: [I64; 3] = [1, 2, 3];
let p: P = P(pv);
print bump(p); print p.v[0]; print p.v[1]; print p.v[2];
"#;
    for (name, source) in [("en", source.to_string()), ("ms", malay(source))] {
        let (ok, stdout) = run(name, &[("main.ldx", source)]);
        assert!(ok, "{name} failed: {stdout}");
        assert_eq!(stdout, "7\n1\n7\n3\n");
    }
}

#[test]
fn chain_writes_work_in_an_imported_module_in_both_languages() {
    let module = r#"
public struct P begin v: [I64; 2]; end
public function run() -> I64 begin
    let pv: [I64; 2] = [4, 5];
    let a: [P; 2] = [P(pv), P(pv)];
    a[1].v[0] = 41;
    a[1].v[1] += 2;
    return a[1].v[0] + a[1].v[1] + a[0].v[0] + a[0].v[1];
end
"#;
    for (name, module) in [("en", module.to_string()), ("ms", malay(module))] {
        let main = if name == "en" {
            "import ops;\nprint ops.run();\n".to_string()
        } else {
            malay("import ops;\nprint ops.run();\n")
        };
        let files = [("main.ldx", main), ("ops.ldx", module)];
        let (ok, stdout) = run(name, &files);
        assert!(ok, "{name} failed: {stdout}");
        assert_eq!(stdout, "57\n");
    }
}

#[test]
fn call_started_chain_remains_rejected() {
    let source = r#"
struct P begin x: I64; end
function make() -> P begin return P(0); end
make().x = 1;
"#;
    let (ok, stderr) = run("call_rejected", &[("main.ldx", source.to_string())]);
    assert!(!ok, "call-started chain unexpectedly compiled: {stderr}");
    assert!(
        stderr.contains("LDX-0156")
            && stderr.contains("writing through an element chain is not yet supported"),
        "{stderr}"
    );
}

const TRACE: &str = r#"
function i() -> I64 begin print 11; return 1; end
function j() -> I64 begin print 22; return 0; end
function v() -> I64 begin print 33; return 7; end
function far() -> I64 begin print 44; return 5; end
struct P begin a: U8; v: [I64; 3]; z: U8; end
let m: [[I64; 2]; 2] = [[1, 2], [3, 4]];
let pv: [I64; 3] = [1, 2, 3];
let q: [P; 2] = [P(8u8, pv, 9u8), P(8u8, pv, 9u8)];
"#;

fn both_languages(name: &str, source: &str, expected: &str) {
    for (language, source) in [("en", source.to_string()), ("ms", malay(source))] {
        let (_, stdout) = run(&format!("{name}_{language}"), &[("main.ldx", source)]);
        assert_eq!(stdout, expected, "{name}, {language}");
    }
}

/// The value runs first, then each index once, left to right (RFC, P0-7).
#[test]
fn every_index_of_a_chain_runs_once_from_left_to_right() {
    let cells = "print m[0][0]; print m[0][1]; print m[1][0]; print m[1][1];\n";
    for (name, write, expected) in [
        ("set", "m[i()][j()] = v();\n", "33\n11\n22\n1\n2\n7\n4\n"),
        ("add", "m[i()][j()] += v();\n", "33\n11\n22\n1\n2\n10\n4\n"),
        ("mul", "m[i()][j()] *= v();\n", "33\n11\n22\n1\n2\n21\n4\n"),
    ] {
        both_languages(name, &format!("{TRACE}{write}{cells}"), expected);
    }
    let write = "q[i()].v[j()] += v();\n";
    let cells = "print q[0].v[0]; print q[1].a; print q[1].v[0]; print q[1].v[1]; print q[1].z;\n";
    both_languages(
        "field",
        &format!("{TRACE}{write}{cells}"),
        "33\n11\n22\n1\n8\n8\n2\n9\n",
    );
}

/// The read and the write of `+=` use one element when an index has an effect.
#[test]
fn compound_chain_write_reads_and_writes_one_element() {
    let source = r#"
function next(INOUT c: [I64; 1]) -> I64 begin c[0] += 1; return c[0] - 1; end
let calls: [I64; 1] = [0];
let m: [[I64; 1]; 3] = [[10], [20], [30]];
m[next(calls)][0] += 1;
print m[0][0]; print m[1][0]; print m[2][0]; print calls[0];
"#;
    both_languages("one_element", source, "11\n20\n30\n1\n");
}

#[test]
fn a_wrong_index_at_any_level_stops_before_the_write() {
    for (name, write, expected) in [
        ("outer_set", "m[far()][j()] = v();\n", "33\n44\n"),
        ("inner_set", "m[i()][far()] = v();\n", "33\n11\n44\n"),
        ("outer_add", "m[far()][j()] += v();\n", "33\n44\n22\n"),
        ("inner_add", "m[i()][far()] += v();\n", "33\n11\n44\n"),
    ] {
        let source = format!("{TRACE}{write}print 99;\n");
        let (ok, stdout) = run(name, &[("main.ldx", source)]);
        assert!(!ok, "{name} must stop");
        assert!(stdout.starts_with(expected), "{name}: {stdout}");
        assert!(!stdout.contains("99"), "{name}: {stdout}");
    }
    for (name, write) in [
        ("const_outer", "m[2][0] = 1;"),
        ("const_inner", "m[0][2] = 1;"),
    ] {
        let (ok, stderr) = run(name, &[("main.ldx", format!("{TRACE}{write}\n"))]);
        assert!(!ok && stderr.contains("LDX-0023"), "{name}: {stderr}");
    }
}

#[test]
fn narrow_and_owned_neighbours_are_unchanged() {
    let source = r#"
struct N begin t: STR[8]; end
struct W begin a: U8; n: N; u: [U8; 3]; b: [Bool; 2]; z: U8; end
let u: [U8; 3] = [1u8, 2u8, 3u8];
let b: [Bool; 2] = [false, false];
let a: [W; 2] = [W(1u8, N("ab"), u, b, 2u8), W(3u8, N("cd"), u, b, 4u8)];
let n: N = N("zz");
a[1].n = n; a[0].n.t = "hello"; a[1].u[1] = 255u8; a[1].b[0] = true;
print a[0].a; print a[0].n.t; print a[0].u[1]; print a[0].b[0]; print a[0].z;
print a[1].a; print a[1].n.t; print a[1].u[0]; print a[1].u[1]; print a[1].u[2];
print a[1].b[0]; print a[1].b[1]; print a[1].z;
"#;
    both_languages(
        "neighbours",
        source,
        "1\nhello\n2\n0\n2\n3\nzz\n1\n255\n3\n1\n0\n4\n",
    );
}

#[test]
fn forbidden_chain_writes_keep_their_diagnostics() {
    let owned = r#"
struct N begin t: STR[8]; end
struct W begin n: N; k: I64; end
let a: [W; 2] = [W(N("ab"), 1), W(N("cd"), 2)];
let n: N = N("zz");
"#;
    let read_only = "function f(p: P) -> I64 begin p.v[1] = 3; return 0; end\n";
    for (name, source, code) in [
        ("read_only", format!("{TRACE}{read_only}"), "LDX-0199"),
        (
            "moved",
            format!("{owned}a[1].n = n;\nprint n.t;\n"),
            "LDX-0021",
        ),
        ("partial", format!("{owned}a[1].n = a[0].n;\n"), "LDX-0085"),
        ("type", format!("{TRACE}m[1][0] = true;\n"), "LDX-0028"),
    ] {
        let (ok, stderr) = run(name, &[("main.ldx", source)]);
        assert!(!ok && stderr.contains(code), "{name}: {stderr}");
    }
}
