//! Card O1: the promises that hold only because a check ran first. Each program
//! runs as built and after `default<O2>`; a promise that is false shows there.
//! The names of the tests stand in the rows of `docs/architecture/llvm-promises.md`.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// B1, B2, B3: the limits of each width.
const ARITHMETIC: &str = r#"function d8(a: I8, b: I8) -> I8 begin return a / b; end
function d16(a: I16, b: I16) -> I16 begin return a / b; end
function d32(a: I32, b: I32) -> I32 begin return a / b; end
function d64(a: I64, b: I64) -> I64 begin return a / b; end
function r16(a: I16, b: I16) -> I16 begin return a % b; end
function r32(a: I32, b: I32) -> I32 begin return a % b; end
function tu32(a: U32, b: U32) -> U32 begin return a / b; end
function tu64(a: U64, b: U64) -> U64 begin return a % b; end
function l8(a: U8, n: U8) -> U8 begin return a << n; end
function l16(a: I16, n: I16) -> I16 begin return a << n; end
function l32(a: I32, n: I32) -> I32 begin return a << n; end
function l64(a: I64, n: I64) -> I64 begin return a << n; end
function s8(a: I8, n: I8) -> I8 begin return a >> n; end
function s32(a: I32, n: I32) -> I32 begin return a >> n; end
function su(a: U64, n: U64) -> U64 begin return a >> n; end
function ti8(x: F64) -> I8 begin return x as I8; end
function ti32(x: F64) -> I32 begin return x as I32; end
function ti64(x: F64) -> I64 begin return x as I64; end
function b8(x: F32) -> U8 begin return x as U8; end
function b64(x: F64) -> U64 begin return x as U64; end
function main() -> I64 begin
    let m8: I8 = (0 - 128) as I8;
    let m16: I16 = (0 - 32768) as I16;
    let m32: I32 = (0 - 2147483648) as I32;
    let m64: I64 = 0 - 9223372036854775807 - 1;
    if d8(m8, (0 - 1) as I8) != m8 begin return 1; end
    if d16(m16, (0 - 1) as I16) != m16 begin return 2; end
    if d32(m32, (0 - 1) as I32) != m32 begin return 3; end
    if d64(m64, 0 - 1) != m64 begin return 4; end
    if d64(0, 0 - 1) != 0 begin return 5; end
    if r16(m16, (0 - 1) as I16) != 0i16 begin return 6; end
    if r32((0 - 7) as I32, 2i32) != (0 - 1) as I32 begin return 7; end
    if tu32((0 - 1) as U32, 2u32) != 2147483647u32 begin return 8; end
    if tu64((0 - 1) as U64, 10u64) != 5u64 begin return 9; end
    if l8(1u8, 7u8) != 128u8 begin return 10; end
    if l8(1u8, 8u8) != 0u8 begin return 11; end
    if l8(1u8, 255u8) != 0u8 begin return 12; end
    if l16(1i16, 15i16) != m16 begin return 13; end
    if l16(1i16, 16i16) != 0i16 begin return 14; end
    if l32(1i32, 31i32) != m32 begin return 15; end
    if l32(1i32, 32i32) != 0i32 begin return 16; end
    if l32(1i32, 64i32) != 0i32 begin return 17; end
    if l64(1, 63) != m64 begin return 18; end
    if l64(1, 64) != 0 begin return 19; end
    if s8(m8, 7i8) != (0 - 1) as I8 begin return 20; end
    if s8(m8, 9i8) != (0 - 1) as I8 begin return 21; end
    if s32(m32, 33i32) != (0 - 1) as I32 begin return 22; end
    if su((0 - 1) as U64, 63u64) != 1u64 begin return 23; end
    if su((0 - 1) as U64, 64u64) != 0u64 begin return 24; end
    let zero: F64 = 0.0;
    let endless: F64 = 1.0 / zero;
    let nan: F64 = zero / zero;
    let least: F64 = 0.0 - endless;
    if ti64(endless) != 9223372036854775807 begin return 25; end
    if ti64(least) != m64 begin return 26; end
    if ti64(nan) != 0 begin return 27; end
    if ti64(9223372036854775808.0) != 9223372036854775807 begin return 28; end
    if ti32(2147483648.0) != 2147483647i32 begin return 29; end
    if ti32(0.0 - 2147483649.0) != m32 begin return 30; end
    if ti8(128.0) != 127i8 begin return 31; end
    if ti8(nan) != 0i8 begin return 32; end
    if b8(256.0 as F32) != 255u8 begin return 33; end
    if b8((0.0 - 1.0) as F32) != 0u8 begin return 34; end
    if b64(least) != 0u64 begin return 35; end
    if b64(endless) != (0 - 1) as U64 begin return 36; end
    return 0;
