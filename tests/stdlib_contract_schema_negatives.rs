//! Stage B PR-26b-2b (A26b2-1 Q26B2-13, A26b2-3 Q26B2B-2): negative schema
//! fixtures for `tools/verify_stdlib_contracts.py`.
//!
//! Each fixture under `tests/fixtures/stdlib_contract_negatives/` must make the
//! verifier exit with status 1 and print the exact `FAIL` line below. The
//! legacy runner `tools/test_stdlib_contract_negatives.py` reads a different
//! directory and is not touched.

use std::fs;
use std::path::Path;
use std::process::Command;

const FIXTURE_DIR: &str = "tests/fixtures/stdlib_contract_negatives";

/// (fixture stem, exact validation error text after `FAIL <path>: `).
const CASES: &[(&str, &str)] = &[
    (
        "no_expect_key",
        "case #0: exactly one of expect_i64/expect_bool/expect_text required",
    ),
    (
        "two_expect_keys",
        "case #0: exactly one of expect_i64/expect_bool/expect_text required",
    ),
    ("i64_value_is_bool", "case.expect_i64 must be integer"),
    ("bool_value_is_int", "case #0: expect_bool must be a bool"),
    ("text_value_is_int", "case #0: expect_text must be a string"),
    (
        "text_capacity_is_bool",
        "case #0: text_capacity must be an integer",
    ),
    (
        "text_capacity_zero",
        "case #0: text_capacity must be in 1..=4096",
    ),
    (
        "text_capacity_too_large",
        "case #0: text_capacity must be in 1..=4096",
    ),
    (
        "text_contains_newline",
        "case #0: expect_text must not contain newline, carriage return or NUL",
    ),
    (
        "text_exceeds_capacity",
        "case #0: expect_text exceeds text_capacity 2 bytes",
    ),
    ("body_empty", "case #0: body must be a non-empty string"),
    (
        "body_without_module_reference",
        "case #0: body must reference core.test.",
    ),
    (
        "core_text_intrinsic_only_in_comment",
        "case #0: body must reference core.text.",
    ),
    (
        "core_text_intrinsic_only_in_string",
        "case #0: body must reference core.text.",
    ),
    (
        "body_module_token_only_in_comment",
        "case #0: body must reference core.text.",
    ),
    (
        "body_module_token_only_in_string",
        "case #0: body must reference core.text.",
    ),
    (
        "core_text_qualified_other_module_call",
        "case #0: body must reference core.text.",
    ),
    ("text_case_has_expr", "case #0: unknown keys: ['expr']"),
    (
        "text_case_missing_capacity",
        "case #0: missing keys: ['text_capacity']",
    ),
    ("bool_case_unknown_key", "case #0: unknown keys: ['extra']"),
];

/// `None` means skip (non-Linux host without the Python tool chain assumption).
/// On Linux a missing `python3` must fail, not skip.
fn run_verifier(fixture: &str) -> Option<(Option<i32>, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = match Command::new("python3")
        .current_dir(root)
        .arg("tools/verify_stdlib_contracts.py")
        .arg(format!("{FIXTURE_DIR}/{fixture}.std.toml"))
        .output()
    {
        Ok(output) => output,
        Err(err) if cfg!(target_os = "linux") => {
            panic!("python3 is required on Linux to run the stdlib contract verifier: {err}")
        }
        Err(_) => return None,
    };
    Some((
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

#[test]
fn every_negative_fixture_fails_with_its_exact_error_line() {
    for (fixture, message) in CASES {
        let Some((code, stderr)) = run_verifier(fixture) else {
            return;
        };
        assert_eq!(code, Some(1), "{fixture}: exit status\n{stderr}");
        let expected = format!("FAIL {FIXTURE_DIR}/{fixture}.std.toml: {message}");
        assert!(
            stderr.lines().any(|line| line == expected),
            "{fixture}: expected line `{expected}` in stderr\n{stderr}"
        );
    }
}

#[test]
fn negative_fixture_table_matches_the_directory() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_DIR);
    let mut on_disk: Vec<String> = fs::read_dir(&root)
        .expect("fixture dir")
        .filter_map(|entry| {
            let name = entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("utf-8");
            name.strip_suffix(".std.toml").map(str::to_owned)
        })
        .collect();
    on_disk.sort();
    let mut listed: Vec<String> = CASES.iter().map(|(name, _)| (*name).to_owned()).collect();
    listed.sort();
    assert_eq!(on_disk, listed, "every fixture needs an exact-error row");
}

/// Module-like tokens in comments or string literals must not add generated
/// imports (module discovery uses the same code-only view as reference checks).
#[test]
fn comment_and_string_module_tokens_do_not_change_generated_imports() {
    const SCRIPT: &str = r##"
import sys
sys.path.insert(0, "tools")
import verify_stdlib_contracts as v
case = {
    "name": "n",
    "body": "# std.path.join(out);\n// framework.x.y(out);\nx = \"std.fs.read(out)\";\nout = core.text.len(out);",
    "text_capacity": 8,
    "expect_text": "",
}
print(v.modules_referenced("core.text", case["body"]))
print(v.generated_case_program("core.text", case).splitlines()[0])
"##;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = match Command::new("python3")
        .current_dir(root)
        .args(["-B", "-I", "-c", SCRIPT])
        .output()
    {
        Ok(output) => output,
        Err(err) if cfg!(target_os = "linux") => {
            panic!("python3 is required on Linux to run the stdlib contract verifier: {err}")
        }
        Err(_) => return,
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout, "['core.text']\nimport core.text;\n");
}
