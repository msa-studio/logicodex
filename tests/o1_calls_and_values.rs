//! Card O1, rows B9 and B20.
//!
//! B9: each function of the runtime is declared in the IR with the type that it
//! really has. The C runtime is compiled, and the two types are compared.
//! B20: both values of a `select` and each incoming value of a `phi` are defined.
//! MemorySanitizer watches a program that reaches all of them but those of IO.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ACTORS: &str = r#"actor none() begin yield(); end
actor some(ch: Channel<Sender, Receiver, I64>, n: I64) begin
    sleep(1);
    ch.send(n);
end
let ch: Channel<Sender, Receiver, I64> = Channel::baru(1);
spawn none();
spawn some(ch, 5);
print ch.recv();
join some;
join none;
let u: U64 = 7 as U64;
print u;
"#;

/// Runtime functions in assembly: no compiler can read their types, so the
/// comment above each one is the other half.
const ASSEMBLY: [(&str, &str); 4] = [
    ("logicodex_print_i64", "void (i64)"),
    ("logicodex_print_u64", "void (i64)"),
    ("logicodex_sleep", "i64 (i64)"),
    ("logicodex_yield", "i64 ()"),
];

/// Every `select` and `phi` that `src/codegen` writes, except in `io.rs`.
const VALUES: &str = r#"struct R begin t: STR[8]; a: [I64; 12]; end
function side(n: I64) -> BOOL begin return n > 2; end
function divide(a: I64, b: I64) -> I64 begin return a / b * 100 + a % b; end
function left(a: I64, n: I64) -> I64 begin return a << n; end
function right(a: I64, n: I64) -> I64 begin return a >> n; end
function same(t: STR[], u: STR[]) -> BOOL begin return t == u; end
function least() -> I64 begin return 0 - 9223372036854775807 - 1; end
function main() -> I64 begin
    if side(1) && side(3) begin return 1; end
    if (side(3) || side(1)) == false begin return 2; end
    if divide(17, 5) != 302 begin return 3; end
    if divide(17, 0 - 1) != 0 - 1700 begin return 4; end
    if divide(least(), 0 - 1) != 0 begin return 5; end
    if left(1, 62) != 4611686018427387904 begin return 6; end
    if left(1, 64) != 0 begin return 7; end
    if right(0 - 8, 70) != 0 - 1 begin return 8; end
    let t: STR[40] = "a€";
    if text_scalar_count(t) != 2 begin return 9; end
    text_append_i64(t, least());
    if t != "a€-9223372036854775808" begin return 10; end
    text_copy(t, "");
    text_append_i64(t, 0);
    if t != "0" begin return 11; end
    let d: STR[8] = "x€y";
    if same(d[1..<4], "€") == false begin return 12; end
    if same(d[5..<5], "") == false begin return 13; end
    let f: [I64; 12] = [divide(3, 2); 12];
    let r: R = R(d, f);
    let c: R = r;
    if c.a[11] != 101 begin return 14; end
    if same(c.t, "x€y") == false begin return 15; end
    return 0;
end
"#;

/// A `phi` with a value that nobody wrote on one way.
const CONTROL: &str = "define i64 @pick(i64 %n) noinline sanitize_memory {
  %slot = alloca i64
  %first = icmp sgt i64 %n, 1
  br i1 %first, label %one, label %two
one:
  %unwritten = load i64, ptr %slot
  br label %end
two:
  br label %end
end:
  %value = phi i64 [ %unwritten, %one ], [ 0, %two ]
  %set = icmp eq i64 %value, 7
  br i1 %set, label %yes, label %no
yes:
  ret i64 1
no:
  ret i64 0
}
define i64 @main() sanitize_memory {
  %value = call i64 @pick(i64 2)
  ret i64 %value
}
";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_calls_{name}_{}", std::process::id()));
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
    succeed(
        Command::new(PathBuf::from(prefix).join("bin/clang"))
            .arg("-w")
            .args(arguments)
            .current_dir(dir),
    );
}

fn run(dir: &Path, program: &str) -> Output {
    Command::new(dir.join(program))
        .output()
        .expect("run program")
}

/// Compile to `p` and `p.ll`; returns the IR.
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

/// `name -> "result (arguments)"` of each `logicodex_` function, types only.
fn signatures(ir: &str, keyword: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in ir.lines().filter(|line| line.starts_with(keyword)) {
        let Some((before, after)) = line.split_once("@logicodex_") else {
            continue;
        };
        let (name, rest) = after.split_once('(').expect("arguments");
        let (arguments, _) = rest.split_once(')').expect("end of arguments");
        let types: Vec<_> = arguments
            .split(',')
            .filter_map(|argument| argument.split_whitespace().next())
            .collect();
        let result = before.split_whitespace().last().expect("result");
        let signature = format!("{result} ({})", types.join(", "));
        found.insert(format!("logicodex_{name}"), signature);
    }
    found
}