end
"#;

/// A1, A2, A3, A11, B4: parts of length 0, arrays of length 0 and 1, a place
/// that is assigned to itself, and a function with no way to its end.
const PLACES: &str = r#"struct S begin a: I64; t: STR[8]; r: [I32; 3]; end
function sum(v: []I64) -> I64 begin
    let s: I64 = 0;
    for i in 0..<array_len(v) begin s += v[i]; end
    return s;
end
function part(v: []I64, x: I64, y: I64) -> I64 begin return sum(v[x..<y]); end
function again(v: []I64, x: I64, y: I64) -> I64 begin return part(v[x..<y], 0, 0); end
function both(n: I64) -> I64 begin
    for i in 0..<n begin
        if i > 3 begin return 1; end else begin
            if n == 2 begin return 2; end else begin i == 9; end
        end
    end
    if n > 0 begin return 3; end else begin return 4; end
end
function main() -> I64 begin
    let a: [I64; 4] = [1, 2, 3, 4];
    if part(a, 4, 4) != 0 begin return 1; end
    if part(a, 0, 0) != 0 begin return 2; end
    if again(a, 4, 4) != 0 begin return 3; end
    if part(a, 3, 4) != 4 begin return 4; end
    a = a;
    if sum(a) != 10 begin return 5; end
    let n: I64 = a[3];
    let one: [I64; 1] = [n; 1];
    let copy: [I64; 1] = one;
    let none: [I64; 0] = [];
    let other: [I64; 0] = none;
    if sum(copy) + sum(other) != 4 begin return 6; end
    let g: [[I64; 2]; 2] = [[1, 2], [3, 4]];
    g = g;
    g[1] = g[1];
    swap(g[0], g[n - 4]);
    if g[0][1] * 10 + g[1][0] != 23 begin return 7; end
    let r: [I32; 3] = [7i32, 8i32, 9i32];
    let s: S = S(1, "abc", r);
    s = s;
    if s.t != "abc" begin return 8; end
    if s.r[2] != 9i32 begin return 9; end
    if both(9) * 1000 + both(2) * 100 + both(1) * 10 + both(0) != 1234 begin return 10; end
    return 0;
end
"#;

/// A13: own functions with the names of C library functions that LLVM knows.
const LIBRARY_NAMES: &str = r#"function memcpy(a: I64, b: I64, c: I64) -> I64 begin return a * 100 + b * 10 + c; end
function memset(a: I64, b: I64, c: I64) -> I64 begin return c; end
function strlen(a: I64) -> I64 begin return a + 1; end
function abs(a: I64) -> I64 begin return a; end
function sqrt(a: F64) -> F64 begin return a + 1.0; end
function free(a: I64) -> I64 begin return a * 2; end
function main() -> I64 begin
    if memcpy(1, 2, 3) != 123 begin return 1; end
    if memset(1, 2, 3) != 3 begin return 2; end
    if strlen(4) != 5 begin return 3; end
    if abs(0 - 4) != 0 - 4 begin return 4; end
    if sqrt(4.0) != 5.0 begin return 5; end
    if free(0) + free(3) != 6 begin return 6; end
    return 0;
end
"#;

/// B18: a call through a function value, narrow and BOOL in both directions.
const FUNCTION_VALUES: &str = r#"enum E begin A; B; end
struct S begin n: I64; t: STR[8]; end
function wide(x: I8, y: U16, b: BOOL) -> I64 begin
    if b begin return (x as I64) * 100000 + (y as I64); end
    return 0;
