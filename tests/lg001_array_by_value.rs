//! PR-26b-2a LG-001 (A26b2-1 Q26B2-1..Q26B2-4): fixed arrays of Copy elements
//! as by-value parameters and returns, callee-copy ABI with a hidden
//! destination pointer, explicit IR copy loop and no `llvm.memcpy`.
//!
//! Expected values are hard-coded. Native tests run only on Linux x86_64.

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
        "logicodex_lg001_{name}_{}_{unique}",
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
        .env(
            "LOGICODEX_STD",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .args(args)
        .arg(path)
        .output()
        .expect("run logicodex")
}

/// Native compile + run: exit code.
fn run_native(name: &str, source: &str) -> i32 {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["compile"], &path);
    assert!(output.status.success(), "{name}: {}", render(&output));
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    run.status.code().expect("exit code")
}

/// IR text of `source` for `target` (`None` = native).
fn emit_ir(name: &str, source: &str, target: Option<&str>) -> String {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let mut args = vec!["compile", "--emit-ir"];
    if let Some(target) = target {
        args.extend(["--target", target]);
    }
    let output = logicodex(&args, &path);
    assert!(output.status.success(), "{name}: {}", render(&output));
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let _ = fs::remove_dir_all(&dir);
    ir
}

fn assert_no_forbidden(name: &str, ir: &str) {
    for needle in ["memcpy", "memmove", "memset", "malloc"] {
        assert!(!ir.contains(needle), "{name}: IR contains {needle}\n{ir}");
    }
}

// Programs ------------------------------------------------------------------

const MUTATION: &str = "function bump(AMBIL xs: [I64; 3]) -> I64 begin\n    xs[0] = 100;\n    return xs[0] + xs[2];\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [1, 2, 3];\n    let r: I64 = bump(a);\n    return r + a[0];\nend\n";
// 100 + 3 (callee copy) + 1 (caller unchanged).
const MUTATION_EXIT: i32 = 104;

const RETURN: &str = "function make() -> [I64; 3] begin\n    let r: [I64; 3] = [4, 5, 6];\n    return r;\nend\nfunction main() -> I64 begin\n    let xs: [I64; 3] = make();\n    return xs[0] * 100 + xs[1] * 10 + xs[2] - 440;\nend\n";
const RETURN_EXIT: i32 = 16;

const NESTED: &str = "function pick(AMBIL g: [[I8; 4]; 3]) -> [I8; 4] begin\n    let m: [I8; 4] = g[1];\n    m[2] = 9;\n    return m;\nend\nfunction main() -> I64 begin\n    let v1: I8 = 1;\n    let v2: I8 = 2;\n    let v3: I8 = 3;\n    let v4: I8 = 4;\n    let v7: I8 = 7;\n    let p: [I8; 4] = [v1, v2, v3, v4];\n    let q: [I8; 4] = [v4, v3, v7, v1];\n    let s: [I8; 4] = [v2, v2, v2, v2];\n    let g: [[I8; 4]; 3] = [p, q, s];\n    let r: [I8; 4] = pick(g);\n    let x: I64 = r[2] as I64;\n    let w: [I8; 4] = g[1];\n    let y: I64 = w[2] as I64;\n    return x * 10 + y;\nend\n";
// callee result 9, caller still 7.
const NESTED_EXIT: i32 = 97;

const STRUCT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\nfunction sum(AMBIL ps: [Point; 2]) -> I64 begin\n    ps[0] = Point(50, 60);\n    return ps[0].x + ps[1].y;\nend\nfunction main() -> I64 begin\n    let ps: [Point; 2] = [Point(1, 2), Point(3, 4)];\n    return sum(ps) + ps[0].x;\nend\n";
const STRUCT_EXIT: i32 = 55;

const F64: &str = "function keep(AMBIL xs: [F64; 2]) -> [F64; 2] begin\n    return xs;\nend\nfunction main() -> I64 begin\n    let a: [F64; 2] = [1.5, 2.25];\n    let b: [F64; 2] = keep(a);\n    if b[0] == 1.5 begin\n        if b[1] == 2.25 begin\n            return 7;\n        end\n    end\n    return 1;\nend\n";
const F64_EXIT: i32 = 7;

