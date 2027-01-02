//! Card FS-1 (`OD-OPT2-01`): a freestanding object keeps nothing below its stack
//! pointer, needs no C library, returns 0 from a program without `return`, and
//! gives the same results with and without the LLVM passes. `make boot-e2e` boots
//! the same rules in QEMU.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_fs1_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn object(dir: &Path, source: &str, optimize: bool) -> PathBuf {
    let object = dir.join(if optimize { "fast.o" } else { "plain.o" });
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.current_dir(dir).args(["compile", "main.ldx"]);
    command.args(["--target", "freestanding", "--object-only", "--emit-ir"]);
    command.arg("-o").arg(&object);
    if !optimize {
        command.arg("--no-optimize");
    }
    let output = command.output().expect("run compiler");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{source}\n{stderr}");
    object
}

fn tool(name: &str, arguments: &[&str], file: &Path) -> String {
    let output = Command::new(name).args(arguments).arg(file).output();
    let output = output.unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(output.status.success(), "{name}: {output:?}");
    String::from_utf8(output.stdout).expect("text from tool")
}

/// Link the object with a small C program that reads 64 bits from `main`, as the
/// kernel in `freestanding/` does. The last line is the returned value.
fn run(object: &Path) -> String {
    let dir = object.parent().expect("folder");
    let caller = dir.join("caller.c");
    std::fs::write(
        &caller,
        "#include <stdio.h>
long program(void);
void logicodex_print_i64(long v) { printf(\"%ld\\n\", v); }
int main(void) { printf(\"returned %ld\\n\", program()); return 0; }
",
    )
    .expect("write caller");
    let renamed = object.with_extension("renamed.o");
    let copied = Command::new("objcopy")
        .arg("--redefine-sym=main=program")
        .args([object, &renamed])
        .status();
    assert!(copied.expect("run objcopy").success());
    let program = object.with_extension("run");
    let linked = Command::new("cc")
        .arg("-no-pie")
        .args([&caller, &renamed])
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run cc");
    assert!(linked.status.success(), "{linked:?}");
    let ran = Command::new(&program).output().expect("run program");
    assert!(ran.status.success(), "{ran:?}");
    String::from_utf8(ran.stdout).expect("text")
}

const KERNEL_TEST: &str = include_str!("../freestanding/tests/sse_and_return.ldx");

/// Leaf functions with locals: without the rule, they use the red zone.
const LEAVES: &str = "function larger(a: I64, b: I64) -> I64 begin
    if a > b begin return a; end
    return b;
end
function mixed(a: I64, b: I64, x: F64) -> I64 begin
    let list: [I64; 4] = [a, b, a + b, a * b];
    let sum: I64 = 0;
    for i in 0..<4 begin sum += list[i] * i; end
    if x > 1.5 begin return sum; end
    return 0 - sum;
end
print larger(17, 8);
print mixed(3, 4, 2.5);
";

/// Loops and copies that LLVM likes to replace with `memset` and `memcpy`.
const COPIES: &str = "struct Pair begin left: [I64; 200]; right: [I64; 200]; end
function make(n: I64) -> Pair begin
    let zeros: [I64; 200] = [0; 200];
    let all: [I64; 200] = [n; 200];
    for i in 0..<200 begin zeros[i] = all[i]; end
    return Pair(zeros, all);
end
function text(n: I64) -> I64 begin
    let first: STR[1000] = \"abcdefghijklmnopqrstuvwxyz\";
    let second: STR[1000] = \"\";
    for i in 0..<n begin text_append(second, first); end
    text_copy(first, second);
    if text_eq(first, second) begin return text_len(first); end
    return 0;
end
let pair: Pair = make(5);
let other: [I64; 200] = pair.left;
let bytes: [U8; 500] = [0u8; 500];
bytes[7] = 9u8;
print other[199] + pair.right[3] + bytes[7] as I64 + bytes[400] as I64;
print text(30);
";

const EXPECTED: [(&str, &str); 3] = [
    (KERNEL_TEST, "1\n0\n6240\nreturned 0\n"),
    (LEAVES, "17\n54\nreturned 0\n"),
    (COPIES, "19\n780\nreturned 0\n"),
];

#[test]
fn results_are_right_and_a_program_without_return_gives_0() {
    for (source, expected) in EXPECTED {
        for optimize in [true, false] {
            let dir = folder();
            let found = run(&object(&dir, source, optimize));
            assert_eq!(found, expected, "optimize: {optimize}\n{source}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn a_main_with_a_result_keeps_it() {
    for optimize in [true, false] {
        let dir = folder();
        let source = "function main() -> I64 begin print 1; return 42; end\n";
        assert_eq!(run(&object(&dir, source, optimize)), "1\nreturned 42\n");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn an_object_needs_only_the_print_function() {
    for (source, _) in EXPECTED {
        for optimize in [true, false] {
            let dir = folder();
            let names = tool("nm", &["-u"], &object(&dir, source, optimize));
            let names: Vec<&str> = names.split_whitespace().filter(|n| *n != "U").collect();
            assert_eq!(names, ["logicodex_print_i64"], "{source}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// An interrupt writes below the stack pointer of the code that it stops. (An
/// address with an index register can have a negative offset and lie above it.)
#[test]
fn nothing_is_kept_below_the_stack_pointer() {
    for (source, _) in EXPECTED {
        for optimize in [true, false] {
            let dir = folder();
            let code = tool("objdump", &["-d"], &object(&dir, source, optimize));
            assert!(optimize || code.contains("(%rsp)"), "no stack use:\n{code}");
            let below: Vec<&str> = code
                .lines()
                .filter(|line| {
                    line.match_indices("(%rsp)").any(|(at, _)| {
                        let start = line[..at].rfind([' ', ',', '\t']).map_or(0, |i| i + 1);
                        line[start..at].starts_with('-')
                    })
                })
                .collect();
            assert!(below.is_empty(), "optimize: {optimize}\n{below:#?}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn the_passes_run_and_the_printed_ir_does_not_show_them() {
    let dir = folder();
    let fast = object(&dir, COPIES, true);
    let fast_ir = std::fs::read(fast.with_extension("ll")).expect("read IR");
    let plain = object(&dir, COPIES, false);
    let plain_ir = std::fs::read(plain.with_extension("ll")).expect("read IR");
    assert!(fast_ir == plain_ir, "the printed IR changed");
    let read = |path: &Path| std::fs::read(path).expect("read object");
    assert!(read(&fast) != read(&plain), "the passes did not run");
    let _ = std::fs::remove_dir_all(dir);
}

/// Each write and read of a device stays, in order.
#[test]
fn device_accesses_stay() {
    let source = "HARDWARE device: U32 = ADDRESS 4096;
HW_ZONE begin
    device = 1; device = 2; device = 2; device = 3;
    let a: U32 = device;
    let b: U32 = device;
end
";
    for optimize in [true, false] {
        let dir = folder();
        let code = tool("objdump", &["-d"], &object(&dir, source, optimize));
        let access: Vec<&str> = code.lines().filter(|l| l.contains("0x1000")).collect();
        let written: Vec<&str> = access
            .iter()
            .filter_map(|line| line.split_once('$'))
            .map(|(_, rest)| rest.split(',').next().unwrap())
            .collect();
        assert_eq!(written, ["0x1", "0x2", "0x2", "0x3"], "{code}");
        assert_eq!(access.len(), 6, "{code}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