end
function narrow(x: I64) -> I8 begin return x as I8; end
function odd(x: U8) -> BOOL begin return x % 2u8 == 1u8; end
function other(e: E) -> E begin if e == E::A begin return E::B; end return E::A; end
function make(n: I64) -> S begin return S(n, "abc"); end
function half(x: F32) -> F32 begin return x / (2.0 as F32); end
function call(f: FN(I8, U16, BOOL) -> I64, b: BOOL) -> I64 begin
    return f((0 - 1) as I8, 65535u16, b);
end
function main() -> I64 begin
    if call(wide, true) != 0 - 34465 begin return 1; end
    if call(wide, false) != 0 begin return 2; end
    let n: FN(I64) -> I8 = narrow;
    if n(511) as I64 != 0 - 1 begin return 3; end
    let o: FN(U8) -> BOOL = odd;
    if o(254u8) begin return 4; end
    if o(255u8) == false begin return 5; end
    let e: FN(E) -> E = other;
    if e(E::A) != E::B begin return 6; end
    let m: FN(I64) -> S = make;
    let s: S = m(7);
    if s.t != "abc" begin return 7; end
    if s.n != 7 begin return 8; end
    let h: FN(F32) -> F32 = half;
    if h(3.0 as F32) != 1.5 as F32 begin return 9; end
    return 0;
end
"#;

/// A16 and B19: a text literal is only read, by views and by print; the buffer
/// of a printed view (4096 bytes, 5000 times) is given back in each round.
const TEXTS: &str = r#"function first(t: STR[]) -> I64 begin return text_byte_at(t, 0); end
function longer(t: STR[], u: STR[]) -> I64 begin
    let c: STR[16] = "";
    text_copy(c, t);
    text_append(c, u);
    return text_len(c);
end
function show(t: STR[]) -> I64 begin
    for i in 0..<5000 begin print t; end
    return text_len(t);
end
function main() -> I64 begin
    for i in 0..<3 begin
        if first("literal") != 108 begin return 1; end
        if longer("literal", "literal") != 14 begin return 2; end
    end
    let big: STR[4096] = "";
    for i in 0..<4096 begin text_push_byte(big, 97); end
    if show(big) != 4096 begin return 3; end
    return 0;
end
"#;

/// Programs that must end with exit code 70 and this record on standard error.
const FAILURES: [(&str, &str, &str); 12] = [
    ("1001", "function f(a: [I64; 3], i: I64) -> I64 begin return a[i]; end", "let a: [I64; 3] = [1, 2, 3]; print f(a, 3);"),
    ("1001", "function f(v: []I64, i: I64) -> I64 begin return v[i]; end", "let a: [I64; 3] = [1, 2, 3]; print f(a[3..<3], 0);"),
    ("1001", "function f(v: []I64, x: I64, y: I64) -> I64 begin return g(v[x..<y]); end function g(v: []I64) -> I64 begin return 0; end", "let a: [I64; 3] = [1, 2, 3]; print f(a, 0, 4);"),
    ("1001", "function f(v: []I64, x: I64, y: I64) -> I64 begin return g(v[x..<y]); end function g(v: []I64) -> I64 begin return 0; end", "let a: [I64; 3] = [1, 2, 3]; print f(a, 2, 1);"),
    ("1001", "function f(v: []I64, x: I64, y: I64) -> I64 begin return g(v[x..<y]); end function g(v: []I64) -> I64 begin return 0; end", "let a: [I64; 3] = [1, 2, 3]; print f(a, 0 - 1, 1);"),
    ("1002", "function f(t: STR[]) -> I64 begin let c: STR[2] = \"\"; text_copy(c, t); return 0; end", "print f(\"abc\");"),
    ("1003", "function f(t: STR[], i: I64) -> I64 begin return text_byte_at(t, i); end", "print f(\"abc\", 3);"),
    ("1004", "function f(t: STR[], y: I64) -> I64 begin return g(t[0..<y]); end function g(t: STR[]) -> I64 begin return 0; end", "print f(\"€\", 1);"),
    ("1005", "function f(b: I64) -> I64 begin let c: STR[2] = \"\"; text_push_byte(c, b); return 0; end", "print f(200);"),
    ("1006", "function f(a: I64) -> I64 begin return 7 / a; end", "print f(0);"),
    ("1006", "function f(a: U8) -> U8 begin return 7u8 % a; end", "print f(0u8);"),
    ("1007", "function f(a: I64) -> I64 begin return 7 << a; end", "print f(0 - 1);"),
];

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_limits_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn succeed(command: &mut Command) -> Output {
    let output = command.output().expect("start command");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {error}");
    output
}

