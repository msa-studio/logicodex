//! F-09 (`OD-F09-01`): a full stack ends the program with error 1009 and exit
//! code 70, in the main program and in an actor, for small and for large frames.
//! Any other memory fault still ends with signal 11.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use logicodex::codegen::runtime_emergency_record;
use logicodex::span::DiagnosticCode;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

fn build(source: &str, optimize: bool) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_f09_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.current_dir(&dir);
    command.args(["compile", "main.ldx", "--profile", "actor", "-o", "program"]);
    if !optimize {
        command.arg("--no-optimize");
    }
    let output = command.output().expect("run compiler");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{source}\n{stderr}");
    dir.join("program")
}

fn run(source: &str, optimize: bool) -> Output {
    Command::new(build(source, optimize))
        .output()
        .expect("run program")
}

/// `down` reads its frame after the call, so it cannot become a loop.
fn down(elements: usize) -> String {
    format!(
        "function down(n: I64, last: I64) -> I64 begin
    let a: [I64; {elements}] = [n; {elements}];
    if n == last begin return n; end
    a[n % {elements}] = down(n + 1, last);
    return a[n % {elements}];
end
"
    )
}

fn in_main(elements: usize, last: i64) -> String {
    format!("{}print 1;\nprint down(0, {last});\n", down(elements))
}

fn in_actor(elements: usize, last: i64) -> String {
    format!(
        "{}actor w() begin print 1; print down(0, {last}); end
spawn w();
join w;
print 2;
",
        down(elements)
    )
}

fn stops_with_1009(source: &str) {
    let record = runtime_emergency_record(DiagnosticCode::StackExhausted);
    assert_eq!(record, "logicodex-rt:1009\n");
    for optimize in [true, false] {
        let ran = run(source, optimize);
        assert_eq!(ran.status.code(), Some(70), "{source}\n{ran:?}");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), record, "{source}");
        // Output that was written before stays visible.
        assert_eq!(String::from_utf8_lossy(&ran.stdout), "1\n", "{source}");
    }
}

#[test]
fn a_small_frame_fills_the_stack_of_the_main_program() {
    stops_with_1009(&in_main(8, -1));
}

#[test]
fn a_frame_of_many_pages_fills_the_stack_of_the_main_program() {
    stops_with_1009(&in_main(400_000, -1));
}

#[test]
fn a_small_frame_fills_the_stack_of_an_actor() {
    stops_with_1009(&in_actor(8, -1));
}

#[test]
fn a_frame_of_many_pages_fills_the_stack_of_an_actor() {
    stops_with_1009(&in_actor(400_000, -1));
}

/// The first write of this function is far from the stack pointer. Without the
/// check of each page in order, the unoptimized program ends with signal 11.
#[test]
fn a_frame_that_is_not_used_from_its_end_is_reported_too() {
    let each = |line: fn(usize) -> String| (0..8).rev().map(line).collect::<String>();
    let function = format!(
        "function down(n: I64) -> I64 begin
{}{}    let r: I64 = down(n + 1);
{}    return r + text_len(t0);
end
",
        each(|i| format!("    let t{}: STR[4096] = \"x\";\n", 7 - i)),
        each(|i| format!("    text_push_byte(t{i}, 65);\n")),
        each(|i| format!("    text_append_i64(t{i}, r);\n")),
    );
    stops_with_1009(&format!("{function}print 1;\nprint down(0);\n"));
    stops_with_1009(&format!(
        "{function}actor w() begin print 1; print down(0); end\nspawn w();\njoin w;\n"
    ));
}

#[test]
fn deep_and_large_calls_that_fit_still_work() {
    for (elements, last) in [(8, 10_000), (100_000, 4), (512, 1_000)] {
        for optimize in [true, false] {
            let ran = run(&in_main(elements, last), optimize);
            assert!(ran.status.success(), "{elements}: {ran:?}");
            assert_eq!(ran.stdout, format!("1\n{last}\n").as_bytes());
            let ran = run(&in_actor(elements, last), optimize);
            assert!(ran.status.success(), "{elements}: {ran:?}");
            assert_eq!(ran.stdout, format!("1\n{last}\n2\n").as_bytes());
        }
    }
}

#[test]
fn another_memory_fault_is_not_called_a_full_stack() {
    let source = "print 1;
HARDWARE register: I64 = ADDRESS 4096;
HW_ZONE begin register = 5; end
print 2;
";
    for optimize in [true, false] {
        let ran = run(source, optimize);
        assert_eq!(ran.status.signal(), Some(11), "{ran:?}");
        assert_eq!(ran.stdout, b"1\n");
        assert!(ran.stderr.is_empty(), "{ran:?}");
    }
}

#[test]
fn a_signal_from_outside_still_ends_the_program() {
    let program = build("print 1;\nsleep(20000);\nprint 2;\n", true);
    let mut child = Command::new(program)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start program");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let sent = Command::new("bash")
        .args(["-c", &format!("kill -SEGV {}", child.id())])
        .status()
        .expect("send signal");
    assert!(sent.success());
    std::thread::sleep(std::time::Duration::from_millis(300));
    let ended = child.try_wait().expect("ask for the state");
    let _ = child.kill();
    let output = child.wait_with_output().expect("collect output");
    assert!(ended.is_some(), "the program ignored the signal");
    assert_eq!(output.status.signal(), Some(11), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}
