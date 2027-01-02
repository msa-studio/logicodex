//! Card O1, row B10: compiled actors and their runtime have no data race. LLVM
//! assumes that there is none. ThreadSanitizer of the pinned Clang watches the
//! emitted IR together with the C runtime.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Actors start actors and create channels while `main` still starts others.
const NESTED: &str = r#"actor leaf(ch: Channel<Sender, Receiver, I64>, n: I64) begin
    ch.send(n);
end
actor inner(out: Channel<Sender, Receiver, I64>, n: I64) begin
    let ch: Channel<Sender, Receiver, I64> = Channel::baru(1);
    spawn leaf(ch, n);
    out.send(ch.recv());
    join leaf;
end
actor first() begin
    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);
    ch.send(1);
end
spawn first();
spawn first();
let out: Channel<Sender, Receiver, I64> = Channel::baru(1);
spawn inner(out, 4);
spawn inner(out, 5);
let sum: I64 = out.recv();
sum += out.recv();
join inner;
join first;
print sum;
"#;

/// A full and an empty channel, every kind of scalar argument, a name that runs
/// twice, and an actor that is not joined.
const RELAY: &str = r#"enum C begin A; B; end
function twice(n: I64) -> I64 begin return n * 2; end
actor make(ch: Channel<Sender, Receiver, I64>, from: I64, yes: Bool, c: C, u: U8) begin
    for i in 0..<50 begin
        ch.send(twice(from + i));
    end
    if yes begin ch.send(u as I64); end
end
actor relay(a: Channel<Sender, Receiver, I64>, b: Channel<Sender, Receiver, I64>) begin
    for i in 0..<51 begin
        let v: I64 = a.recv();
        b.send(v);
    end
end
actor tick() begin
    let x: I64 = 1;
    for i in 0..<100 begin x += i; end
end
let a: Channel<Sender, Receiver, I64> = Channel::baru(3);
let b: Channel<Sender, Receiver, I64> = Channel::baru(1);
spawn tick();
spawn tick();
join tick;
spawn tick();
spawn make(a, 1, true, C::B, 7 as U8);
spawn relay(a, b);
let sum: I64 = 0;
for i in 0..<51 begin sum += b.recv(); end
join make;
join relay;
print sum;
"#;

/// Two threads that write one global without a lock.
const CONTROL: &str = "@shared = internal global i64 0
declare i32 @pthread_create(ptr, ptr, ptr, ptr)
declare i32 @pthread_join(i64, ptr)
define ptr @add(ptr %unused) sanitize_thread {
  %old = load i64, ptr @shared
  %new = add i64 %old, 1
  store i64 %new, ptr @shared
  ret ptr null
}
define i64 @main() sanitize_thread {
  %one = alloca i64
  %two = alloca i64
  %a = call i32 @pthread_create(ptr %one, ptr null, ptr @add, ptr null)
  %b = call i32 @pthread_create(ptr %two, ptr null, ptr @add, ptr null)
  %x = load i64, ptr %one
  %y = load i64, ptr %two
  %c = call i32 @pthread_join(i64 %x, ptr null)
  %d = call i32 @pthread_join(i64 %y, ptr null)
  ret i64 0
}
";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_o1_threads_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn succeed(command: &mut Command) {
    let output = command.output().expect("start command");
    assert!(output.status.success(), "{command:?}: {output:?}");
}

/// Build `p.ll` and `sources` with ThreadSanitizer and run the program.
fn run_watched(dir: &Path, sources: &[&str]) -> Output {
    let prefix = std::env::var("LLVM_SYS_231_PREFIX").expect("LLVM_SYS_231_PREFIX is set");
    succeed(
        Command::new(PathBuf::from(prefix).join("bin/clang"))
            .args(["-w", "-O1", "-g", "-fsanitize=thread", "p.ll"])
            .args(sources)
            .args(["-lpthread", "-o", "watched"])
            .current_dir(dir),
    );
    Command::new(dir.join("watched"))
        .env_remove("TSAN_OPTIONS")
        .output()
        .expect("run program")
}

fn check(name: &str, source: &str, expected: &str) {
    let dir = folder(name);
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    succeed(
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "p.ldx", "--profile", "actor", "-o", "p"])
            .arg("--emit-ir")
            .current_dir(&dir),
    );
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let watched: Vec<_> = ir
        .lines()
        .map(|line| match line.rfind(')') {
            Some(end) if line.starts_with("define ") => {
                format!("{}) sanitize_thread{}", &line[..end], &line[end + 1..])
            }
            _ => line.to_string(),
        })
        .collect();
    std::fs::write(dir.join("p.ll"), watched.join("\n")).expect("write IR");
    std::fs::write(dir.join("rt.s"), logicodex::os::runtime_assembly()).expect("write runtime");
    let actors = concat!(env!("CARGO_MANIFEST_DIR"), "/src/runtime/runtime_actor.c");
    let output = run_watched(&dir, &["rt.s", actors]);
    let _ = std::fs::remove_dir_all(&dir);
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(!report.contains("ThreadSanitizer"), "{name}: {report}");
    assert_eq!(output.status.code(), Some(0), "{name}: {report}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{name}");
}

#[test]
fn actors_that_start_actors_have_no_race() {
    check("nested", NESTED, "9\n");
}

#[test]
fn channels_and_arguments_have_no_race() {
    check("relay", RELAY, "2557\n");
}

#[test]
fn the_control_is_reported() {
    let dir = folder("control");
    std::fs::write(dir.join("p.ll"), CONTROL).expect("write IR");
    let output = run_watched(&dir, &[]);
    let _ = std::fs::remove_dir_all(&dir);
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(report.contains("data race"), "no report: {report}");
}