/// Compile with `arguments`; returns the IR.
fn compile(dir: &Path, source: &str, arguments: &[&str]) -> String {
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    succeed(
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "p.ldx", "-o", "p", "--emit-ir"])
            .args(arguments)
            .current_dir(dir),
    );
    std::fs::read_to_string(dir.join("p.ll")).expect("read IR")
}

/// Run the program as built and after `default<O2>`; both must be equal.
fn run_both(dir: &Path, name: &str) -> Output {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    succeed(
        Command::new(PathBuf::from(prefix).join("bin/clang"))
            .args(["-w", "-O2", "p.ll", "-o", "o"])
            .current_dir(dir),
    );
    let run = |program: &str| {
        let mut command = Command::new(dir.join(program));
        let output = command.current_dir(dir).output();
        output.expect("run program")
    };
    let (built, optimized) = (run("p"), run("o"));
    assert!(built == optimized, "{name}: O2 changes the result");
    built
}

fn holds(name: &str, source: &str) -> (String, Output) {
    let dir = folder(name);
    let ir = compile(&dir, source, &[]);
    let output = run_both(&dir, name);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(0), "{name}: failed condition");
    (ir, output)
}

/// The attribute text of each function that `keyword` declares or defines.
fn attributes<'a>(ir: &'a str, keyword: &str) -> Vec<(&'a str, &'a str)> {
    let group = |line: &str| {
        let number = line.rsplit_once('#')?.1.split(' ').next()?;
        let start = format!("attributes #{number} = ");
        ir.lines().find_map(|line| line.strip_prefix(&start))
    };
    ir.lines()
        .filter(|line| line.starts_with(keyword))
        .map(|line| {
            let name = line.split_once('@').expect("a name").1;
            let name = name.split('(').next().expect("a name");
            (name, group(line).unwrap_or(""))
        })
        .collect()
}

#[test]
fn arithmetic_at_the_limits() {
    holds("arithmetic", ARITHMETIC);
}

#[test]
fn empty_parts_and_self_assignment() {
    holds("places", PLACES);
}

#[test]
fn own_functions_are_never_library_functions() {
    let (ir, _) = holds("library", LIBRARY_NAMES);
    for name in ["memcpy", "memset", "strlen", "abs", "sqrt", "free"] {
        let found = attributes(&ir, "define ");
        let found = found.iter().find(|(own, _)| own.contains(name));
        let (_, attributes) = found.expect(name);
        assert!(attributes.contains("nobuiltin"), "{name}: {attributes}");
    }
}

#[test]
fn a_call_through_a_function_value_keeps_its_types() {
    holds("values", FUNCTION_VALUES);
}

#[test]
fn text_literals_are_read_only_and_print_gives_its_buffer_back() {
    let (ir, output) = holds("texts", TEXTS);
    assert_eq!(output.stdout.len(), 4097 * 5000);
    assert!(ir.contains("stacksave") && ir.contains("stackrestore"));
    // A store through the address of a constant would be undefined behaviour.
    for line in ir.lines().filter(|line| line.contains("store ")) {
        assert!(!line.contains(", ptr @"), "{line}");
    }
}