const GENERIC: &str = "function id<T>(x: T) -> T begin\n    return x;\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [1, 2, 3];\n    let b: [I64; 3] = id(a);\n    return b[2];\nend\n";
const GENERIC_EXIT: i32 = 3;

const NESTED_LITERAL: &str = "function main() -> I64 begin\n    let a: [[I64; 2]; 1] = [[1, 2]];\n    let r: [I64; 2] = a[0];\n    return r[0] + r[1] * 10;\nend\n";
// 1 + 2 * 10.
const NESTED_LITERAL_EXIT: i32 = 21;

const ZERO: &str = "function z(AMBIL xs: [I64; 0]) -> I64 begin\n    return 3;\nend\nfunction main() -> I64 begin\n    let a: [I64; 0] = [];\n    return z(a);\nend\n";
const ZERO_EXIT: i32 = 3;

fn literal(values: impl Iterator<Item = String>) -> String {
    format!("[{}]", values.collect::<Vec<_>>().join(", "))
}

/// `[I64; 64]` by value + return.
fn large_i64() -> String {
    let lit = literal((1..=64).map(|v| v.to_string()));
    format!(
        "function total(AMBIL xs: [I64; 64]) -> [I64; 64] begin\n    xs[0] = 1000;\n    return xs;\nend\nfunction main() -> I64 begin\n    let a: [I64; 64] = {lit};\n    let b: [I64; 64] = total(a);\n    return b[0] - 1000 + a[0] + b[63];\nend\n"
    )
}
// 0 + 1 (caller unchanged) + 64.
const LARGE_I64_EXIT: i32 = 65;

/// `[I8; 300]` by value + return.
fn large_i8() -> String {
    let lit = literal((0..300).map(|_| "one".to_string()));
    format!(
        "function f(AMBIL xs: [I8; 300]) -> [I8; 300] begin\n    xs[0] = 5;\n    return xs;\nend\nfunction main() -> I64 begin\n    let one: I8 = 1;\n    let a: [I8; 300] = {lit};\n    let b: [I8; 300] = f(a);\n    let x: I64 = b[0] as I64;\n    let y: I64 = a[0] as I64;\n    let z: I64 = b[299] as I64;\n    return x * 10 + y + z;\nend\n"
    )
}
// 5 * 10 + 1 + 1.
const LARGE_I8_EXIT: i32 = 52;

/// A program with no array parameters, the `nm -u` baseline.
const BASELINE: &str =
    "function main() -> I64 begin\n    let a: [I64; 3] = [1, 2, 3];\n    return a[0];\nend\n";

fn all_programs() -> Vec<(&'static str, String)> {
    vec![
        ("mutation", MUTATION.to_string()),
        ("return", RETURN.to_string()),
        ("nested", NESTED.to_string()),
        ("nested_literal", NESTED_LITERAL.to_string()),
        ("struct", STRUCT.to_string()),
        ("f64", F64.to_string()),
        ("generic", GENERIC.to_string()),
        ("zero", ZERO.to_string()),
        ("large_i64", large_i64()),
        ("large_i8", large_i8()),
    ]
}

// 1. Hosted Linux x86_64 run -------------------------------------------------

#[test]
fn native_by_value_arrays_run_with_hard_coded_results() {
    if !linux_x86_64() {
        return;
    }
    let cases = [
        ("mutation", MUTATION.to_string(), MUTATION_EXIT),
        ("return", RETURN.to_string(), RETURN_EXIT),
        ("nested", NESTED.to_string(), NESTED_EXIT),
        (
            "nested_literal",
            NESTED_LITERAL.to_string(),
            NESTED_LITERAL_EXIT,
        ),
        ("struct", STRUCT.to_string(), STRUCT_EXIT),
        ("f64", F64.to_string(), F64_EXIT),
        ("generic", GENERIC.to_string(), GENERIC_EXIT),
        ("zero", ZERO.to_string(), ZERO_EXIT),
        ("large_i64", large_i64(), LARGE_I64_EXIT),
        ("large_i8", large_i8(), LARGE_I8_EXIT),
    ];
    for (name, source, expected) in cases {
        assert_eq!(run_native(name, &source), expected, "{name}");
    }
}

// 2. IR scan, per target -------------------------------------------------------

