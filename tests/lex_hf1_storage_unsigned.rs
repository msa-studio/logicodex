//! LEX-HF-1 (`OD-LEX-BC-02` section 2.2): Unit storage width (DF-8) and
//! unsigned operations (DF-1), observed through the production CLI.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Native compile + run: (IR text, stdout, exit code; `None` when killed by a signal).
fn run_native(name: &str, source: &str) -> (String, String, Option<i32>) {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "logicodex_lexhf1_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--emit-ir"])
        .arg(&path)
        .output()
        .expect("run logicodex");
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let ir = fs::read_to_string(dir.join("main.ll")).expect("read IR");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&run.stdout).into_owned();
    (ir, stdout, run.status.code())
}

// DF-8: Unit storage width ---------------------------------------------------------

/// Bit width of the slot an `alloca` or aggregate type starts with, or of field
/// `index` of a struct: `i8`, `[4 x i8]`, `{ i8, i16 }`.
fn slot_bits(ty: &str, index: usize) -> Option<u32> {
    let ty = ty.trim();
    if let Some(fields) = ty.strip_prefix("{ ") {
        return slot_bits(fields.split(", ").nth(index)?.trim_end_matches(" }"), 0);
    }
    if let Some(array) = ty.strip_prefix('[') {
        return slot_bits(array.split_once(" x ")?.1.strip_suffix(']')?, 0);
    }
    ty.strip_prefix('i')?.parse().ok()
}

/// Every integer store whose slot is visible in the IR fits that slot. Stores
/// through `inttoptr` carry no slot type; the run result covers those.
fn assert_no_store_wider_than_slot(name: &str, ir: &str) {
    let mut slots: HashMap<&str, u32> = HashMap::new();
    let mut opaque: Vec<&str> = Vec::new();
    let mut sizes: HashMap<&str, u32> = HashMap::new();
    let mut checked = 0;
    for line in ir.lines().map(str::trim) {
        if line.starts_with("define ") {
            slots.clear();
            opaque.clear();
            sizes.clear();
        } else if let Some(store) = line.strip_prefix("store i") {
            let mut parts = store.split(", ");
            let value = parts.next().expect("store value");
            let bits: u32 = value
                .split(' ')
                .next()
                .and_then(|b| b.parse().ok())
                .expect("store width");
            let ptr = parts
                .next()
                .expect("store pointer")
                .trim_start_matches("ptr ");
            if let Some(slot) = slots.get(ptr) {
                assert!(
                    bits <= *slot,
                    "{name}: i{bits} store into i{slot} slot: `{line}`\n{ir}"
                );
                checked += 1;
            } else {
                assert!(
                    opaque.contains(&ptr),
                    "{name}: unresolved store pointer: `{line}`\n{ir}"
                );
            }
        } else if let Some((result, rhs)) = line.split_once(" = ") {
            if let Some(alloca) = rhs.strip_prefix("alloca ") {
                let ty = alloca.rsplit_once(", align").map_or(alloca, |p| p.0);
                if let Some(bits) = slot_bits(ty, 0) {
                    slots.insert(result, bits);
                }
                let fields = (0..).map_while(|i| slot_bits(ty, i));
                if let Some(fields) = ty.strip_prefix("{ ").map(|_| fields) {
                    sizes.insert(result, fields.sum::<u32>());
                }
            } else if rhs.starts_with("getelementptr ") {
                let (head, indices) = rhs.split_once(", ptr ").expect("gep");
                let ty = &head[head.find(['{', '[']).unwrap_or(head.len())..];
                let index = indices
                    .rsplit(' ')
                    .next()
                    .and_then(|i| i.parse().ok())
                    .unwrap_or(0);
                // A byte offset into an aggregate leaves the rest of it.
                if head.ends_with(" i8") {
                    // The base name may hold a comma (`Result<Unit,I64>`).
                    let (base, offset) = indices.rsplit_once(", i64 ").expect("byte gep");
                    if let Some(size) = sizes.get(base) {
                        let offset: u32 = offset.parse().expect("offset");
                        slots.insert(result, size.saturating_sub(offset * 8));
                    }
                } else if let Some(bits) = slot_bits(ty, index) {
                    slots.insert(result, bits);
                }
            } else if let Some(cast) = rhs.strip_prefix("bitcast ptr ") {
                let source = cast.split(' ').next().expect("bitcast source");
                match slots.get(source).copied() {
                    Some(bits) => {
                        slots.insert(result, bits);
                    }
                    None => opaque.push(result),
                }
            } else if rhs.starts_with("inttoptr ") {
                opaque.push(result);
            }
        }
    }
    assert!(checked > 0, "{name}: no store was checked\n{ir}");
}