/// A8, A9, A12, A17 and A19: the record and the exit code are the same after O2,
/// so the exit really ends the program and its assembly block keeps its memory.
#[test]
fn every_runtime_failure_ends_the_program() {
    let dir = folder("failures");
    for (code, items, body) in FAILURES {
        let source =
            format!("{items}\nfunction main() -> I64 begin\n{body}\nprint 1;\nreturn 0;\nend\n");
        let ir = compile(&dir, &source, &[]);
        let output = run_both(&dir, items);
        assert_eq!(output.status.code(), Some(70), "{body}");
        assert_eq!(output.stdout, b"", "{body}: it went on");
        let record = format!("logicodex-rt:{code}\n");
        assert_eq!(String::from_utf8_lossy(&output.stderr), record, "{body}");
        for (name, attributes) in attributes(&ir, "define internal") {
            let failure = name.starts_with("__logicodex_");
            assert_eq!(attributes.contains("noreturn"), failure, "{name}");
        }
        for (name, attributes) in attributes(&ir, "declare ") {
            let ours = name.starts_with("logicodex_");
            assert!(!ours || !attributes.contains("no"), "{name}: {attributes}");
        }
        for line in ir.lines().filter(|line| line.contains("_record")) {
            assert!(!line.contains("store "), "{line}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A19a: system calls with three and four arguments. The kernel writes to memory
/// that LLVM sees only as an address, so the text must be read after the call.
#[test]
fn system_calls_keep_their_memory_after_o2() {
    let dir = folder("calls");
    let source = "function code(r: Result<I64, IoError>) -> I64 begin
    match r begin
        Ok(n) => begin return n; end,
        Err(e) => begin return 100; end
    end
end
function main() -> I64 begin
    let path: STR[16] = \"data/f\";
    let b: STR[16] = \"old old\";
    if code(file_write_text(path, \"abcdef\")) != 6 begin return 1; end
    if code(file_read_text(path, b)) != 6 begin return 2; end
    if b != \"abcdef\" begin return 3; end
    if code(file_read_at(path, 4, b)) != 2 begin return 4; end
    if b != \"ef\" begin return 5; end
    if code(file_read_text(\"data/none\", b)) != 100 begin return 6; end
    return 0;
end
";
    std::fs::create_dir_all(dir.join("data")).expect("create data folder");
    let grants = ["--grant", "storage.read", "--grant", "storage.write"];
    compile(&dir, source, &grants);
    let output = run_both(&dir, "calls");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(0), "failed condition");
}

/// A7: the words of an actor are as many as its arguments, also none.
/// A15: the zero constant is only a copy source. A18a: no volatile instruction.
#[test]
fn constants_and_actor_words_in_the_ir() {
    let dir = folder("ir");
    let actors = "actor none() begin yield(); end
actor one(ch: Channel<Sender, Receiver, I64>) begin ch.send(3); end
let ch: Channel<Sender, Receiver, I64> = Channel::baru(1);
spawn none();
spawn one(ch);
print ch.recv();
join one;
join none;
";
    let ir = compile(&dir, actors, &["--profile", "actor"]);
    let output = Command::new(dir.join("p")).output().expect("run program");
    assert_eq!(output.stdout, b"3\n");
    assert!(ir.contains("_running = internal global i64 0"), "{ir}");
    let tagged = "struct S begin n: I64; t: STR[9]; end
function some(n: I64) -> Option<S> begin
    if n == 0 begin return None; end
    return Some(S(n, \"abc\"));
end
function main() -> I64 begin
    let a: Option<S> = some(0);
    let b: Option<S> = some(4);
    match b begin
        Some(s) => begin return s.n - 4; end,
        None => begin return 1; end
    end
end
";
    let ir = compile(&dir, tagged, &[]);
    let _ = std::fs::remove_dir_all(&dir);
    let uses: Vec<_> = ir
        .lines()
        .filter(|line| line.contains("@tagged_zero") && !line.starts_with('@'))
        .collect();
    assert!(!uses.is_empty(), "the constant is not used: {ir}");
    for line in uses {
        let read = line.contains(" load ") || line.contains(" getelementptr ");
        let source = line.contains("call void @__ldx_copy_") && line.contains(", ptr @tagged_zero");
        assert!(read || source, "{line}");
    }
    assert!(!ir.contains(" volatile "), "{ir}");
}
