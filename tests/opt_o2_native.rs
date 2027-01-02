//! OPT-1 card O2: a native build runs `default<O2>`, and nothing but the speed of
//! the program may change. Each program is built with and without the passes.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Row B21: fields of mixed widths, in structs, payloads, arrays and results.
const LAYOUTS: &str = r#"struct M begin a: I32; b: I64; c: U8; d: I64; e: I16; end
enum G begin One(U8, M); Two(M, I64); Nothing; end
struct H begin t: U8; m: [M; 2]; o: Option<M>; end
function mk(n: I64) -> M begin return M(n as I32, n * 2, 3u8, n * 4, 5i16); end
function sum(m: M) -> I64 begin
    return (m.a as I64) + m.b * 10 + (m.c as I64) * 100 + m.d * 1000 + (m.e as I64) * 7;
end
function pick(n: I64) -> G begin
    if n % 3 == 0 begin return G::One(9u8, mk(n)); end
    if n % 3 == 1 begin return G::Two(mk(n), n); end
    return G::Nothing;
end
function read(g: G) -> I64 begin
    match g begin
        G::One(u, m) => begin return sum(m) + (u as I64); end,
        G::Two(m, k) => begin return sum(m) * 3 + k; end,
        G::Nothing => begin return 1; end
    end
end
function deep(n: I64) -> H begin
    if n == 0 begin
        let a: [M; 2] = [mk(1), mk(2)];
        let o: Option<M> = Some(mk(3));
        let h: H = H(4u8, a, o);
        return h;
    end
    let h: H = deep(n - 1);
    h.m[n % 2].d += n;
    return h;
end
function main() -> I64 begin
    let s: I64 = 0;
    for i in 0..30 begin s += read(pick(i)); end
    print s;
    let h: H = deep(9);
    print sum(h.m[0]);
    print sum(h.m[1]);
    match h.o begin
        Some(m) => begin print sum(m); end,
        None => begin print 0; end
    end
    return 0;
end
"#;

/// LLVM turns the copies and the fills of this program into calls of `memcpy`
/// and `memset`. The functions with these names count more than once, so they are
/// not inlined, and they print a line when they are called by mistake.
const HELPERS: &str = r#"struct S begin a: [I64; 200]; end
function memcpy(a: I64, b: I64, c: I64) -> I64 begin
    if c > 50 begin print 999; return b; end
    return memcpy(a, b, c + 1) + a;
end
function memmove(a: I64, b: I64, c: I64) -> I64 begin
    if c > 50 begin print 777; return b; end
    return memmove(a, b, c + 2) + a;
end
function memset(a: I64, b: I64, c: I64) -> I64 begin
    if c > 50 begin print 888; return b; end
    return memset(a, b, c * 2) * a + memset(b, a, c * 2 + 1);
end
function f(s: S, n: I64) -> S begin
    if n == 0 begin return s; end
    let t: S = s;
    t.a[n] += 1;
    return f(t, n - 1);
end
function g(n: I64) -> I64 begin
    let z: [I64; 500] = [0; 500];
    if n > 0 begin z[n] = g(n - 1); end
    return z[n] + z[n + 1] + 1;
end
function main() -> I64 begin
    let n: I64 = 7;
    let a: [I64; 200] = [n; 200];
    let s: S = S(a);
    let t: S = f(s, 5);
    print t.a[3] + t.a[199];
    print g(6);
    print memcpy(g(1), n, g(2));
    print memmove(g(1), n, g(2));
    print memset(n, n, g(2));
    return 0;
end
"#;

/// Several actors, full and empty channels, and `sleep`.
const ACTORS: &str = r#"actor make(ch: Channel<Sender, Receiver, I64>, from: I64, yes: Bool) begin
    for i in 0..50 begin ch.send(from + i); end
    sleep(5);
    if yes begin ch.send(1000); end
end
actor relay(a: Channel<Sender, Receiver, I64>, b: Channel<Sender, Receiver, I64>) begin
    for i in 0..51 begin
        let v: I64 = a.recv();
        b.send(v * 2);
    end
end
let a: Channel<Sender, Receiver, I64> = Channel::baru(3);
let b: Channel<Sender, Receiver, I64> = Channel::baru(1);
spawn relay(a, b);
spawn make(a, 1, true);
let sum: I64 = 0;
for i in 0..51 begin sum += b.recv(); end
join make;
join relay;
print sum;
"#;

/// Files, standard output, and text that the kernel wrote.
const FILES: &str = r#"function code(r: Result<I64, IoError>) -> I64 begin
    match r begin
        Ok(n) => begin return n; end,
        Err(e) => begin return 100; end
    end
end
let path: STR[16] = "f.txt";
let b: STR[16] = "old old";
print code(file_write_text(path, "abc€ef"));
print code(file_read_text(path, b));
print b;
print code(file_read_at(path, 6, b));
print b;
print code(file_read_text("none", b));
print code(stdout_write("end"));
"#;