const UNIT_FN: &str = "function u() begin\n    print 1;\nend\n";

fn check_unit_program(name: &str, body: &str, expected_exit: i32) {
    let (ir, _, code) = run_native(name, &format!("{UNIT_FN}{body}"));
    assert_no_store_wider_than_slot(name, &ir);
    assert_eq!(code, Some(expected_exit), "{name}\n{ir}");
}

#[test]
fn unit_local_and_reassignment_stay_inside_their_slot() {
    check_unit_program(
        "unit_local",
        "function main() -> I64 begin\n    let s = u();\n    let t = s;\n    s = u();\n    t = s;\n    return 7;\nend\n",
        7,
    );
}

#[test]
fn unit_array_elements_stay_inside_their_slot() {
    check_unit_program(
        "unit_array",
        "function main() -> I64 begin\n    let xs = [u(), u()];\n    xs[1] = u();\n    let y = xs[1];\n    return 7;\nend\n",
        7,
    );
}

#[test]
fn unit_struct_field_does_not_overwrite_its_neighbour() {
    check_unit_program(
        "unit_field",
        "struct S begin\n    e: Unit;\n    k: U8;\nend\nfunction main() -> I64 begin\n    let s: S = S(u(), 4u8);\n    s.e = u();\n    return s.k as I64;\nend\n",
        4,
    );
}

#[test]
fn unit_argument_and_enum_payload_stay_inside_their_slot() {
    check_unit_program(
        "unit_arg_payload",
        "function k(a: Unit) -> I64 begin\n    return 7;\nend\nfunction main() -> I64 begin\n    let z = Some(u());\n    let r: Result<Unit, I64> = Ok(u());\n    return k(u());\nend\n",
        7,
    );
}

// DF-1: reproduced U64 cases -------------------------------------------------------

#[test]
fn u64_above_i64_max_compares_divides_shifts_and_prints_unsigned() {
    let source = "function main() -> I64 begin\n    let a: U64 = 18446744073709551608u64;\n    let b: U64 = 7u64;\n    print a;\n    print b < a;\n    print a / b;\n    print a % b;\n    print a >> 1u64;\n    return 0;\nend\n";
    let (_, stdout, code) = run_native("u64_repro", source);
    assert_eq!(code, Some(0));
    assert_eq!(
        stdout.split_whitespace().collect::<Vec<_>>(),
        [
            "18446744073709551608",
            "1",
            "2635249153387078801",
            "1",
            "9223372036854775804",
        ]
    );
}

// DF-1: model matrix over every integer type ---------------------------------------

const WIDTHS: [(&str, u32, bool); 8] = [
    ("I8", 8, true),
    ("U8", 8, false),
    ("I16", 16, true),
    ("U16", 16, false),
    ("I32", 32, true),
    ("U32", 32, false),
    ("I64", 64, true),
    ("U64", 64, false),
];

/// (operator, generic function name, result is Bool)
const OPS: [(&str, &str, bool); 9] = [
    ("==", "op_eq", true),
    ("!=", "op_ne", true),
    ("<", "op_lt", true),
    ("<=", "op_le", true),
    (">", "op_gt", true),
    (">=", "op_ge", true),
    ("/", "op_div", false),
    ("%", "op_rem", false),
    (">>", "op_shr", false),
];

#[derive(Clone, Copy, Debug)]
enum Path {
    Constant,
    Local,
    Parameter,
    Generic,
}

/// The values 0, 1, 2^(w-1)-1, 2^(w-1) and MAX as bit patterns of the type.
fn boundaries(bits: u32, signed: bool) -> [i128; 5] {
    let half = 1i128 << (bits - 1);
    [0, 1, half - 1, half, 2 * half - 1].map(|v| if signed && v >= half { v - 2 * half } else { v })
}

