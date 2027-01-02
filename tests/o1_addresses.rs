//! Card O1, rows A4, B8 and B11: every address that a program forms names the
//! object it was made from, stays inside it, and is not used after the object
//! is gone. AddressSanitizer of the pinned Clang watches the emitted IR, also
//! for a stack object after its function returned; then the same program runs
//! after `default<O2>`. Each way of looking has a control that must fail.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// B8: a view is an integer address and a length. The caller and the callee
/// must see each other's writes, through parts of parts and in any order.
const VIEWS: &str = r#"struct S begin h: I64; xs: [I32; 5]; t: STR[8]; end
function bump(INOUT v: []I64) -> I64 begin
    let last: I64 = array_len(v) - 1;
    v[0] += 10;
    v[last] += 100;
    return v[0];
end
function halves(INOUT v: []I64) -> I64 begin
    let n: I64 = array_len(v);
    if n < 2 begin
        v[0] += 1;
        return v[0];
    end
    return halves(v[0..<n / 2]) + halves(v[n / 2..<n]);
end
function narrow(INOUT v: []I32) -> I64 begin
    v[1] = (0 - 7) as I32;
    return v[0] as I64;
end
function fill(INOUT t: STR[]) -> I64 begin
    text_copy(t, "xyz");
    text_push_byte(t, 33);
    return text_len(t);
end
function size(t: STR[]) -> I64 begin return text_len(t); end
function main() -> I64 begin
    let a: [I64; 6] = [1, 2, 3, 4, 5, 6];
    let old: I64 = a[1];
    if bump(a[1..<4]) != 12 begin return 1; end
    if old != 2 begin return 2; end
    if a[1] + a[3] != 116 begin return 3; end
    if a[0] + a[4] != 6 begin return 4; end
    if halves(a) != 137 begin return 5; end
    if a[5] != 7 begin return 6; end
    a[2] = 3;
    if bump(a[2..<3]) != 113 begin return 7; end
    if a[2] != 113 begin return 8; end
    let xs: [I32; 5] = [1 as I32, 2 as I32, 3 as I32, 4 as I32, 5 as I32];
    let s: S = S(9, xs, "ab");
    if narrow(s.xs[3..<5]) != 4 begin return 9; end
    if s.xs[4] as I64 != 0 - 7 begin return 10; end
    if s.h != 9 begin return 11; end
    if fill(s.t) != 4 begin return 12; end
    if s.t != "xyz!" begin return 13; end
    if size(s.t[4..<4]) != 0 begin return 14; end
    return 0;
end
"#;

/// A4: a store, `replace` and `swap` reach the last element and no further.
const PLACES: &str = r#"struct P begin n: I64; t: STR[3]; end
function last(INOUT v: []I64, n: I64) -> I64 begin
    let at: I64 = array_len(v) - 1;
    swap(v[0], v[at]);
    return replace(v[at], n);
end
function main() -> I64 begin
    let a: [I64; 3] = [1, 2, 3];
    let k: I64 = 2;
    a[k] = 30;
    a[k] += 1;
    if last(a, 7) != 1 begin return 1; end
    if a[0] != 31 begin return 2; end
    if a[k] != 7 begin return 3; end
    swap(a[k], a[k]);
    if a[k] != 7 begin return 4; end
    let b: [U8; 3] = [1 as U8, 2 as U8, 255 as U8];
    swap(b[0], b[k]);
    if b[0] as I64 != 255 begin return 5; end
    let p: P = P(1, "abc");
    let q: P = P(2, "de");
    let ps: [P; 2] = [p, q];
    swap(ps[0], ps[k - 1]);
    if ps[1].t != "abc" begin return 6; end
    swap(ps[k - 1], ps[k - 1]);
    if ps[1].t != "abc" begin return 7; end
    let was: P = replace(ps[k - 1], P(3, "xyz"));
    if was.t != "abc" begin return 8; end
    if ps[1].t != "xyz" begin return 9; end
    let g: [[I64; 2]; 2] = [[1, 2], [3, 4]];
    swap(g[0], g[k - 1]);
    g[k - 1][k - 1] = 9;
    if g[0][1] * 10 + g[1][1] != 49 begin return 10; end
    return 0;
