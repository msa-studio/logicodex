//! Card O1, row B5: a copy of a struct with a text copies the whole capacity,
//! so bytes that were never written are loaded. No branch, address or exit
//! code may depend on them. MemorySanitizer of the pinned Clang watches this;
//! AddressSanitizer cannot see it.
//!
//! No program here reads a file or stdin: the kernel writes those bytes
//! through inline assembly, which MemorySanitizer does not follow.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const REPORT: &str = "MemorySanitizer: use-of-uninitialized-value";

/// The same shape as a real mistake: a branch on memory that nobody wrote.
/// Logicodex cannot express it, so the control is LLVM IR.
const CONTROL: &str = "define i64 @main() sanitize_memory {
  %slot = alloca i64
  %value = load i64, ptr %slot
  %same = icmp eq i64 %value, 3
  br i1 %same, label %yes, label %no
yes:
  ret i64 1
no:
  ret i64 0
}
";

const SOURCE: &str = r#"struct S begin
    t: STR[8];
    b: BOOL;
    n: I64;
end
struct W begin
    a: [S; 2];
    q: STR[16];
end
function make(n: I64) -> S begin
    let t: STR[8] = "ab";
    let s: S = S(t, n > 3, n);
    return s;
end
function wrap() -> W begin
    let a: [S; 2] = [make(3), make(4)];
    let w: W = W(a, "xyz");
    return w;
end
function some(n: I64) -> Option<S> begin
    if n == 0 begin return None; end
    return Some(make(n));
end
function value(n: I64) -> I64 begin
    let o: Option<S> = some(n);
    match o begin
        Some(s) => begin
            if s.t != "ab" begin return 90; end
            if s.b begin return s.n * 2; end
            return s.n;
        end,
        None => begin return 7; end
    end
end
function main() -> I64 begin
    let s: S = make(5);
    if s.t != "ab" begin return 1; end
    if s.b == false begin return 2; end
    print s.t;
    let w: W = wrap();
    let k: I64 = s.n - 4;
    if w.a[k].t != "ab" begin return 3; end
    if w.a[0].b begin return 4; end
    if w.q != "xyz" begin return 5; end
    print w.q;
    if value(0) != 7 begin return 6; end
    if value(3) != 3 begin return 7; end
    if value(6) != 12 begin return 8; end
    let d: STR[8] = "";
    text_copy(d, w.a[k].t);
    if d != w.a[0].t begin return 9; end
    return 0;
end
"#;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_msan_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn succeed(command: &mut Command) {
    let output = command.output().expect("start command");
    assert!(output.status.success(), "{command:?}: {output:?}");
}

/// Build `p.ll` of `dir` with MemorySanitizer and run it.
fn run_watched(dir: &Path) -> Output {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    let clang = PathBuf::from(prefix).join("bin/clang");
    succeed(
        Command::new(clang)
            .args(["-w", "-O0", "-fsanitize=memory", "p.ll", "-o", "watched"])
            .current_dir(dir),
    );
    let output = Command::new(dir.join("watched"))
        .output()
        .expect("run program");
    let _ = std::fs::remove_dir_all(dir);
    output
}

#[test]
fn the_control_is_reported() {
    let dir = folder("control");
    std::fs::write(dir.join("p.ll"), CONTROL).expect("write IR");
    let output = run_watched(&dir);
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(
        report.contains(REPORT),
        "MemorySanitizer is blind: {report}"
    );
    assert!(!output.status.success());
}

#[test]
fn no_result_depends_on_unwritten_bytes() {
    let dir = folder("copies");
    std::fs::write(dir.join("p.ldx"), SOURCE).expect("write source");
    succeed(
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "p.ldx", "-o", "p", "--emit-ir"])
            .current_dir(&dir),
    );
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let mut functions = 0;
    let watched: Vec<_> = ir
        .lines()
        .map(|line| match line.rfind(')') {
            Some(end) if line.starts_with("define ") => {
                functions += 1;
                format!("{}) sanitize_memory{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_string(),
        })
        .collect();
    assert!(functions >= 5, "only {functions} functions are watched");
    // The premise of this row: a copy of the whole capacity exists.
    assert!(ir.contains("acopy"), "no copy of a whole text:\n{ir}");
    std::fs::write(dir.join("p.ll"), watched.join("\n")).expect("write IR");
    let output = run_watched(&dir);
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(!report.contains("MemorySanitizer"), "{report}");
    assert_eq!(output.status.code(), Some(0), "failed condition");
    assert_eq!(output.stdout, b"ab\nxyz\n");
}