/// One program for each runtime failure.
const FAILURES: [(&str, &str, &str); 8] = [
    ("1001", "std", "function f(a: [I64; 3], i: I64) -> I64 begin return a[i]; end\nlet a: [I64; 3] = [1, 2, 3];\nprint f(a, 3);\n"),
    ("1002", "std", "function f(t: STR[]) -> I64 begin let c: STR[2] = \"\"; text_copy(c, t); return 0; end\nprint f(\"abc\");\n"),
    ("1003", "std", "function f(t: STR[], i: I64) -> I64 begin return text_byte_at(t, i); end\nprint f(\"abc\", 3);\n"),
    ("1004", "std", "function g(t: STR[]) -> I64 begin return 0; end\nfunction f(t: STR[], y: I64) -> I64 begin return g(t[0..y]); end\nprint f(\"€\", 1);\n"),
    ("1005", "std", "function f(b: I64) -> I64 begin let c: STR[2] = \"\"; text_push_byte(c, b); return 0; end\nprint f(200);\n"),
    ("1006", "std", "function f(a: I64) -> I64 begin return 7 / a; end\nprint f(0);\n"),
    ("1007", "std", "function f(a: I64) -> I64 begin return 7 << a; end\nprint f(0 - 1);\n"),
    ("1008", "actor", "let ch: Channel<Sender, Receiver, I64> = Channel::baru(0 - 1);\nch.send(1);\nprint 1;\n"),
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o2_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn compile(source: &Path, output: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", root().join("lib"))
        .arg("compile")
        .arg(source)
        .arg("-o")
        .arg(output)
        .args(arguments)
        .output()
        .expect("start compiler")
}

fn build(source: &Path, output: &Path, arguments: &[&str]) {
    let result = compile(source, output, arguments);
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{source:?} {arguments:?}: {error}");
}

/// Run in a new folder of its own, without input, for ten seconds at most.
fn run(program: &Path) -> Output {
    let dir = program.with_extension("run");
    std::fs::create_dir_all(&dir).expect("create run folder");
    Command::new("timeout")
        .arg("10")
        .arg(program)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run program")
}

/// Build `source` both ways and run both; they must be equal.
fn equal(dir: &Path, name: &str, source: &str, arguments: &[&str]) -> Output {
    let file = dir.join("p.ldx");
    std::fs::write(&file, source).expect("write source");
    let (optimized, plain) = (dir.join("optimized"), dir.join("plain"));
    build(&file, &optimized, arguments);
    build(&file, &plain, &[arguments, &["--no-optimize"]].concat());
    let (optimized, plain) = (run(&optimized), run(&plain));
    assert!(optimized == plain, "{name}: {optimized:?}\n{plain:?}");
    optimized
}

/// Every source file below `dir`, sorted.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read folder")
        .map(|entry| entry.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|end| end == "ldx") {
            found.push(path);
        }
    }
}

/// One program of the repository: false if it is no native program.
fn repository_program(source: &Path, dir: &Path) -> bool {
    let grants = [
        "--emit-ir",
        "--grant",
        "storage.read",
        "--grant",
        "storage.write",
    ];
    let (optimized, plain) = (dir.join("optimized"), dir.join("plain"));
    let first = compile(source, &optimized, &grants);
    let second = compile(source, &plain, &[&grants[..], &["--no-optimize"]].concat());
    assert_eq!(first.status, second.status, "{source:?}: compile");
    if !first.status.success() {
        return false;
    }
    let ir = |program: &Path| std::fs::read(program.with_extension("ll")).expect("read IR");
    assert!(
        ir(&optimized) == ir(&plain),
        "{source:?}: --emit-ir differs"
    );
    let (optimized, plain) = (run(&optimized), run(&plain));
    assert!(optimized == plain, "{source:?}: {optimized:?}\n{plain:?}");
    true
}