end
"#;

/// B11: a returned value must live in the caller. The calls after it use the
/// same stack again, so an address into a dead function would show.
const RETURNS: &str = r#"struct S begin t: STR[8]; a: [I64; 3]; end
struct L begin s: [S; 2]; end
function make(n: I64) -> S begin
    let t: STR[8] = "abc";
    text_push_byte(t, 48 + n);
    let a: [I64; 3] = [n, n + 1, n + 2];
    let s: S = S(t, a);
    return s;
end
function list(n: I64) -> L begin
    let r: [S; 2] = [make(n), make(n + 1)];
    let l: L = L(r);
    return l;
end
function row(n: I64) -> [I64; 3] begin
    let r: [I64; 3] = [n, n * 2, n * 3];
    return r;
end
function some(n: I64) -> Option<S> begin
    if n == 0 begin return None; end
    let s: S = make(n);
    return Some(s);
end
function deep(n: I64) -> S begin
    if n == 0 begin return make(1); end
    let s: S = deep(n - 1);
    s.a[0] += 1;
    return s;
end
function noise(n: I64) -> I64 begin
    let x: [I64; 40] = [n; 40];
    return x[n] + x[39];
end
function value(n: I64) -> I64 begin
    let o: Option<S> = some(n);
    let z: I64 = noise(3);
    match o begin
        Some(s) => begin return s.a[2] + z; end,
        None => begin return z; end
    end
end
function main() -> I64 begin
    let s: S = make(4);
    if noise(5) != 10 begin return 1; end
    if s.t != "abc4" begin return 2; end
    let l: L = list(6);
    let r: [I64; 3] = row(7);
    if noise(5) != 10 begin return 3; end
    if l.s[1].t != "abc7" begin return 4; end
    if l.s[0].a[2] + r[2] != 29 begin return 5; end
    if value(0) != 6 begin return 6; end
    if value(2) != 10 begin return 7; end
    let d: S = deep(20);
    if noise(5) != 10 begin return 8; end
    if d.a[0] != 21 begin return 9; end
    let sum: I64 = 0;
    for i in 0..<2000 begin
        let t: S = make(i % 9);
        sum += t.a[1];
    end
    if sum != 9993 begin return 10; end
    return 0;
end
"#;

/// A stack address that is used after its function returned.
const DEAD_ADDRESS: &str = "define ptr @give() noinline {
  %slot = alloca [4 x i64]
  store i64 5, ptr %slot
  ret ptr %slot
}
define i64 @main() {
  %dead = call ptr @give()
  %value = load i64, ptr %dead
  ret i64 0
}
";

/// One element past an array, through an integer as in our views.
const PAST_THE_END: &str = "define i64 @write(i64 %address) noinline {
  %data = inttoptr i64 %address to ptr
  %slot = getelementptr i64, ptr %data, i64 3
  store i64 1, ptr %slot
  ret i64 0
}
define i64 @main() {
  %array = alloca [3 x i64]
  %address = ptrtoint ptr %array to i64
  %done = call i64 @write(i64 %address)
  ret i64 0
}
";

/// A false promise (`noalias`) about an address that arrives as an integer.
/// Without O2 the program returns 2; O2 believes the promise.
const FALSE_PROMISE: &str = "define i64 @both(ptr noalias %first, i64 %address) noinline {
  store i64 1, ptr %first
  %second = inttoptr i64 %address to ptr
  store i64 2, ptr %second
  %value = load i64, ptr %first
  ret i64 %value
}
define i64 @main() {
  %slot = alloca i64
  %address = ptrtoint ptr %slot to i64
  %value = call i64 @both(ptr %slot, i64 %address)
  ret i64 %value
}
";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_address_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn succeed(command: &mut Command) {
    let output = command.output().expect("start command");
    assert!(output.status.success(), "{command:?}: {output:?}");
}

fn clang(dir: &Path, arguments: &[&str]) {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    let program = PathBuf::from(prefix).join("bin/clang");
    succeed(
        Command::new(program)
            .arg("-w")
            .args(arguments)
            .current_dir(dir),
    );
}

