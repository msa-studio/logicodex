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
