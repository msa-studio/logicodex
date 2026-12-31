//! LEX-HF-11: a compiled program must not ask the system for an executable stack.
#![cfg(target_os = "linux")]

use std::process::Command;

const PT_GNU_STACK: u32 = 0x6474_e551;
const PF_X: u32 = 1;

/// The flags of the ELF64 little-endian `PT_GNU_STACK` program header.
fn stack_flags(elf: &[u8]) -> Option<u32> {
    let number = |at: usize, size: usize| {
        elf[at..at + size]
            .iter()
            .rev()
            .fold(0usize, |value, &byte| (value << 8) | usize::from(byte))
    };
    assert_eq!(&elf[..6], b"\x7fELF\x02\x01", "ELF64 little-endian");
    let (table, size, count) = (number(32, 8), number(54, 2), number(56, 2));
    (0..count)
        .map(|index| table + index * size)
        .find(|&header| number(header, 4) as u32 == PT_GNU_STACK)
        .map(|header| number(header + 4, 4) as u32)
}

fn check(name: &str, profile: &[&str]) {
    let dir = std::env::temp_dir().join(format!("ldx_hf11_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    let source = dir.join("main.ldx");
    let program = dir.join("program");
    std::fs::write(&source, "print 42;\n").expect("write source");
    let compiled = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(&source)
        .arg("-o")
        .arg(&program)
        .args(profile)
        .output()
        .expect("run compiler");
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(compiled.status.success(), "{stderr}");
    assert!(!stderr.contains("GNU-stack"), "{stderr}");

    let elf = std::fs::read(&program).expect("read program");
    let flags = stack_flags(&elf).expect("the program has a PT_GNU_STACK header");
    assert_eq!(flags & PF_X, 0, "{name}: executable stack, flags {flags}");
    let ran = Command::new(&program).output().expect("run program");
    assert_eq!(ran.stdout, b"42\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_program_has_no_executable_stack() {
    check("std", &[]);
}

#[test]
fn an_actor_profile_program_has_no_executable_stack() {
    check("actor", &["--profile", "actor"]);
}
