//! Stage B PR-07 `core.text` Stage 2 operations (RFC-B-TEXT TX-1..TX-9).
//!
//! Every test runs through the production CLI on the canonical source ->
//! HIR -> `semantic_gate` -> LLVM path. Native-run tests observe real exit
//! codes and the D1 emergency record on stderr.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_text2_{name}_{}_{unique}",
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

fn logicodex(args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

fn check(name: &str, source: &str) -> (bool, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let _ = fs::remove_dir_all(&dir);
    (output.status.success(), render(&output))
}

fn assert_rejected(name: &str, source: &str, code: &str) {
    let (ok, out) = check(name, source);
    assert!(!ok, "{name}: expected check failure\n{out}");
    assert!(
        out.contains(&format!("code: {code}")),
        "{name}: expected {code}\n{out}"
    );
}

/// Native compile + run: (IR text, exit code, stderr).
fn run_native(name: &str, source: &str) -> (String, i32, String) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile", "--emit-ir"], &path);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (
        ir,
        run.status.code().expect("exit code"),
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
    )
}

fn main_fn(body: &str) -> String {
    format!("function main() -> I64 begin\n{body}\n    return 0;\nend\n")
}

fn exit_code(name: &str, body: &str) -> i32 {
    run_native(name, &main_fn(body)).1
}

fn linux_x86_64() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

/// Run `body` and require the D1 failure action with runtime id `id`.
fn assert_runtime_failure(name: &str, body: &str, id: u32) {
    if !linux_x86_64() {
        return;
    }
    let (_, code, stderr) = run_native(name, &main_fn(body));
    assert_eq!(code, 70, "{name}: exit code");
    assert_eq!(stderr, format!("logicodex-rt:{id}\n"), "{name}: record");
}

// TX-9 intrinsic sources ---------------------------------------------------

const HELLO: &str = "    let s: STR[16] = \"hello\";\n    let d: STR[16] = \"\";\n";
// "a" + U+00E9 (C3 A9): 3 bytes, 2 scalars.
const ACCENT: &str = "    let s: STR[16] = \"a\u{e9}\";\n    let d: STR[16] = \"\";\n";

fn slice_case(prefix: &str, start: &str, end: &str, expect_len: u32) -> String {
    format!(
        "{prefix}    text_slice(d, s, {start}, {end});\n    if text_len(d) != {expect_len} begin return 11; end\n"
    )
}

// TX-6: half-open slice ------------------------------------------------------

#[test]
fn slice_is_half_open_with_empty_and_full_ranges() {
    let cases = [
        ("1", "3", 2),
        ("2", "2", 0),
        ("5", "5", 0),
        ("2", "5", 3),
        ("0", "5", 5),
        ("0", "0", 0),
    ];
    for (i, (start, end, len)) in cases.iter().enumerate() {
        assert_eq!(
            exit_code(
                &format!("slice_ok_{i}"),
                &slice_case(HELLO, start, end, *len)
            ),
            0,
            "[{start}, {end})"
        );
    }
}

#[test]
fn slice_copies_the_selected_bytes() {
    let body = format!(
        "{HELLO}    text_slice(d, s, 1, 3);\n    if d == \"el\" begin return 0; end\n    return 12;"
    );
    assert_eq!(exit_code("slice_bytes", &body), 0);
    let body = format!(
        "{HELLO}    text_slice(d, s, 2, 5);\n    if d == \"llo\" begin return 0; end\n    return 12;"
    );
    assert_eq!(exit_code("slice_tail", &body), 0);
}

#[test]
fn slice_start_after_end_fails_with_1003() {
    assert_runtime_failure("slice_start_gt_end", &slice_case(HELLO, "3", "1", 0), 1003);
}

#[test]
fn slice_end_past_length_fails_with_1003() {
    assert_runtime_failure("slice_end_gt_len", &slice_case(HELLO, "0", "6", 0), 1003);
}

#[test]
fn slice_negative_offsets_fail_with_1003() {
    assert_runtime_failure("slice_neg_start", &slice_case(HELLO, "-1", "2", 0), 1003);
    assert_runtime_failure("slice_neg_end", &slice_case(HELLO, "0", "-1", 0), 1003);
}

#[test]
fn slice_result_larger_than_destination_fails_with_1002() {
    let body =
        "    let s: STR[16] = \"hello\";\n    let d: STR[2] = \"\";\n    text_slice(d, s, 0, 5);";
    assert_runtime_failure("slice_cap", body, 1002);
}

