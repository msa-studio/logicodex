//! F-BOOL-001 (A18-1): `Bool` is a 1-bit value at every ABI/storage boundary.
//!
//! Expression values are a uniform i64 working value; storage and ABI positions
//! use `i1` for `Bool`. Narrowing is compare-not-equal-zero, widening is
//! zero-extend. Every test runs through the production CLI and observes real
//! exit codes. The boundary matrix (A18-1.2) repeats the same boundary classes
//! for the narrow integers, `F32` and `F64`.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_fbool001_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn render(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

/// Native compile + run: (IR text, exit code).
fn run_native(name: &str, source: &str) -> (String, i32) {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}\n{source}",
        render(&output)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    (ir, run.status.code().expect("exit code"))
}

fn exit_code(name: &str, source: &str) -> i32 {
    run_native(name, source).1
}

// 1. Returns ------------------------------------------------------------------

#[test]
fn bool_return_true_and_false_drive_branches() {
    let src = "function flag(b: I64) -> Bool begin\n    if b > 0 begin\n        return true;\n    end\n    return false;\nend\nfunction main() -> I64 begin\n    if flag(1) begin\n        if flag(0) begin\n            return 1;\n        end\n        return 42;\n    end\n    return 2;\nend\n";
    let (ir, code) = run_native("return", src);
    assert_eq!(code, 42);
    assert!(ir.contains("define internal i1 @flag("), "{ir}");
}

#[test]
fn bool_return_of_literals_and_comparisons() {
    let src = "function yes() -> Bool begin\n    return true;\nend\nfunction no() -> Bool begin\n    return false;\nend\nfunction gt(a: I64, b: I64) -> Bool begin\n    return a > b;\nend\nfunction main() -> I64 begin\n    let n: I64 = 0;\n    if yes() begin n = n + 1; end\n    if no() begin n = n + 10; end\n    if gt(5, 3) begin n = n + 20; end\n    if gt(3, 5) begin n = n + 40; end\n    return n;\nend\n";
    assert_eq!(exit_code("return_literals", src), 21);
}

// 2. Parameters ---------------------------------------------------------------

#[test]
fn bool_parameter_with_literals_and_computed_comparison() {
    let src = "function pick(b: Bool) -> I64 begin\n    if b begin\n        return 10;\n    end\n    return 3;\nend\nfunction main() -> I64 begin\n    let x: I64 = 4;\n    return pick(true) + pick(false) * 2 + pick(x > 2) * 4 + pick(x > 9) * 8 - 123;\nend\n";
    let (ir, code) = run_native("param", src);
    // 10 + 6 + 40 + 24 - 123 = -43 wraps in the exit status; compare mod 256.
    assert_eq!(code, (-43i32).rem_euclid(256));
    assert!(ir.contains("define internal i64 @pick(i1 "), "{ir}");
}

#[test]
fn bool_parameter_forwarded_and_returned() {
    let src = "function id(b: Bool) -> Bool begin\n    return b;\nend\nfunction main() -> I64 begin\n    let x: I64 = 4;\n    if id(x > 2) begin\n        if id(x > 9) begin\n            return 1;\n        end\n        return 42;\n    end\n    return 2;\nend\n";
    assert_eq!(exit_code("param_forward", src), 42);
}

// 3. Locals, struct fields, array elements, Option payloads -----------------------

#[test]
fn bool_local_stores_and_reads_back() {
    let src = "function main() -> I64 begin\n    let t: Bool = true;\n    let f: Bool = false;\n    let k: Bool = 3 > 2;\n    t = false;\n    f = true;\n    let n: I64 = 0;\n    if t begin n = n + 1; end\n    if f begin n = n + 10; end\n    if k begin n = n + 20; end\n    return n;\nend\n";
    assert_eq!(exit_code("local", src), 30);
}

#[test]
fn bool_call_result_stored_in_local() {
    let src = "function flag(a: I64) -> Bool begin\n    return a > 1;\nend\nfunction main() -> I64 begin\n    let t: Bool = flag(5);\n    let f: Bool = flag(0);\n    let n: I64 = 0;\n    if t begin n = n + 5; end\n    if f begin n = n + 100; end\n    return n;\nend\n";
    assert_eq!(exit_code("call_result_local", src), 5);
}