#[test]
fn ir_has_no_memcpy_memmove_memset_or_malloc_on_every_target() {
    for (name, source) in all_programs() {
        for target in [None, Some("freestanding"), Some("wasm")] {
            let label = format!("{name}/{}", target.unwrap_or("native"));
            let ir = emit_ir(&format!("ir_{name}"), &source, target);
            assert_no_forbidden(&label, &ir);
        }
    }
}

// 3. Object symbol scan ----------------------------------------------------------

fn undefined_symbols(object: &Path) -> String {
    let nm = Command::new("nm")
        .arg("-u")
        .arg(object)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    String::from_utf8_lossy(&nm.stdout).into_owned()
}

fn compile_object(name: &str, source: &str, target: Option<&str>) -> String {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let object = dir.join("main.o");
    let mut args = vec!["compile", "--object-only"];
    if let Some(target) = target {
        args.extend(["--target", target]);
    } else {
        args.push("--no-optimize");
    }
    args.push("-o");
    let object_str = object.to_str().expect("utf-8 path").to_string();
    args.push(&object_str);
    let output = logicodex(&args, &path);
    assert!(output.status.success(), "{name}: {}", render(&output));
    let symbols = undefined_symbols(&object);
    let _ = fs::remove_dir_all(&dir);
    symbols
}

#[test]
fn freestanding_objects_have_no_undefined_symbols() {
    for (name, source) in all_programs() {
        let symbols = compile_object(&format!("fs_{name}"), &source, Some("freestanding"));
        assert_eq!(
            symbols.trim(),
            "",
            "{name}: freestanding nm -u must be empty"
        );
    }
}

#[test]
fn hosted_objects_gain_no_memory_helper_symbols() {
    if !linux_x86_64() {
        return;
    }
    let baseline = compile_object("host_baseline", BASELINE, None);
    for (name, source) in all_programs() {
        let symbols = compile_object(&format!("host_{name}"), &source, None);
        for helper in ["memcpy", "memmove", "memset"] {
            assert!(
                symbols.contains(helper) <= baseline.contains(helper),
                "{name}: hosted nm -u gained {helper}\n{symbols}"
            );
        }
    }
}

// 4. wasm ------------------------------------------------------------------------

#[test]
fn wasm_compiles_every_program() {
    for (name, source) in all_programs() {
        let ir = emit_ir(&format!("wasm_{name}"), &source, Some("wasm"));
        assert_no_forbidden(name, &ir);
    }
}

// Rejections that stay -----------------------------------------------------------

#[test]
fn text_arrays_are_still_rejected_by_the_gate() {
    let source = "function f(xs: [STR[4]; 2]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n";
    let dir = scratch("text_array");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let text = render(&output);
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("code: UnsupportedConstruct"), "{text}");
    assert!(
        text.contains("Arrays of owned text (STR[N]) are not supported in Stage B"),
        "{text}"
    );
}

#[test]
fn nested_literal_in_typed_initializer_passes_the_gate_but_other_positions_stay_rejected() {
    let dir = scratch("nested_literal_check");
    let path = dir.join("main.ldx");
    fs::write(&path, NESTED_LITERAL).expect("write source");
    let accepted = logicodex(&["check"], &path);
    assert!(accepted.status.success(), "{}", render(&accepted));

    // Outside a typed local initializer, outer and nested literals both stay
    // rejected with the position diagnostic.
    let rejected_sources = [
        "function f(a: [I64; 3]) -> I64 begin\n    return a[0];\nend\nfunction main() -> I64 begin\n    return f([1, 2, 3]);\nend\n",
        "function f(a: [[I64; 2]; 1]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return f([[1, 2]]);\nend\n",
    ];
    for source in rejected_sources {
        fs::write(&path, source).expect("write source");
        let output = logicodex(&["check"], &path);
        let text = render(&output);
        assert!(!output.status.success(), "{text}");
        assert!(
            text.contains("An array literal is only supported as the initializer of a typed local fixed array"),
            "{text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn extern_name_used_as_value_is_the_extern_value_error_not_a_declaration() {
    // Externs are registered as callables only, never as symbols, so a bare
    // extern name cannot reach `declaration_used_as_value`. Since P0-6 a
    // function name is a value; the gate rejects an extern one with LDX-0208.
    let source = "function main() -> I64 begin\n    let f = take;\n    return 0;\nend\nextern \"C\" fn take(x: I32) -> I32;\n";
    let dir = scratch("extern_value");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = logicodex(&["check"], &path);
    let text = render(&output);
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{text}");
    assert!(
        text.contains("LDX-0208") && text.contains("`take`"),
        "{text}"
    );
    assert!(!text.contains("names a declaration"), "{text}");
}

// 5. Structural IR: hidden destination pointer and explicit copy loop --------------

/// The `define` line of `name` in `ir`.
fn define_line<'a>(ir: &'a str, name: &str) -> &'a str {
    let needle = format!("@{name}(");
    ir.lines()
        .find(|line| line.starts_with("define ") && line.contains(&needle))
        .unwrap_or_else(|| panic!("no define for {name}\n{ir}"))
}