// TX-7: UTF-8 scalar boundaries ---------------------------------------------

#[test]
fn slice_on_scalar_boundaries_succeeds() {
    assert_eq!(
        exit_code("utf8_ok_head", &slice_case(ACCENT, "0", "1", 1)),
        0
    );
    assert_eq!(
        exit_code("utf8_ok_tail", &slice_case(ACCENT, "1", "3", 2)),
        0
    );
    assert_eq!(
        exit_code("utf8_ok_all", &slice_case(ACCENT, "0", "3", 3)),
        0
    );
}

#[test]
fn slice_inside_a_multibyte_scalar_fails_with_1004() {
    assert_runtime_failure("utf8_end_inside", &slice_case(ACCENT, "0", "2", 0), 1004);
    assert_runtime_failure("utf8_start_inside", &slice_case(ACCENT, "2", "3", 0), 1004);
}

#[test]
fn push_byte_accepts_ascii_only() {
    let ok = "    let d: STR[4] = \"\";\n    text_push_byte(d, 65);\n    text_push_byte(d, 127);\n    text_push_byte(d, 0);\n    if text_len(d) != 3 begin return 11; end\n    if text_byte_at(d, 0) != 65 begin return 12; end\n    if text_byte_at(d, 1) != 127 begin return 13; end\n    if text_byte_at(d, 2) != 0 begin return 14; end";
    assert_eq!(exit_code("push_ok", ok), 0);
}

#[test]
fn push_byte_outside_ascii_fails_with_1005() {
    for (i, value) in ["200", "128", "255", "256", "-1"].iter().enumerate() {
        let body = format!("    let d: STR[4] = \"\";\n    text_push_byte(d, {value});");
        assert_runtime_failure(&format!("push_bad_{i}"), &body, 1005);
    }
}

#[test]
fn push_byte_into_a_full_text_fails_with_1002() {
    let body = "    let d: STR[2] = \"ab\";\n    text_push_byte(d, 99);";
    assert_runtime_failure("push_full", body, 1002);
}

// TX-9: byte_at, copy, clear -------------------------------------------------

#[test]
fn byte_at_reads_bytes_and_fails_outside_the_length() {
    let ok = format!(
        "{HELLO}    if text_byte_at(s, 0) != 104 begin return 11; end\n    if text_byte_at(s, 4) != 111 begin return 12; end"
    );
    assert_eq!(exit_code("byte_at_ok", &ok), 0);
    for (i, index) in ["5", "-1", "100"].iter().enumerate() {
        let body = format!("{HELLO}    let b: I64 = text_byte_at(s, {index});");
        assert_runtime_failure(&format!("byte_at_bad_{i}"), &body, 1003);
    }
    // Capacity is not length: index 7 is inside STR[16] but past the length.
    assert_runtime_failure(
        "byte_at_past_len",
        &format!("{HELLO}    let b: I64 = text_byte_at(s, 7);"),
        1003,
    );
}

#[test]
fn copy_replaces_and_clear_empties() {
    let body = format!(
        "{HELLO}    text_append(d, \"zzzzzzzz\");\n    text_copy(d, s);\n    if d != \"hello\" begin return 11; end\n    text_clear(d);\n    if text_len(d) != 0 begin return 12; end\n    text_copy(d, \"ab\");\n    if d != \"ab\" begin return 13; end"
    );
    assert_eq!(exit_code("copy_clear", &body), 0);
    let body = "    let s: STR[8] = \"abcdef\";\n    let d: STR[4] = \"\";\n    text_copy(d, s);";
    assert_runtime_failure("copy_overflow", body, 1002);
}

// TX-9: text_append_i64 --------------------------------------------------------

fn append_i64_case(value: &str, expected: &str) -> String {
    format!(
        "    let d: STR[32] = \"\";\n    text_append_i64(d, {value});\n    if d == \"{expected}\" begin return 0; end\n    return 11;"
    )
}

#[test]
fn append_i64_formats_zero_negative_min_and_max() {
    let cases = [
        ("0", "0"),
        ("7", "7"),
        ("-5", "-5"),
        ("1234567890", "1234567890"),
        ("9223372036854775807", "9223372036854775807"),
        ("-9223372036854775807 - 1", "-9223372036854775808"),
    ];
    for (i, (value, expected)) in cases.iter().enumerate() {
        assert_eq!(
            exit_code(&format!("i64_{i}"), &append_i64_case(value, expected)),
            0,
            "{value}"
        );
    }
}