#[test]
fn bool_struct_field_stores_and_reads_back() {
    let src = "struct Flags begin\n    a: Bool;\n    n: U8;\n    b: Bool;\nend\nfunction main() -> I64 begin\n    let s: Flags = Flags(true, 7, false);\n    s.b = true;\n    let r: I64 = 0;\n    if s.a begin r = r + 1; end\n    if s.b begin r = r + 10; end\n    return r + (s.n as I64) * 100 - 600;\nend\n";
    let (ir, code) = run_native("field", src);
    assert_eq!(code, 111);
    assert!(ir.contains("i1"), "{ir}");
}

#[test]
fn bool_array_element_stores_and_reads_back() {
    let src = "function main() -> I64 begin\n    let a: Bool = true;\n    let b: Bool = false;\n    let xs: [Bool; 3] = [a, b, a];\n    xs[1] = true;\n    xs[2] = false;\n    let r: I64 = 0;\n    if xs[0] begin r = r + 1; end\n    if xs[1] begin r = r + 10; end\n    if xs[2] begin r = r + 100; end\n    return r;\nend\n";
    let (ir, code) = run_native("array", src);
    assert_eq!(code, 11);
    assert!(ir.contains("[3 x i1]"), "{ir}");
}

#[test]
fn option_bool_payload_round_trips() {
    let src = "function mk(n: I64) -> Option<Bool> begin\n    if n > 0 begin\n        return Some(n > 5);\n    end\n    return None;\nend\nfunction main() -> I64 begin\n    let r: I64 = 0;\n    let a: Option<Bool> = mk(9);\n    match a begin\n        Some(v) => begin if v begin r = r + 1; end end,\n        None => begin r = r + 100; end\n    end\n    let b: Option<Bool> = mk(2);\n    match b begin\n        Some(v) => begin if v begin r = r + 100; end r = r + 10; end,\n        None => begin r = r + 100; end\n    end\n    let z: Option<Bool> = mk(0);\n    match z begin\n        Some(v) => begin r = r + 100; end,\n        None => begin r = r + 20; end\n    end\n    return r;\nend\n";
    assert_eq!(exit_code("option_bool", src), 31);
}

#[test]
fn result_bool_payload_round_trips() {
    let src = "function mk(n: I64) -> Result<Bool, I64> begin\n    if n > 0 begin\n        return Ok(n > 5);\n    end\n    return Err(7);\nend\nfunction main() -> I64 begin\n    let r: I64 = 0;\n    let a: Result<Bool, I64> = mk(9);\n    match a begin\n        Ok(v) => begin if v begin r = r + 1; end end,\n        Err(e) => begin r = r + 100; end\n    end\n    let b: Result<Bool, I64> = mk(2);\n    match b begin\n        Ok(v) => begin if v begin r = r + 100; end r = r + 10; end,\n        Err(e) => begin r = r + 100; end\n    end\n    let z: Result<Bool, I64> = mk(0);\n    match z begin\n        Ok(v) => begin r = r + 100; end,\n        Err(e) => begin r = r + e; end\n    end\n    return r;\nend\n";
    assert_eq!(exit_code("result_bool", src), 18);
}

#[test]
fn bool_inout_parameter_writes_through_the_caller_local() {
    let src = "function flip(INOUT b: Bool) begin\n    b = true;\nend\nfunction main() -> I64 begin\n    let t: Bool = false;\n    flip(t);\n    if t begin return 42; end\n    return 1;\nend\n";
    assert_eq!(exit_code("inout", src), 42);
}

// 4. Non-zero working value -> Bool storage ---------------------------------------

#[test]
fn bool_narrowing_is_compare_not_equal_zero() {
    // The working value of a `Bool` is normally 0/1; the narrowing helper must
    // still map any non-zero i64 to `true` (compare-ne-zero, not truncate).
    // Lock the lowering shape in IR: no `trunc ... to i1` of an i64.
    let src = "function flag(a: I64) -> Bool begin\n    return a > 1;\nend\nfunction main() -> I64 begin\n    if flag(2) begin return 7; end\n    return 1;\nend\n";
    let (ir, code) = run_native("narrow_shape", src);
    assert_eq!(code, 7);
    assert!(!ir.contains("to i1"), "Bool must not be truncated\n{ir}");
    assert!(ir.contains("icmp ne i64"), "{ir}");
}