/// The body of function `name`: from its `define` line to the closing `}`.
fn function_body<'a>(ir: &'a str, name: &str) -> &'a str {
    let start = ir.find(define_line(ir, name)).expect("define offset");
    let rest = &ir[start..];
    let end = rest.find("\n}\n").expect("function end");
    &rest[..end]
}

/// Explicit copy loops, one per entry of `bounds` (outermost first for nested
/// arrays): condition/body/exit blocks, a zero-based phi induction variable,
/// an `icmp ult` against the bound, a conditional back edge and a `+ 1`
/// increment. LLVM may rename values (`%acopy_i4`) or add strength-reduced
/// pointer phis, so the induction variable is matched by prefix.
fn assert_copy_loop(label: &str, body: &str, bounds: &[u64]) {
    for block in ["acopy.cond", "acopy.body", "acopy.exit"] {
        assert!(body.contains(block), "{label}: no {block} block\n{body}");
    }
    let count = |pred: &dyn Fn(&str) -> bool| body.lines().filter(|l| pred(l)).count();
    let phis = count(&|l| l.contains("%acopy_i") && l.contains("= phi i64 [ 0, %"));
    assert!(
        phis >= bounds.len(),
        "{label}: {phis} zero-based phi(s)\n{body}"
    );
    let increments = count(&|l| {
        l.trim_start().starts_with("%acopy_next")
            && l.contains("= add i64 %acopy_i")
            && l.trim_end().ends_with(", 1")
    });
    assert!(
        increments >= bounds.len(),
        "{label}: {increments} increment(s)\n{body}"
    );
    let back_edges = count(&|l| l.contains("br i1 %acopy_more"));
    assert!(
        back_edges >= bounds.len(),
        "{label}: {back_edges} conditional branch(es)\n{body}"
    );
    for bound in bounds {
        assert!(
            body.lines().any(|l| l.contains("= icmp ult i64 %acopy_i")
                && l.trim_end().ends_with(&format!(", {bound}"))),
            "{label}: no `ult` bound of {bound}\n{body}"
        );
    }
    // The element move is an explicit load/store pair, not a bulk intrinsic.
    assert!(
        body.lines().any(|l| l.contains("%acopy_v = load"))
            && body
                .lines()
                .any(|l| l.contains("store ") && l.contains("%acopy_v")),
        "{label}: no element load/store\n{body}"
    );
}

