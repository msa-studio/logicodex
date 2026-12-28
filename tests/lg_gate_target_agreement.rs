//! PR-26b-2a (A26b2-1 Q26B2-5, Q26B2-10): every migrated lowering gap is
//! rejected by `semantic_gate` through the production CLI, and `check` and
//! `compile --emit-ir` agree on the same target (B-Q1 per target).

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lgagree_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&ldx::categories(&String::from_utf8_lossy(&output.stderr)));
    text
}

/// Run `logicodex <command> [--emit-ir] [--target t] file`.
fn run(command: &str, target: Option<&str>, name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let mut args = vec![command];
    if command == "compile" {
        args.push("--emit-ir");
    }
    if let Some(target) = target {
        args.extend(["--target", target]);
    }
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(&args)
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

/// The `code:` and `Ralat:` lines: the identity and bilingual text of each error.
fn identity(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with("code:") || l.starts_with("Ralat:"))
        .map(str::to_string)
        .collect()
}

struct Case {
    key: &'static str,
    code: &'static str,
    target: Option<&'static str>,
    source: &'static str,
}

const CASES: [Case; 10] = [
    Case {
        key: "array_literal_position_unsupported",
        code: "UnsupportedConstruct",
        target: None,
        source: "function f(a: [I64; 3]) -> I64 begin\n    return a[0];\nend\nfunction main() -> I64 begin\n    return f([1, 2, 3]);\nend\n",
    },
    Case {
        key: "affine_array_by_value_unsupported",
        code: "UnsupportedConstruct",
        target: None,
        source: "struct P begin\n    name: STR[8];\nend\nfunction f(a: [P; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    },
    Case {
        key: "declaration_used_as_value",
        code: "UnsupportedConstruct",
        target: None,
        source: "struct P begin x: I64; end\nfunction main() -> I64 begin\n    let x = P;\n    return 0;\nend\n",
    },
    Case {
        key: "text_array_element_unsupported",
        code: "UnsupportedConstruct",
        target: None,
        source: "function f(a: [STR[8]; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    },
    Case {
        key: "struct_name_reserved",
        code: "DuplicateDefinition",
        target: None,
        source: "struct Color begin\n    r: I64;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n",
    },
    Case {
        key: "color_constructor_literal_only",
        code: "UnsupportedConstruct",
        target: None,
        source: "struct Color begin\n    r: I64;\n    g: I64;\n    b: I64;\n    a: I64;\nend\nfunction main() -> I64 begin\n    let n: I64 = 1;\n    let paint = Color(n, 2, 3, 4);\n    return 0;\nend\n",
    },
    Case {
        key: "extern_signature_type_unsupported",
        code: "FfiBoundaryViolation",
        target: None,
        source: "function main() -> I64 begin\n    return 0;\nend\nextern \"C\" fn take(s: STR) -> I32;\n",
    },
    Case {
        key: "print_owned_text_unavailable_on_target",
        code: "IoUnavailableOnTarget",
        target: Some("wasm"),
        source: "function main() -> I64 begin\n    let s: STR[8] = \"a\";\n    PAPAR s;\n    return 0;\nend\n",
    },
    Case {
        key: "dynamic_index_unavailable_on_target",
        code: "RuntimeFailureUnavailableOnTarget",
        target: Some("wasm"),
        source: "function main() -> I64 begin\n    let xs: [I64; 3] = [1, 2, 3];\n    let i: I64 = 1;\n    return xs[i];\nend\n",
    },
    Case {
        key: "text_operation_unavailable_on_target",
        code: "RuntimeFailureUnavailableOnTarget",
        target: Some("wasm"),
        source: "function main() -> I64 begin\n    let s: STR[8] = \"ab\";\n    return text_byte_at(s, 0);\nend\n",
    },
];

#[test]
fn every_migrated_gap_is_rejected_by_check_and_compile_with_the_same_identity() {
    for case in &CASES {
        let (check_ok, check_out) = run("check", case.target, case.key, case.source);
        let (compile_ok, compile_out) = run("compile", case.target, case.key, case.source);
        assert!(!check_ok, "{}: check must reject\n{check_out}", case.key);
        assert!(
            !compile_ok,
            "{}: compile must reject\n{compile_out}",
            case.key
        );
        assert!(
            check_out.contains(&format!("code: {}", case.code)),
            "{}: expected {}\n{check_out}",
            case.key,
            case.code
        );
        let (check_id, compile_id) = (identity(&check_out), identity(&compile_out));
        assert!(!check_id.is_empty(), "{}: {check_out}", case.key);
        assert_eq!(check_id, compile_id, "{}: check/compile disagree", case.key);
    }
}

#[test]
fn target_dependent_gaps_are_accepted_where_the_target_defines_them() {
    for case in CASES.iter().filter(|c| c.target.is_some()) {
        // Hosted Linux x86_64 defines the runtime failure action and owned print.
        if linux_x86_64() {
            let (check_ok, out) = run("check", None, case.key, case.source);
            assert!(check_ok, "{}: native check\n{out}", case.key);
            let (compile_ok, out) = run("compile", None, case.key, case.source);
            assert!(compile_ok, "{}: native compile\n{out}", case.key);
        }
        // Freestanding defines the LG-006 failure action (trap).
        if case.code == "RuntimeFailureUnavailableOnTarget" {
            let (check_ok, out) = run("check", Some("freestanding"), case.key, case.source);
            assert!(check_ok, "{}: freestanding check\n{out}", case.key);
            let (compile_ok, out) = run("compile", Some("freestanding"), case.key, case.source);
            assert!(compile_ok, "{}: freestanding compile\n{out}", case.key);
        }
    }
}