#[test]
fn append_i64_appends_after_existing_text() {
    let body = "    let d: STR[16] = \"n=\";\n    text_append_i64(d, -42);\n    if d == \"n=-42\" begin return 0; end\n    return 11;";
    assert_eq!(exit_code("i64_append", body), 0);
}

#[test]
fn append_i64_overflow_fails_with_1002() {
    let body = "    let d: STR[4] = \"ab\";\n    text_append_i64(d, 123);";
    assert_runtime_failure("i64_cap", body, 1002);
    let body = "    let d: STR[19] = \"\";\n    text_append_i64(d, -9223372036854775807 - 1);";
    assert_runtime_failure("i64_min_cap", body, 1002);
    let body = "    let d: STR[20] = \"\";\n    text_append_i64(d, -9223372036854775807 - 1);";
    assert_eq!(exit_code("i64_min_exact", body), 0);
}

// TX-1: scalar count ------------------------------------------------------------

#[test]
fn scalar_count_counts_scalars_not_bytes() {
    // 1 + 2 + 3 + 4 bytes = 4 scalars (ASCII, U+00E9, U+20AC, U+1F600).
    let body = "    let s: STR[32] = \"a\u{e9}\u{20ac}\u{1f600}\";\n    if text_len(s) != 10 begin return 11; end\n    if text_scalar_count(s) != 4 begin return 12; end\n    let e: STR[4] = \"\";\n    if text_scalar_count(e) != 0 begin return 13; end\n    let p: STR[4] = \"abc\";\n    if text_scalar_count(p) != 3 begin return 14; end";
    assert_eq!(exit_code("scalar_count", body), 0);
}

// TX-8: equality operators ------------------------------------------------------------

#[test]
fn equality_operators_cross_capacities_and_literals() {
    let decls = "    let a: STR[4] = \"abc\";\n    let b: STR[16] = \"abc\";\n    let z: STR[16] = \"abd\";\n    let e1: STR[4] = \"\";\n    let e2: STR[16] = \"\";\n";
    // Conditions that must be false guard with an early return; conditions
    // that must be true are nested so the program returns 0 only if all hold.
    let false_guards = "    if a != b begin return 11; end\n    if a == z begin return 12; end\n    if a != \"abc\" begin return 13; end\n    if \"abc\" != b begin return 14; end\n    if a == \"abcd\" begin return 15; end\n    if a == \"abd\" begin return 16; end\n    if e1 != e2 begin return 17; end\n    if e1 != \"\" begin return 18; end\n";
    let true_nest = "    if a == b begin if a != z begin if a == \"abc\" begin if \"abc\" == b begin if a != \"abd\" begin if a != \"abcd\" begin if e1 == e2 begin if e1 == \"\" begin return 0; end end end end end end end end\n    return 19;";
    let body = format!("{decls}{false_guards}{true_nest}");
    assert_eq!(exit_code("eq_ops", &body), 0);
}

#[test]
fn equality_operator_lowers_like_text_eq() {
    let ops = main_fn("    let a: STR[8] = \"abc\";\n    let b: STR[16] = \"abc\";\n    if a == b begin return 1; end");
    let call = main_fn("    let a: STR[8] = \"abc\";\n    let b: STR[16] = \"abc\";\n    if text_eq(a, b) begin return 1; end");
    assert_eq!(
        run_native("eq_lower_ops", &ops)
            .0
            .replace("eq_lower_ops", "m"),
        run_native("eq_lower_call", &call)
            .0
            .replace("eq_lower_call", "m"),
        "`==` must lower to the same code as `text_eq`"
    );
}

#[test]
fn equality_with_non_text_remains_rejected() {
    assert_rejected(
        "eq_text_int",
        &main_fn("    let a: STR[4] = \"abc\";\n    if a == 3 begin return 1; end"),
        "TypeMismatch",
    );
    assert_rejected(
        "lt_text",
        &main_fn("    let a: STR[4] = \"abc\";\n    let b: STR[4] = \"abd\";\n    if a < b begin return 1; end"),
        "TypeMismatch",
    );
}

// Gate typing -----------------------------------------------------------------------------