#[test]
fn repository_programs_keep_their_result_and_their_ir() {
    let mut all = Vec::new();
    for dir in ["examples", "tools/ldx", "tests"] {
        sources(&root().join(dir), &mut all);
    }
    let (next, built) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let dir = folder("repository");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(source) = all.get(index) else { break };
                let dir = dir.join(index.to_string());
                std::fs::create_dir_all(&dir).expect("create folder");
                if repository_program(source, &dir) {
                    built.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
    let built = built.into_inner();
    assert!(built >= 45, "only {built} programs of {}", all.len());
}

#[test]
fn mixed_widths_keep_their_places() {
    let dir = folder("layouts");
    let output = equal(&dir, "layouts", LAYOUTS, &[]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        output.stdout.iter().filter(|byte| **byte == b'\n').count(),
        4
    );
}

/// The reviewer found no program that fails without the target facts, so their
/// place is read from the source: before the passes, on the same module.
#[test]
fn the_passes_run_after_the_target_facts() {
    let source = std::fs::read_to_string(root().join("src/codegen.rs")).expect("read source");
    let facts = source.find("set_module_target_facts(&clone, &target_machine);");
    let passes = source.find(".run_passes(\"default<O2>\"");
    assert!(facts.expect("target facts") < passes.expect("passes"));
}

#[test]
fn a_call_that_llvm_adds_reaches_the_c_function() {
    let dir = folder("helpers");
    let expected = equal(&dir, "linked", HELPERS, &[]);
    assert_eq!(expected.status.code(), Some(0), "{expected:?}");
    // The test is blind if LLVM adds no call.
    let nm = Command::new("nm")
        .arg("-u")
        .arg(dir.join("optimized"))
        .output();
    let symbols = String::from_utf8_lossy(&nm.expect("start nm").stdout).into_owned();
    assert!(
        symbols.contains(" memcpy") && symbols.contains(" memset"),
        "{symbols}"
    );
    // An object keeps its names, and is then linked by someone else.
    let object = dir.join("object.o");
    build(&dir.join("p.ldx"), &object, &["--object-only"]);
    std::fs::write(dir.join("rt.s"), logicodex::os::runtime_assembly()).expect("write runtime");
    let linked = Command::new("cc")
        .args(["object.o", "rt.s", "-o", "object"])
        .current_dir(&dir)
        .output()
        .expect("start linker");
    assert!(linked.status.success(), "{linked:?}");
    let output = run(&dir.join("object"));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output == expected, "{output:?}\n{expected:?}");
}

#[test]
fn actors_and_files_are_the_same() {
    let dir = folder("effects");
    let actors = equal(&dir, "actors", ACTORS, &["--profile", "actor"]);
    let grants = [
        "--grant",
        "storage.read",
        "--grant",
        "storage.write",
        "--grant",
        "console",
    ];
    let files = equal(&dir, "files", FILES, &grants);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(String::from_utf8_lossy(&actors.stdout), "4550\n");
    let expected = "8\n8\nabc€ef\n2\nef\n100\nend3\n";
    assert_eq!(String::from_utf8_lossy(&files.stdout), expected);
}

/// The passes add nothing that depends on the folder or on the run.
#[test]
fn two_builds_in_different_folders_are_identical() {
    let build_in = |name: &str| {
        let dir = folder(name);
        let source = dir.join("p.ldx");
        std::fs::write(&source, HELPERS.replace("memcpy", "copy")).expect("write source");
        build(&source, &dir.join("p"), &[]);
        let bytes = std::fs::read(dir.join("p")).expect("read program");
        let _ = std::fs::remove_dir_all(&dir);
        bytes
    };
    assert!(build_in("first") == build_in("second_and_longer"));
}

/// Without such a name, an object is optimized like a program.
#[test]
fn an_object_is_optimized_too() {
    let dir = folder("object");
    let source = dir.join("p.ldx");
    let text = HELPERS
        .replace("function mem", "function own_mem")
        .replace(" mem", " own_mem");
    std::fs::write(&source, text).expect("write source");
    let (optimized, plain) = (dir.join("optimized.o"), dir.join("plain.o"));
    build(&source, &optimized, &["--object-only"]);
    build(&source, &plain, &["--object-only", "--no-optimize"]);
    let read = |file: &Path| std::fs::read(file).expect("read object");
    let different = read(&optimized) != read(&plain);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(different, "the passes did not run");
}

#[test]
fn runtime_failures_are_the_same() {
    let dir = folder("failures");
    for (code, profile, source) in FAILURES {
        let output = equal(&dir, code, source, &["--profile", profile]);
        assert_eq!(output.status.code(), Some(70), "{code}: {output:?}");
        assert_eq!(output.stdout, b"", "{code}: it went on");
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(error.contains(&format!("logicodex-rt:{code}\n")), "{error}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_endless_loop_without_an_effect_stays() {
    let dir = folder("loop");
    let source = "function main() -> I64 begin
    let x: I64 = 1;
    while x == 1 begin
    end
    return 5;
end
";
    let file = dir.join("p.ldx");
    std::fs::write(&file, source).expect("write source");
    build(&file, &dir.join("p"), &[]);
    let status = Command::new("timeout").arg("1").arg(dir.join("p")).status();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(status.expect("run program").code(), Some(124));
}

#[test]
fn freestanding_and_wasm_objects_do_not_change() {
    let dir = folder("targets");
    let source = dir.join("p.ldx");
    // There is no `print`, and wasm has no failure for an index that is not fixed.
    let text = LAYOUTS
        .replace("print 0;", "s = 0;")
        .replace("print ", "s += ")
        .replace("h.m[n % 2]", "h.m[1]");
    std::fs::write(&source, text).expect("write source");
    for target in ["freestanding", "wasm"] {
        let arguments = ["--target", target, "--object-only"];
        let (first, second) = (dir.join("first.o"), dir.join("second.o"));
        build(&source, &first, &arguments);
        build(
            &source,
            &second,
            &[&arguments[..], &["--no-optimize"]].concat(),
        );
        let read = |file: &Path| std::fs::read(file).expect("read object");
        assert!(
            read(&first) == read(&second),
            "{target}: the object changed"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
