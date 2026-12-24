//! RED probes for the bounded LEX-BC Stage 1 P0-2 `const` / `TETAP` card.

use std::process::Command;

fn compile_and_run(source: &str, name: &str) -> (bool, String, String) {
    let dir = std::env::temp_dir().join(format!("ldx_p02_const_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project");
    let root = dir.join("main.ldx");
    std::fs::write(&root, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(&root)
        .output()
        .expect("spawn compiler");
    if !output.status.success() {
        return (
            false,
            String::new(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        );
    }
    let run = Command::new(root.with_extension(""))
        .output()
        .expect("spawn executable");
    (
        run.status.success(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

fn compile_module_and_run(
    main: &str,
    module: &str,
    module_source: &str,
    name: &str,
) -> (bool, String, String) {
    let dir = std::env::temp_dir().join(format!("ldx_p02_const_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp project");
    let root = dir.join("main.ldx");
    std::fs::write(&root, main).expect("write root source");
    std::fs::write(dir.join(module), module_source).expect("write module source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(&root)
        .output()
        .expect("spawn compiler");
    if !output.status.success() {
        return (
            false,
            String::new(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        );
    }
    let run = Command::new(root.with_extension(""))
        .output()
        .expect("spawn executable");
    (
        run.status.success(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    )
}

#[test]
fn const_arithmetic_and_tetap_work_but_lowercase_tetap_is_ordinary() {
    let (ok, stdout, stderr) =
        compile_and_run("const ANSWER: I64 = 6 * 7;\nPAPAR ANSWER;\n", "english");
    assert!(ok, "const program failed: {stderr:?}");
    assert_eq!(stdout.trim(), "42");
    let (ok, stdout, stderr) = compile_and_run(
        "TETAP JAWAPAN: I64 = 6 * 7;\nlet tetap: I64 = JAWAPAN / 7;\nPAPAR tetap;\n",
        "malay",
    );
    assert!(ok, "TETAP/lowercase tetap failed: {stderr:?}");
    assert_eq!(stdout.trim(), "6");
}

#[test]
fn const_references_use_before_declaration_and_unary_minus_are_folded() {
    let (ok, stdout, stderr) = compile_and_run(
        "const ANSWER: I64 = -(SIX * 7) + 84 / 2;\nconst SIX: I64 = 6;\nPAPAR ANSWER;\n",
        "references",
    );
    assert!(ok, "constant reference program failed: {stderr:?}");
    assert_eq!(stdout.trim(), "0");
}

#[test]
fn const_cycle_range_overflow_and_zero_divisor_are_rejected_with_spans() {
    for (source, name, needle) in [
        (
            "const A: I64 = B + 1;\nconst B: I64 = A + 1;\nPAPAR A;\n",
            "cycle",
            "cycle",
        ),
        ("const TOO_BIG: I8 = 128;\n", "range", "span: file 0:1:"),
        (
            "const BAD: I64 = 9223372036854775807 + 1;\n",
            "overflow",
            "span: file 0:1:",
        ),
        (
            "const BAD: I64 = 1 / 0;\n",
            "zero_divisor",
            "span: file 0:1:",
        ),
        (
            "const BAD: I64 = 1 % 0;\n",
            "zero_modulo",
            "span: file 0:1:",
        ),
    ] {
        let (ok, _, stderr) = compile_and_run(source, name);
        assert!(!ok, "invalid const unexpectedly compiled: {source:?}");
        assert!(stderr.to_lowercase().contains(needle), "{stderr:?}");
    }
}

#[test]
fn i64_minimum_is_accepted() {
    let (ok, stdout, stderr) = compile_and_run(
        "const MINIMUM: I64 = -9223372036854775808;\nPAPAR MINIMUM;\n",
        "i64_minimum",
    );
    assert!(ok, "I64 minimum failed: {stderr:?}");
    assert_eq!(stdout.trim(), "-9223372036854775808");
}

#[test]
fn reserved_duplicate_collision_calls_and_assignment_are_rejected() {
    for (source, name) in [
        ("const const: I64 = 1;\n", "reserved"),
        ("const N: I64 = 1;\nconst N: I64 = 2;\n", "duplicate"),
        (
            "function N() -> I64 begin return 1; end\nconst N: I64 = 1;\n",
            "callable_collision",
        ),
        (
            "struct N begin value: I64; end\nconst N: I64 = 1;\n",
            "type_collision",
        ),
        (
            "function value() -> I64 begin return 1; end\nconst BAD: I64 = value();\n",
            "call_rejected",
        ),
        ("const ANSWER: I64 = 42;\nANSWER = 7;\n", "assignment"),
    ] {
        let (ok, _, stderr) = compile_and_run(source, name);
        assert!(!ok, "invalid const unexpectedly compiled: {source:?}");
        assert!(!stderr.contains("Internal compiler error"), "{stderr:?}");
    }
}

#[test]
fn public_imported_const_is_qualified_and_private_const_is_not() {
    let (ok, stdout, stderr) = compile_module_and_run(
        "import math;\nPAPAR math.ANSWER;\n",
        "math.ldx",
        "public const ANSWER: I64 = 42;\n",
        "import_public",
    );
    assert!(ok, "public imported const failed: {stderr:?}");
    assert_eq!(stdout.trim(), "42");
    let (ok, _, stderr) = compile_module_and_run(
        "import math;\nPAPAR math.SECRET;\n",
        "math.ldx",
        "const SECRET: I64 = 42;\n",
        "import_private",
    );
    assert!(
        !ok,
        "private imported const unexpectedly compiled: {stderr:?}"
    );
    assert!(
        stderr.contains("private") || stderr.contains("rahsia"),
        "{stderr:?}"
    );
}
