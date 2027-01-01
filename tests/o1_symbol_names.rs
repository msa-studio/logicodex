//! Card O1, row A13: a name that a program gives to its function never replaces a
//! function of the compiler, of the actor runtime or of the C library.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::process::{Command, Output};

fn run(source: &str, profile: &str) -> Output {
    let name = format!("ldx_o1_names_{}_{profile}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    std::fs::write(dir.join("p.ldx"), source).expect("write source");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "p.ldx", "-o", "p", "--profile", profile])
        .current_dir(&dir)
        .output()
        .expect("start compiler");
    let error = String::from_utf8_lossy(&compiled.stderr);
    assert!(compiled.status.success(), "{source}\n{error}");
    // A wrong function can run for ever.
    let output = Command::new("timeout")
        .args(["10", "./p"])
        .current_dir(&dir)
        .output()
        .expect("run program");
    let _ = std::fs::remove_dir_all(&dir);
    output
}

#[test]
fn a_runtime_failure_ends_the_program_whatever_its_functions_are_called() {
    for (name, code, body) in [
        ("__logicodex_index_oob", 1001, "return a[i];"),
        (
            "__logicodex_integer_divide_by_zero",
            1006,
            "return a[0] / (i - 9);",
        ),
        (
            "__logicodex_shift_count_negative",
            1007,
            "return 1 << (0 - i);",
        ),
    ] {
        let source = format!(
            "function {name}() -> I64 begin return 5; end
function f(i: I64) -> I64 begin
    let a: [I64; 2] = [1, 2];
    {body}
end
function main() -> I64 begin
    print {name}();
    print f(9);
    return 0;
end
"
        );
        let output = run(&source, "std");
        assert_eq!(output.status.code(), Some(70), "{name}: {output:?}");
        assert_eq!(output.stdout, b"5\n", "{name}");
        let record = format!("logicodex-rt:{code}\n");
        assert_eq!(String::from_utf8_lossy(&output.stderr), record, "{name}");
    }
}

#[test]
fn an_actor_program_runs_whatever_its_functions_are_called() {
    for name in [
        "__actor_one__ctx",
        "__actor_one__running",
        "logicodex_spawn",
        "logicodex_join",
        "malloc",
        "calloc",
        "free",
        "memcpy",
        "pthread_create",
        "pthread_mutex_lock",
        "getenv",
        "exit",
        "__libc_start_main",
        "_init",
    ] {
        let source = format!(
            "function {name}(n: I64) -> I64 begin return n + 1; end
actor one(ch: Channel<Sender, Receiver, I64>, n: I64) begin
    sleep(20);
    ch.send({name}(n));
end
let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);
spawn one(ch, 3);
spawn one(ch, 3);
join one;
print ch.recv() + ch.recv();
print {name}(6);
"
        );
        let output = run(&source, "actor");
        assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
        assert_eq!(output.stdout, b"8\n7\n", "{name}");
    }
}