#[test]
fn intrinsic_argument_errors_are_rejected() {
    let cases = [
        (
            "slice_arity",
            "    let d: STR[4] = \"\";\n    text_slice(d, d, 0);",
        ),
        (
            "slice_int_dst",
            "    let s: STR[4] = \"ab\";\n    text_slice(1, s, 0, 1);",
        ),
        (
            "slice_text_start",
            "    let s: STR[4] = \"ab\";\n    let d: STR[4] = \"\";\n    text_slice(d, s, s, 1);",
        ),
        (
            "push_text_byte",
            "    let d: STR[4] = \"\";\n    text_push_byte(d, d);",
        ),
        (
            "append_i64_text",
            "    let d: STR[4] = \"\";\n    text_append_i64(d, d);",
        ),
        ("byte_at_int", "    let b: I64 = text_byte_at(3, 0);"),
        ("scalar_count_int", "    let b: I64 = text_scalar_count(3);"),
        (
            "clear_arity",
            "    let d: STR[4] = \"\";\n    text_clear(d, d);",
        ),
        (
            "copy_int_src",
            "    let d: STR[4] = \"\";\n    text_copy(d, 3);",
        ),
    ];
    for (name, body) in cases {
        let (ok, out) = check(name, &main_fn(body));
        assert!(!ok, "{name}: expected rejection\n{out}");
    }
}

#[test]
fn destination_must_be_a_whole_local_and_aliasing_is_rejected() {
    assert_rejected(
        "slice_alias",
        &main_fn("    let s: STR[8] = \"abc\";\n    text_slice(s, s, 0, 1);"),
        "InoutAliasConflict",
    );
    assert_rejected(
        "slice_dst_literal",
        &main_fn("    let s: STR[8] = \"abc\";\n    text_slice(\"x\", s, 0, 1);"),
        "InoutArgumentNotLocal",
    );
}

#[test]
fn unit_intrinsics_cannot_be_used_as_values() {
    let (ok, _) = check(
        "clear_value",
        &main_fn("    let d: STR[4] = \"\";\n    let x: I64 = text_clear(d);"),
    );
    assert!(!ok);
}

// TX-9: Malay aliases ----------------------------------------------------------------------

#[test]
fn malay_aliases_lower_identically_for_every_intrinsic() {
    let en = "    let s: STR[16] = \"hello\";\n    let d: STR[32] = \"\";\n    text_slice(d, s, 1, 3);\n    text_copy(d, s);\n    text_push_byte(d, 33);\n    text_append_i64(d, -7);\n    let b: I64 = text_byte_at(d, 0);\n    let n: I64 = text_scalar_count(d);\n    let e: Bool = d == \"x\";\n    text_clear(d);\n";
    let ms = "    BINA s: TEKS[16] = \"hello\";\n    BINA d: TEKS[32] = \"\";\n    teks_hiris(d, s, 1, 3);\n    teks_salin(d, s);\n    teks_tolak_bait(d, 33);\n    teks_tambah_i64(d, -7);\n    BINA b: I64 = teks_bait_pada(d, 0);\n    BINA n: I64 = teks_kiraan_skalar(d);\n    BINA e: Bool = d == \"x\";\n    teks_kosong(d);\n";
    let en_ir = run_native("alias_en", &main_fn(en)).0;
    let ms_ir = run_native("alias_ms", &main_fn(ms)).0;
    assert_eq!(en_ir, ms_ir, "Malay aliases must lower to identical code");
}

#[test]
fn malay_alias_names_stay_in_the_dictionary_only() {
    let malay = [
        "teks_hiris",
        "teks_salin",
        "teks_kosong",
        "teks_bait_pada",
        "teks_tolak_bait",
        "teks_tambah_i64",
        "teks_kiraan_skalar",
    ];
    for file in [
        "src/hir.rs",
        "src/hir/builtins.rs",
        "src/hir/context.rs",
        "src/hir/model.rs",
        "src/hir/symbols.rs",
        "src/semantic_gate.rs",
        "src/semantic_gate/arrays.rs",
        "src/semantic_gate/callables.rs",
        "src/semantic_gate/context.rs",
        "src/semantic_gate/control_flow.rs",
        "src/semantic_gate/ffi.rs",
        "src/semantic_gate/generics.rs",
        "src/semantic_gate/io.rs",
        "src/semantic_gate/metadata.rs",
        "src/semantic_gate/numerics.rs",
        "src/semantic_gate/ownership.rs",
        "src/semantic_gate/tests.rs",
        "src/semantic_gate/text.rs",
        "src/semantic_gate/types.rs",
        "src/semantic_gate/validated.rs",
        "src/codegen.rs",
        "src/span.rs",
    ] {
        let text = fs::read_to_string(file).expect("read source");
        for name in malay {
            assert!(!text.contains(name), "{name} found in {file}");
        }
    }
    let dict = fs::read_to_string("dict/core_map.json").expect("read dictionary");
    for name in malay {
        assert!(dict.contains(name), "{name} missing from dictionary");
    }
}