#[test]
fn even_working_value_survives_bool_storage() {
    // `2` is non-zero but its low bit is 0: a plain truncate would read false.
    let src = "function main() -> I64 begin\n    let n: I64 = 2;\n    let b: Bool = n > 0;\n    let xs: [Bool; 1] = [b];\n    if xs[0] begin return 9; end\n    return 1;\nend\n";
    assert_eq!(exit_code("even", src), 9);
}

// 5. Boundary matrix: integers, F32, F64 --------------------------------------

struct Ty {
    name: &'static str,
    lit: &'static str,
    /// Cast text from a value of this type to I64.
    to_i64: &'static str,
    ir: &'static str,
}

// I64 and U64 (A26b2-1 Q26B2-15, A26b2-3 Q26B2B-6) carry values with the high
// bit set (`-7`, `u64::MAX`), so a sign- or zero-extension error at a boundary
// is observable. `u64::MAX as I64` is the NU-3 two's-complement wrap, `-1`.
const TYPES: [Ty; 10] = [
    Ty {
        name: "I8",
        lit: "7",
        to_i64: " as I64",
        ir: "i8",
    },
    Ty {
        name: "U8",
        lit: "200",
        to_i64: " as I64",
        ir: "i8",
    },
    Ty {
        name: "I16",
        lit: "7",
        to_i64: " as I64",
        ir: "i16",
    },
    Ty {
        name: "U16",
        lit: "60000",
        to_i64: " as I64",
        ir: "i16",
    },
    Ty {
        name: "I32",
        lit: "7",
        to_i64: " as I64",
        ir: "i32",
    },
    Ty {
        name: "U32",
        lit: "4000000000",
        to_i64: " as I64",
        ir: "i32",
    },
    Ty {
        name: "I64",
        lit: "-7",
        to_i64: "",
        ir: "i64",
    },
    Ty {
        name: "U64",
        lit: "18446744073709551615u64",
        to_i64: " as I64",
        ir: "i64",
    },
    Ty {
        name: "F32",
        lit: "7.5f32",
        to_i64: " as I64",
        ir: "float",
    },
    Ty {
        name: "F64",
        lit: "7.5",
        to_i64: " as I64",
        ir: "double",
    },
];

fn expected(t: &Ty) -> i64 {
    match t.name {
        "U8" => 200,
        "U16" => 60000,
        "U32" => 4_000_000_000,
        "I64" => -7,
        "U64" => -1,
        _ => 7,
    }
}

/// Program whose `main` returns 42 when `got == expected` and 1 otherwise.
fn check_main(t: &Ty, setup: &str, value: &str) -> String {
    format!(
        "{setup}function main() -> I64 begin\n    let v: I64 = {value}{};\n    if v == {} begin return 42; end\n    return 1;\nend\n",
        t.to_i64,
        expected(t)
    )
}

#[test]
fn matrix_return() {
    for t in &TYPES {
        let src = check_main(
            t,
            &format!(
                "function r() -> {} begin\n    return {};\nend\n",
                t.name, t.lit
            ),
            "r()",
        );
        let (ir, code) = run_native(&format!("m_ret_{}", t.name), &src);
        assert_eq!(code, 42, "{} return", t.name);
        assert!(
            ir.contains(&format!("define internal {} @r(", t.ir)),
            "{}\n{ir}",
            t.name
        );
    }
}

#[test]
fn matrix_parameter() {
    for t in &TYPES {
        let setup = format!(
            "function p(v: {0}) -> I64 begin\n    return v{1};\nend\n",
            t.name, t.to_i64
        );
        let src = format!(
            "{setup}function main() -> I64 begin\n    let a: {0} = {1};\n    if p(a) == {2} begin return 42; end\n    return 1;\nend\n",
            t.name,
            t.lit,
            expected(t)
        );
        let (ir, code) = run_native(&format!("m_param_{}", t.name), &src);
        assert_eq!(code, 42, "{} parameter", t.name);
        assert!(ir.contains(&format!("@p({} ", t.ir)), "{}\n{ir}", t.name);
    }
}

#[test]
fn matrix_call_result_forwarded_through_a_second_call() {
    for t in &TYPES {
        let setup = format!(
            "function r() -> {0} begin\n    return {1};\nend\nfunction id(v: {0}) -> {0} begin\n    return v;\nend\n",
            t.name, t.lit
        );
        let src = check_main(t, &setup, "id(r())");
        assert_eq!(
            exit_code(&format!("m_call_{}", t.name), &src),
            42,
            "{} call result",
            t.name
        );
    }
}