/// (operator index, left, right, expected). Zero divisors, `MIN / -1` and shift
/// counts outside `0..w` belong to LEX-HF-2 and are not generated.
fn cases(bits: u32, signed: bool) -> Vec<(usize, i128, i128, i128)> {
    let values = boundaries(bits, signed);
    let min = -(1i128 << (bits - 1));
    let mut out = Vec::new();
    for (index, (op, _, _)) in OPS.iter().enumerate() {
        let rights = if *op == ">>" {
            vec![0, 1, i128::from(bits - 1)]
        } else {
            values.to_vec()
        };
        for a in values {
            for &b in &rights {
                let expected = match *op {
                    "==" => i128::from(a == b),
                    "!=" => i128::from(a != b),
                    "<" => i128::from(a < b),
                    "<=" => i128::from(a <= b),
                    ">" => i128::from(a > b),
                    ">=" => i128::from(a >= b),
                    "/" | "%" if b == 0 || (signed && a == min && b == -1) => continue,
                    "/" => a / b,
                    "%" => a % b,
                    _ => a >> b,
                };
                out.push((index, a, b, expected));
            }
        }
    }
    out
}

fn program(ty: &str, path: Path, cases: &[(usize, i128, i128, i128)]) -> String {
    let lit = |v: i128| format!("{v}{}", ty.to_lowercase());
    let mut functions = String::new();
    let mut main = String::new();
    let (generics, operand) = match path {
        Path::Parameter => ("", ty),
        Path::Generic => ("<T>", "T"),
        Path::Constant | Path::Local => ("", ""),
    };
    if !operand.is_empty() {
        for (op, name, is_bool) in OPS {
            let ret = if is_bool { "Bool" } else { operand };
            let _ = write!(
                functions,
                "function {name}{generics}(a: {operand}, b: {operand}) -> {ret} begin\n    return a {op} b;\nend\n"
            );
        }
    }
    for (i, &(op, a, b, _)) in cases.iter().enumerate() {
        let (symbol, name, _) = OPS[op];
        let (a, b) = (lit(a), lit(b));
        let _ = match path {
            Path::Constant => writeln!(main, "    print {a} {symbol} {b};"),
            Path::Local => writeln!(
                main,
                "    let a{i}: {ty} = {a};\n    let b{i}: {ty} = {b};\n    print a{i} {symbol} b{i};"
            ),
            Path::Parameter | Path::Generic => writeln!(
                main,
                "    let a{i}: {ty} = {a};\n    let b{i}: {ty} = {b};\n    print {name}(a{i}, b{i});"
            ),
        };
    }
    format!("{functions}function main() -> I64 begin\n{main}    return 0;\nend\n")
}

/// Runs all eight types through one operand path and reports every wrong result.
fn check_path(path: Path) {
    let mut failures = String::new();
    for (ty, bits, signed) in WIDTHS {
        let cases = cases(bits, signed);
        let source = program(ty, path, &cases);
        let (_, stdout, code) = run_native(&format!("matrix_{path:?}_{ty}"), &source);
        let got: Vec<&str> = stdout.split_whitespace().collect();
        if code != Some(0) || got.len() != cases.len() {
            let _ = writeln!(
                failures,
                "{ty}: exit {code:?}, {} of {} results",
                got.len(),
                cases.len()
            );
            continue;
        }
        let wrong: Vec<String> = cases
            .iter()
            .zip(&got)
            .filter(|((_, _, _, want), got)| want.to_string() != **got)
            .map(|(&(op, a, b, want), got)| format!("{a} {} {b} = {got}, want {want}", OPS[op].0))
            .collect();
        if !wrong.is_empty() {
            let _ = writeln!(
                failures,
                "{ty}: {} of {} wrong, e.g. {}",
                wrong.len(),
                cases.len(),
                wrong[..wrong.len().min(4)].join("; ")
            );
        }
    }
    assert!(failures.is_empty(), "{path:?} path:\n{failures}");
}

#[test]
fn integer_boundary_matrix_on_constants() {
    check_path(Path::Constant);
}

#[test]
fn integer_boundary_matrix_on_locals() {
    check_path(Path::Local);
}

#[test]
fn integer_boundary_matrix_on_parameters() {
    check_path(Path::Parameter);
}

#[test]
fn integer_boundary_matrix_through_generics() {
    check_path(Path::Generic);
}