// Runtime identities -------------------------------------------------------------------------

#[test]
fn runtime_ids_are_registered_and_never_reused() {
    use logicodex::span::DiagnosticCode as C;
    assert_eq!(C::TextCapacityExceeded.runtime_id(), Some(1002));
    assert_eq!(C::TextRangeOutOfBounds.runtime_id(), Some(1003));
    assert_eq!(C::TextScalarBoundary.runtime_id(), Some(1004));
    assert_eq!(C::TextInvalidByte.runtime_id(), Some(1005));
    assert_eq!(C::IndexOutOfBounds.runtime_id(), Some(1001));
}

#[test]
fn failures_exit_70_with_stderr_closed() {
    if !linux_x86_64() {
        return;
    }
    let bodies = [
        ("closed_1003", format!("{HELLO}    text_slice(d, s, 3, 1);")),
        (
            "closed_1004",
            format!("{ACCENT}    text_slice(d, s, 0, 2);"),
        ),
        (
            "closed_1005",
            "    let d: STR[4] = \"\";\n    text_push_byte(d, 200);".to_string(),
        ),
    ];
    for (name, body) in bodies {
        let dir = scratch(name);
        let path = dir.join("main.ldx");
        fs::write(&path, main_fn(&body)).expect("write source");
        assert!(logicodex(&["compile"], &path).status.success());
        let status = Command::new("sh")
            .arg("-c")
            .arg("exec \"$0\" 2>&-")
            .arg(dir.join("main"))
            .status()
            .expect("run with closed stderr");
        assert_eq!(status.code(), Some(70), "{name}");
        let _ = fs::remove_dir_all(&dir);
    }
}

const FREESTANDING_ALL: &str = "function main() -> I64 begin\n    let s: STR[16] = \"a\u{e9}\";\n    let d: STR[16] = \"\";\n    text_slice(d, s, 0, 1);\n    text_push_byte(d, 66);\n    text_append_i64(d, -9);\n    text_copy(d, s);\n    let b: I64 = text_byte_at(d, 0);\n    let n: I64 = text_scalar_count(d);\n    if d == s begin return 1; end\n    if d != \"x\" begin text_clear(d); end\n    return b + n;\nend\n";

#[test]
fn freestanding_traps_and_object_has_no_undefined_symbols() {
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    fs::write(&path, FREESTANDING_ALL).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    for guard in [
        "__logicodex_text_capacity",
        "__logicodex_text_range",
        "__logicodex_text_scalar_boundary",
        "__logicodex_text_invalid_byte",
    ] {
        assert!(ir.contains(guard), "{guard} missing");
    }
    assert!(ir.contains("llvm.trap"), "trap missing");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    if let Ok(nm) = Command::new("nm").arg("-u").arg(&object).output() {
        assert!(nm.status.success());
        assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hosted_undefined_symbols_are_unchanged_by_text_operations() {
    let undefined = |name: &str, source: &str| {
        let dir = scratch(name);
        let path = dir.join("main.ldx");
        fs::write(&path, source).expect("write source");
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .args(["compile", "-o"])
            .arg(dir.join("prog"))
            .arg(&path)
            .output()
            .expect("compile hosted");
        assert!(output.status.success(), "{}", render(&output));
        let nm = Command::new("nm").arg("-u").arg(dir.join("prog")).output();
        let _ = fs::remove_dir_all(&dir);
        nm.map(|n| String::from_utf8_lossy(&n.stdout).into_owned())
    };
    let baseline = undefined(
        "nm_base",
        &main_fn("    let s: STR[4] = \"ab\";\n    text_append(s, \"c\");"),
    );
    let with_ops = undefined("nm_ops", FREESTANDING_ALL);
    if let (Ok(a), Ok(b)) = (baseline, with_ops) {
        assert_eq!(a, b, "`nm -u` must not change with the new intrinsics");
    }
}

// PTR / FFI unchanged -------------------------------------------------------------------------

#[test]
fn owned_text_still_cannot_cross_ffi() {
    assert_rejected(
        "ffi_text",
        "function main() begin\nend\nextern \"C\" fn take(s: STR[8]) -> I32;\n",
        "FfiBoundaryViolation",
    );
}