#[test]
fn ir_pins_hidden_destination_pointer_signatures_and_call_sites() {
    let source = "function bump(AMBIL xs: [I64; 3]) -> I64 begin\n    xs[0] = 100;\n    return xs[0] + xs[2];\nend\nfunction make() -> [I64; 3] begin\n    let r: [I64; 3] = [4, 5, 6];\n    return r;\nend\nfunction mix(k: I64, AMBIL xs: [I64; 2]) -> [I64; 2] begin\n    xs[0] = k;\n    return xs;\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [1, 2, 3];\n    let q: [I64; 3] = make();\n    let m: [I64; 2] = [8, 9];\n    let n: [I64; 2] = mix(7, m);\n    return bump(a) + q[0] + n[0];\nend\n";
    for target in [None, Some("freestanding"), Some("wasm")] {
        let label = target.unwrap_or("native");
        // Only a linked native program hides its functions.
        let define = match target {
            None => "define internal",
            Some(_) => "define",
        };
        let ir = emit_ir("abi_pin", source, target);

        // Array parameter: one `ptr`, no aggregate by value; scalar return.
        let bump = define_line(&ir, "bump");
        assert!(
            bump.starts_with(&format!("{define} i64 @bump(ptr %0)")),
            "{label}: {bump}"
        );
        // Array return: void, hidden destination pointer first.
        let make = define_line(&ir, "make");
        assert!(
            make.starts_with(&format!("{define} void @make(ptr %0)")),
            "{label}: {make}"
        );
        // Hidden destination precedes the declared parameters, which keep their order.
        let mix = define_line(&ir, "mix");
        assert!(
            mix.starts_with(&format!("{define} void @mix(ptr %0, i64 %1, ptr %2)")),
            "{label}: {mix}"
        );
        for line in [bump, make, mix] {
            assert!(
                !line.contains("[3 x i64]") && !line.contains("[2 x i64]"),
                "{label}: {line}"
            );
        }

        // Call sites: hidden buffer first for returns, plain pointer argument for params.
        let main_body = function_body(&ir, "main");
        assert!(
            main_body.contains("call void @make(ptr %array_ret_buf)"),
            "{label}: {main_body}"
        );
        assert!(
            main_body.contains("call void @mix(ptr %array_ret_buf")
                && main_body.contains(", i64 7, ptr "),
            "{label}: {main_body}"
        );
        assert!(
            main_body.contains("call i64 @bump(ptr "),
            "{label}: {main_body}"
        );
        assert!(
            main_body.contains("%array_ret_buf") && main_body.contains("alloca [3 x i64]"),
            "{label}: {main_body}"
        );
    }
}

#[test]
fn ir_uses_an_explicit_loop_for_every_array_copy() {
    // (program, function holding the copy, trip count)
    let by_value = "function bump(AMBIL xs: [I64; 3]) -> I64 begin\n    xs[0] = 100;\n    return xs[0];\nend\nfunction main() -> I64 begin\n    let a: [I64; 3] = [1, 2, 3];\n    return bump(a);\nend\n";
    let returned = "function make() -> [I64; 3] begin\n    let r: [I64; 3] = [4, 5, 6];\n    return r;\nend\nfunction main() -> I64 begin\n    let q: [I64; 3] = make();\n    return q[0];\nend\n";
    let nested = "function pick(AMBIL g: [[I8; 4]; 3]) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    let one: I8 = 1;\n    let p: [I8; 4] = [one, one, one, one];\n    let g: [[I8; 4]; 3] = [p, p, p];\n    return pick(g);\nend\n";
    let large = large_i64();
    let large_i8_src = large_i8();
    let cases: [(&str, &str, &str, &[u64]); 6] = [
        ("param", by_value, "bump", &[3]),
        ("return", returned, "make", &[3]),
        ("nested_param", nested, "pick", &[3, 4]),
        ("nested_elem", nested, "main", &[4]),
        ("large_i64", &large, "total", &[64]),
        ("large_i8", &large_i8_src, "f", &[300]),
    ];
    for (label, source, function, bounds) in cases {
        for target in [None, Some("freestanding"), Some("wasm")] {
            let label = format!("{label}/{}", target.unwrap_or("native"));
            let ir = emit_ir("copy_loop", source, target);
            assert_no_forbidden(&label, &ir);
            assert_copy_loop(&label, function_body(&ir, function), bounds);
        }
    }

    // A zero-length array copy is a loop with a zero bound, never a bulk copy.
    let ir = emit_ir("copy_loop_zero", ZERO, None);
    assert_no_forbidden("zero", &ir);
    assert_copy_loop("zero", function_body(&ir, "z"), &[0]);
}

#[test]
fn deeply_nested_text_arrays_are_rejected_at_any_depth() {
    // Deeper than any fixed traversal bound: the rejection must not lapse.
    for depth in [3usize, 17, 40] {
        let ty = format!("{}STR[4]{}", "[".repeat(depth), "; 1]".repeat(depth));
        let source = format!(
            "function f(xs: {ty}) -> I64 begin\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        );
        let dir = scratch("deep_text_array");
        let path = dir.join("main.ldx");
        fs::write(&path, source).expect("write source");
        let output = logicodex(&["check"], &path);
        let text = render(&output);
        let _ = fs::remove_dir_all(&dir);
        assert!(!output.status.success(), "depth {depth}: {text}");
        assert!(
            text.contains("Arrays of owned text (STR[N]) are not supported in Stage B"),
            "depth {depth}: {text}"
        );
    }
}