#[test]
fn every_runtime_function_has_its_declared_type() {
    let dir = folder("runtime");
    let declared = signatures(&compile(&dir, ACTORS, &["--profile", "actor"]), "declare");
    let output = run(&dir, "p");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"5\n7\n");
    let actors = concat!(env!("CARGO_MANIFEST_DIR"), "/src/runtime/runtime_actor.c");
    clang(&dir, &["-O0", "-S", "-emit-llvm", actors, "-o", "rt.ll"]);
    let runtime = std::fs::read_to_string(dir.join("rt.ll")).expect("read runtime IR");
    let mut defined = signatures(&runtime, "define");
    assert_eq!(defined.len(), 6, "{defined:?}");
    // The assembly and the C file are both complete, and nothing else is used.
    let assembly = logicodex::os::runtime_assembly();
    let labels: BTreeSet<_> = assembly
        .lines()
        .filter_map(|line| line.trim().strip_prefix(".global "))
        .filter(|name| name.starts_with("logicodex_"))
        .collect();
    assert_eq!(labels, ASSEMBLY.iter().map(|(name, _)| *name).collect());
    defined.extend(ASSEMBLY.map(|(name, ty)| (name.to_string(), ty.to_string())));
    assert_eq!(declared, defined);
    // The control: one wrong type is a difference.
    let wrong = signatures("declare i32 @logicodex_join(ptr)", "declare");
    assert_ne!(
        wrong.get("logicodex_join"),
        defined.get("logicodex_join"),
        "a wrong type is not seen"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The names that `src/codegen` gives to each `select` and `phi`.
fn written_names() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/codegen");
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(root).expect("read src/codegen") {
        let path = entry.expect("entry").path();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if !file.ends_with(".rs") || file == "tests.rs" || file == "io.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read source");
        for part in text.split(".build_").skip(1) {
            if part.starts_with("phi(") || part.starts_with("select(") {
                let call = part.split(')').next().unwrap_or_default();
                let call = if call.contains('"') {
                    call
                } else {
                    &part[..120.min(part.len())]
                };
                names.insert(call.split('"').nth(1).expect("a name").to_string());
            }
        }
    }
    names
}

#[test]
fn every_phi_and_select_has_defined_values() {
    let dir = folder("values");
    let ir = compile(&dir, VALUES, &[]);
    let mut names = written_names();
    // The printed IR is the one after the backend (row B16), which turns this
    // counter into an address. It is in the same loop as `i64_rest`.
    assert!(names.remove("i64_used"));
    assert!(names.len() >= 13, "{names:?}");
    for name in &names {
        let used = ir.contains(&format!("%{name} = ")) || ir.contains(&format!("%{name}."));
        let numbered = (1..400).any(|n| ir.contains(&format!("%{name}{n} = ")));
        assert!(used || numbered, "add `{name}` to the program of this test");
    }
    assert!(!ir.contains("undef") && !ir.contains("poison"), "{ir}");
    assert_eq!(run(&dir, "p").status.code(), Some(0), "failed condition");
    clang(&dir, &["-O2", "p.ll", "-o", "optimized"]);
    let optimized = run(&dir, "optimized").status.code();
    assert_eq!(optimized, Some(0), "failed condition after O2");
    let watched: Vec<_> = ir
        .lines()
        .map(|line| match line.rfind(')') {
            Some(end) if line.starts_with("define ") => {
                format!("{}) sanitize_memory{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_string(),
        })
        .collect();
    std::fs::write(dir.join("w.ll"), watched.join("\n")).expect("write IR");
    clang(&dir, &["-O0", "-fsanitize=memory", "w.ll", "-o", "watched"]);
    let output = run(&dir, "watched");
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(!report.contains("MemorySanitizer"), "{report}");
    assert_eq!(output.status.code(), Some(0), "failed condition");
    std::fs::write(dir.join("c.ll"), CONTROL).expect("write IR");
    clang(&dir, &["-O0", "-fsanitize=memory", "c.ll", "-o", "control"]);
    let report = run(&dir, "control").stderr;
    let report = String::from_utf8_lossy(&report);
    assert!(
        report.contains("use-of-uninitialized-value"),
        "blind: {report}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