#[test]
fn matrix_local() {
    for t in &TYPES {
        let src = format!(
            "function main() -> I64 begin\n    let a: {0} = {1};\n    let b: {0} = a;\n    let v: I64 = b{2};\n    if v == {3} begin return 42; end\n    return 1;\nend\n",
            t.name,
            t.lit,
            t.to_i64,
            expected(t)
        );
        assert_eq!(
            exit_code(&format!("m_local_{}", t.name), &src),
            42,
            "{} local",
            t.name
        );
    }
}

#[test]
fn matrix_struct_field() {
    for t in &TYPES {
        let src = format!(
            "struct Box begin\n    pad: U8;\n    v: {0};\nend\nfunction main() -> I64 begin\n    let b: Box = Box(1, {1});\n    let v: I64 = b.v{2};\n    if v == {3} begin return 42; end\n    return 1;\nend\n",
            t.name,
            t.lit,
            t.to_i64,
            expected(t)
        );
        assert_eq!(
            exit_code(&format!("m_field_{}", t.name), &src),
            42,
            "{} field",
            t.name
        );
    }
}

#[test]
fn matrix_array_element() {
    for t in &TYPES {
        let src = format!(
            "function main() -> I64 begin\n    let a: {0} = {1};\n    let xs: [{0}; 2] = [a, a];\n    let v: I64 = xs[1]{2};\n    if v == {3} begin return 42; end\n    return 1;\nend\n",
            t.name,
            t.lit,
            t.to_i64,
            expected(t)
        );
        assert_eq!(
            exit_code(&format!("m_array_{}", t.name), &src),
            42,
            "{} array",
            t.name
        );
    }
}

#[test]
fn matrix_option_and_result_payload() {
    for t in &TYPES {
        let src = format!(
            "function mo() -> Option<{0}> begin\n    let a: {0} = {1};\n    return Some(a);\nend\nfunction mr() -> Result<{0}, I64> begin\n    let a: {0} = {1};\n    return Ok(a);\nend\nfunction main() -> I64 begin\n    let o: Option<{0}> = mo();\n    let r: Result<{0}, I64> = mr();\n    let x: I64 = 0;\n    let y: I64 = 0;\n    match o begin\n        Some(v) => begin x = v{2}; end,\n        None => begin x = 0; end\n    end\n    match r begin\n        Ok(v) => begin y = v{2}; end,\n        Err(e) => begin y = 0; end\n    end\n    if x == {3} begin\n        if y == {3} begin return 42; end\n    end\n    return 1;\nend\n",
            t.name,
            t.lit,
            t.to_i64,
            expected(t)
        );
        assert_eq!(
            exit_code(&format!("m_payload_{}", t.name), &src),
            42,
            "{} payload",
            t.name
        );
    }
}

// 6. Freestanding ------------------------------------------------------------------------

#[test]
fn freestanding_bool_boundaries_verify_and_add_no_undefined_symbols() {
    let src = "struct Flags begin\n    a: Bool;\n    n: U8;\nend\nfunction flag(a: I64) -> Bool begin\n    return a > 1;\nend\nfunction pick(b: Bool) -> I64 begin\n    if b begin return 10; end\n    return 3;\nend\nfunction main() -> I64 begin\n    let s: Flags = Flags(flag(2), 7);\n    let xs: [Bool; 2] = [flag(0), s.a];\n    if xs[1] begin return pick(flag(5)); end\n    return pick(s.a);\nend\n";
    let dir = scratch("freestanding");
    let path = dir.join("main.ldx");
    fs::write(&path, src).expect("write source");
    let object = dir.join("main.o");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir", "--target", "freestanding", "-o"])
        .arg(&object)
        .arg(&path)
        .output()
        .expect("compile freestanding");
    assert!(output.status.success(), "{}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    assert!(ir.contains("define i1 @flag("), "{ir}");
    assert!(!ir.contains("memcpy") && !ir.contains("malloc"), "{ir}");
    let nm = Command::new("nm")
        .arg("-u")
        .arg(&object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    assert_eq!(String::from_utf8_lossy(&nm.stdout).trim(), "");
    let _ = fs::remove_dir_all(&dir);
}