fn run(program: &Path) -> Output {
    Command::new(program)
        .env(
            "ASAN_OPTIONS",
            "detect_leaks=0:detect_stack_use_after_return=1",
        )
        .output()
        .expect("run program")
}

/// Run `ir` with every function watched by AddressSanitizer.
fn run_watched(dir: &Path, ir: &str) -> Output {
    let watched: Vec<_> = ir
        .lines()
        .map(|line| match line.rfind(')') {
            Some(end) if line.starts_with("define ") => {
                format!("{}) sanitize_address{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_string(),
        })
        .collect();
    std::fs::write(dir.join("w.ll"), watched.join("\n")).expect("write IR");
    let options = "-fsanitize-address-use-after-return=always";
    clang(
        dir,
        &["-O0", "-fsanitize=address", options, "w.ll", "-o", "w"],
    );
    run(&dir.join("w"))
}

/// Run `ir` after the passes of `level`.
fn run_at(dir: &Path, ir: &str, level: &str) -> Output {
    std::fs::write(dir.join("o.ll"), ir).expect("write IR");
    clang(dir, &[level, "o.ll", "-o", "o"]);
    run(&dir.join("o"))
}

/// Exit code 0 means that every condition of the program holds.
fn check(name: &str, source: &str) {
    let dir = folder(name);
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    succeed(
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "p.ldx", "-o", "p", "--emit-ir"])
            .current_dir(&dir),
    );
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    assert!(ir.contains("inttoptr"), "{name}: no address as an integer");
    let built = run(&dir.join("p"));
    let watched = run_watched(&dir, &ir);
    let optimized = run_at(&dir, &ir, "-O2");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(built.status.code(), Some(0), "{name}: failed condition");
    let report = String::from_utf8_lossy(&watched.stderr);
    assert!(!report.contains("AddressSanitizer"), "{name}: {report}");
    assert_eq!(watched.status.code(), Some(0), "{name}: watched");
    assert_eq!(optimized.status.code(), Some(0), "{name}: after O2");
}

#[test]
fn a_view_and_its_array_see_each_other() {
    check("views", VIEWS);
}

#[test]
fn a_store_or_an_exchange_stays_inside() {
    check("places", PLACES);
}

#[test]
fn a_returned_value_lives_in_the_caller() {
    check("returns", RETURNS);
}

#[test]
fn the_controls_are_found() {
    let dir = folder("controls");
    for (ir, report) in [
        (DEAD_ADDRESS, "stack-use-after-return"),
        (PAST_THE_END, "stack-buffer-overflow"),
    ] {
        let output = run_watched(&dir, ir);
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(text.contains(report), "{report} was not found: {text}");
    }
    assert_eq!(run_at(&dir, FALSE_PROMISE, "-O0").status.code(), Some(2));
    assert_eq!(run_at(&dir, FALSE_PROMISE, "-O2").status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// B8 and B11: the rules that keep an address from leaving the call it was made
/// for, and a place from having two names when one of them may write.
#[test]
fn a_view_cannot_outlive_its_call_or_share_a_written_place() {
    let dir = folder("rules");
    for (code, items, body) in [
        ("LDX-0224", "", "let v: []I64 = a;"),
        ("LDX-0225", "struct S begin v: []I64; end", ""),
        (
            "LDX-0229",
            "function f(v: []I64) -> []I64 begin return v; end",
            "",
        ),
        (
            "LDX-0230",
            "function f() -> Option<[]I64> begin return None; end",
            "",
        ),
        ("LDX-0237", "", "let v = a[0..<1];"),
        (
            "LDX-0074",
            "function f(v: []I64, INOUT w: [I64; 2]) -> I64 begin return 0; end",
            "f(a[0..<1], a);",
        ),
    ] {
        let source = format!(
            "{items}\nfunction main() -> I64 begin\nlet a: [I64; 2] = [1, 2];\n{body}\nreturn a[0];\nend\n"
        );
        std::fs::write(dir.join("p.ldx"), source).expect("write source");
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["check", "p.ldx"])
            .current_dir(&dir)
            .output()
            .expect("start compiler");
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{code}: accepted");
        assert!(text.contains(&format!("code: {code}\n")), "{code}: {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
