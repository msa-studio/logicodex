//! Card O1, row B6: a BOOL is one bit in memory (`i1`), and LLVM assumes that the
//! byte is 0 or 1. Every way to store one is used here, also after O2.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const STORES: &str = r#"struct S begin b: BOOL; n: U8; c: BOOL; end
function over(n: I64) -> BOOL begin return n > 5; end
function flip(INOUT b: BOOL) -> BOOL begin
    b = b == false;
    return b;
end
function last(v: []BOOL) -> BOOL begin return v[array_len(v) - 1]; end
function some(n: I64) -> Option<BOOL> begin
    if n == 0 begin return None; end
    return Some(over(n));
end
function read(n: I64) -> I64 begin
    let o: Option<BOOL> = some(n);
    match o begin
        Some(b) => begin if b begin return 1; end return 2; end,
        None => begin return 3; end
    end
end
function main() -> I64 begin
    let s: S = S(over(6), 255 as U8, over(5));
    if s.b == false begin return 1; end
    if s.c begin return 2; end
    s.c = s.b;
    if s.c == false begin return 3; end
    let a: [BOOL; 3] = [s.b, over(1), s.c];
    swap(a[0], a[1]);
    if a[0] begin return 4; end
    if last(a[0..<2]) == false begin return 5; end
    let w: BOOL = a[2];
    if flip(w) begin return 6; end
    if w begin return 7; end
    let was: BOOL = replace(a[1], over(0));
    if was == false begin return 8; end
    if a[1] begin return 9; end
    let f: [BOOL; 9] = [over(7); 9];
    if f[8] == false begin return 10; end
    if read(0) * 100 + read(1) * 10 + read(9) != 321 begin return 11; end
    let t: S = s;
    if t.b != t.c begin return 12; end
    if s.n as I64 != 255 begin return 13; end
    return 0;
end
"#;

/// The byte 2 in the place of a BOOL: two ways to read it disagree.
const CONTROL: &str = "define i64 @main() {
  %slot = alloca i8
  store volatile i8 2, ptr %slot
  %bit = load volatile i1, ptr %slot
  %byte = load volatile i8, ptr %slot
  %set = icmp ne i8 %byte, 0
  %differ = xor i1 %bit, %set
  %code = zext i1 %differ to i64
  ret i64 %code
}
";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_bool_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

/// Exit code of `p.ll` at `level`.
fn run_at(dir: &Path, level: &str) -> Option<i32> {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    let output = Command::new(PathBuf::from(prefix).join("bin/clang"))
        .args(["-w", level, "p.ll", "-o", "o"])
        .current_dir(dir)
        .output()
        .expect("start Clang");
    assert!(output.status.success(), "{output:?}");
    let status = Command::new(dir.join("o")).status().expect("run program");
    status.code()
}

#[test]
fn every_stored_bool_is_zero_or_one() {
    let dir = folder("stores");
    std::fs::write(dir.join("p.ldx"), STORES).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "p.ldx", "-o", "p", "--emit-ir"])
        .current_dir(&dir)
        .output()
        .expect("start compiler");
    assert!(output.status.success(), "{output:?}");
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    assert!(ir.contains("store i1") && ir.contains("load i1"), "{ir}");
    let built = Command::new(dir.join("p")).status().expect("run program");
    assert_eq!(built.code(), Some(0), "failed condition");
    assert_eq!(run_at(&dir, "-O0"), Some(0), "failed condition at O0");
    assert_eq!(run_at(&dir, "-O2"), Some(0), "failed condition after O2");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_wrong_byte_would_give_a_wrong_bool() {
    let dir = folder("control");
    std::fs::write(dir.join("p.ll"), CONTROL).expect("write IR");
    assert_eq!(run_at(&dir, "-O0"), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}
