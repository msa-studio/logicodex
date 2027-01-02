//! NR-2 M1 (PR-05) pin: byte-identical `semantic_gate` diagnostics and span recovery.
//!
//! Written before any message moved out of `src/semantic_gate.rs`. Each case runs
//! the production `check` CLI and compares stdout and stderr exactly, including the
//! recovered (or still unknown, `0:0:0-0:0`) primary span. `main.rs` span recovery
//! still reads message prose, so a wording change shows up here first.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct Case {
    name: &'static str,
    source: &'static str,
    stdout: &'static str,
    stderr: &'static str,
}

fn run(case: &Case) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "ldx_nr2_m1_pin_{}_{}",
        case.name,
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("main.ldx");
    fs::write(&path, case.source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .env(
            "LOGICODEX_STD",
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib"),
        )
        .arg("check")
        .arg(&path)
        .output()
        .expect("spawn check");
    let _ = fs::remove_dir_all(&dir);
    assert!(
        !output.status.success(),
        "{}: expected rejection",
        case.name
    );
    let stdout =
        String::from_utf8_lossy(&output.stdout).replace(&*path.to_string_lossy(), "<FILE>");
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr))
        .replace(&*path.to_string_lossy(), "<FILE>");
    assert_eq!(stdout, case.stdout, "{}: stdout drifted", case.name);
    assert_eq!(stderr, case.stderr, "{}: stderr drifted", case.name);
}

const CASES: &[Case] = &[
    Case {
        name: "arg",
        source: r#"function add(a: I64, b: I64) -> I64 begin
    return a + b;
end

function main() -> I64 begin
    return add(1, "wrong");
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:6:19-6:24
Ralat: Jenis argumen fungsi `add` tidak sepadan pada argumen 2: dijangka I64, diterima STR / Error: Function `add` argument 2 type mismatch: expected I64, got STR
"#,
    },
    Case {
        name: "argcount",
        source: r#"function add(a: I64, b: I64) -> I64 begin
    return a + b;
end

function main() -> I64 begin
    return add(1);
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:6:12-6:18
Ralat: Bilangan argumen fungsi `add` tidak sepadan: dijangka 2, diterima 1 / Error: Function `add` argument count mismatch: expected 2, got 1
"#,
    },
    Case {
        name: "arrlit",
        source: r#"function main() -> I64 begin
    let a: [I64; 2] = [1, true];
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:27-2:31
Ralat: Jenis elemen literal tatasusunan tidak sepadan pada elemen 2: dijangka I64, diterima Bool / Error: Array literal element 2 type mismatch: expected I64, got Bool
"#,
    },
    Case {
        name: "assign",
        source: r#"function main() -> I64 begin
    let x: I64 = 1;
    x = "s";
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:3:5-3:13
Ralat: Jenis tugasan tidak sepadan: dijangka I64, diterima STR / Error: Assignment type mismatch: expected I64, got STR
"#,
    },
    Case {
        name: "assigntgt",
        source: r#"function main() -> I64 begin
    1 = 2;
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:6
Ralat: Sasaran tugasan tidak boleh ditulis: literal / Error: Assignment target is not writable: literal
"#,
    },
    Case {
        name: "bind",
        source: r#"function main() -> I64 begin
    let x: I64 = "hello";
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:26
Ralat: Jenis ikatan tidak sepadan: dijangka I64, diterima STR / Error: Binding type mismatch: expected I64, got STR
"#,
    },
    Case {
        name: "binop",
        source: r#"function main() -> I64 begin
    return 1 + true;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:21
Ralat: Jenis operand operator binari tidak sah: dijangka integer, diterima I64 dan Bool / Error: Invalid binary operator operand types: expected integer, got I64 and Bool
code: TypeMismatch
span: main.ldx:2:5-2:21
Ralat: Jenis pulangan tidak sepadan: dijangka I64, diterima Bool / Error: Return type mismatch: expected I64, got Bool
"#,
    },
    Case {
        name: "brk",
        source: r#"function main() -> I64 begin
    break;
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: UnsafeBoundaryViolation
span: main.ldx:2:5-2:11
Ralat: Kawalan gelung digunakan di luar gelung / Error: Loop control used outside a loop
"#,
    },
    Case {
        name: "cond",
        source: r#"function main() -> I64 begin
    if 1 begin
        return 1;
    end
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:8-2:9
Ralat: Jenis syarat if tidak sepadan: dijangka Bool, diterima I64 / Error: if condition type mismatch: expected Bool, got I64
"#,
    },
    Case {
        name: "div",
        source: r#"function main() -> I64 begin
    return 1 / 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: DivisionByZero
span: main.ldx:2:5-2:18
Ralat: Pembahagian dengan sifar / Error: Division by zero
"#,
    },
    Case {
        name: "dup",
        source: r#"function f() -> I64 begin
    return 1;
end
function f() -> I64 begin
    return 2;
end
function main() -> I64 begin
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: DuplicateDefinition
span: main.ldx:4:1-4:26
Ralat: Fungsi 'f' ditakrif lebih daripada sekali / Error: Function 'f' is defined more than once
"#,
    },
    Case {
        name: "dupfld",
        source: r#"struct R begin
    x: I64;
    x: I64;
end
function main() -> I64 begin
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: LayoutError
span: main.ldx:1:1-4:4
Ralat: Medan struct `x` diisytihar lebih daripada sekali dalam `R` / Error: Struct field `x` is declared more than once in `R`
"#,
    },
    Case {
        name: "field",
        source: r#"struct P begin
    x: I64;
end
function main() -> I64 begin
    let p: P = P(1);
    return p.y;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:6:5-6:16
Ralat: Medan struct `y` tidak ditemui pada P / Error: Struct field `y` was not found on P
code: TypeMismatch
span: main.ldx:6:5-6:16
Ralat: Jenis pulangan tidak diketahui / Error: Return type is unknown
"#,
    },
    Case {
        name: "fieldbase",
        source: r#"function main() -> I64 begin
    let a: I64 = 1;
    return a.y;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:3:5-3:16
Ralat: Asas akses medan mesti struct, diterima I64 / Error: Field access base must be a struct, got I64
code: TypeMismatch
span: main.ldx:3:5-3:16
Ralat: Jenis pulangan tidak diketahui / Error: Return type is unknown
"#,
    },
    Case {
        name: "idx",
        source: r#"function main() -> I64 begin
    let a: [I64; 2] = [1, 2];
    return a[true];
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:3:5-3:20
Ralat: Indeks tatasusunan mesti integer, diterima Bool / Error: Array index must be an integer, got Bool
"#,
    },
    Case {
        name: "idxoob",
        source: r#"function main() -> I64 begin
    let a: [I64; 2] = [1, 2];
    return a[5];
end
"#,
        stdout: r#""#,
        stderr: r#"code: IndexOutOfBounds
span: main.ldx:3:5-3:17
Ralat: Indeks tatasusunan 5 di luar had untuk tatasusunan panjang 2 / Error: Array index 5 is out of bounds for array of length 2
"#,
    },
    Case {
        name: "noret",
        source: r#"function foo() -> I64 begin
    let x = 1;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:1:1-1:28
Ralat: Fungsi yang memulangkan I64 mesti mempunyai laluan return yang dijamin / Error: Function returning I64 must have a guaranteed return path
"#,
    },
    Case {
        name: "recst",
        source: r#"struct R begin
    x: R;
end
function main() -> I64 begin
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"Error: Program ini mempunyai ralat: / The program has errors:
code: LDX-0096
span: main.ldx:1:1-3:4
Ralat: Struct `R` mengandungi medan rekursif by-value `x` / Error: Struct `R` contains recursive by-value field `x`
"#,
    },
    Case {
        name: "ret",
        source: r#"function main() -> I64 begin
    return "x";
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:16
Ralat: Jenis pulangan tidak sepadan: dijangka I64, diterima STR / Error: Return type mismatch: expected I64, got STR
"#,
    },
    Case {
        name: "selfidx",
        source: r#"function main() -> I64 begin
    let a: I64 = 1;
    return a[0];
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:3:5-3:17
Ralat: Asas indeks mesti tatasusunan tetap, diterima I64 / Error: Index base must be a fixed array, got I64
"#,
    },
    Case {
        name: "strbig",
        source: r#"function main() -> I64 begin
    let s: STR[2] = "abcdef";
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TextLiteralExceedsCapacity
span: main.ldx:2:21-2:27
Ralat: Literal teks (6 bait) melebihi kapasiti STR[2] / Error: Text literal (6 bytes) exceeds the STR[2] capacity
"#,
    },
    Case {
        name: "strcap0",
        source: r#"function main() -> I64 begin
    let s: STR[0] = "";
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TextCapacityInvalid
span: main.ldx:2:5-2:24
Ralat: Kapasiti teks mestilah literal integer antara 1 dan 4096 / Error: Text capacity must be an integer literal between 1 and 4096
"#,
    },
    Case {
        name: "tlenarg",
        source: r#"function main() -> I64 begin
    let s: STR[8] = "ab";
    return text_len(s, s);
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:3:12-3:26
Ralat: Bilangan argumen fungsi `text_len` tidak sepadan: dijangka 1, diterima 2 / Error: Function `text_len` argument count mismatch: expected 1, got 2
"#,
    },
    Case {
        name: "tlenbad",
        source: r#"function main() -> I64 begin
    return text_len(1);
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:21-2:22
Ralat: Argumen 1 bagi `text_len` mestilah teks bermilik STR[N], diterima I64 / Error: Argument 1 of `text_len` must be owned text STR[N], got I64
"#,
    },
    Case {
        name: "unitret",
        source: r#"function f() begin
    return 1;
end
function main() -> I64 begin
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:14
Ralat: Fungsi Unit tidak boleh memulangkan nilai jenis I64 / Error: Unit function cannot return a value of type I64
"#,
    },
    Case {
        name: "unop",
        source: r#"function main() -> I64 begin
    return -true;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:5-2:18
Ralat: Jenis operand operator unari tidak sah: dijangka numerik, diterima Bool / Error: Invalid unary operator operand type: expected numeric, got Bool
code: TypeMismatch
span: main.ldx:2:5-2:18
Ralat: Jenis pulangan tidak sepadan: dijangka I64, diterima Bool / Error: Return type mismatch: expected I64, got Bool
"#,
    },
    Case {
        name: "whilec",
        source: r#"function main() -> I64 begin
    while 1 begin
        return 1;
    end
    return 0;
end
"#,
        stdout: r#""#,
        stderr: r#"code: TypeMismatch
span: main.ldx:2:11-2:12
Ralat: Jenis syarat while tidak sepadan: dijangka Bool, diterima I64 / Error: while condition type mismatch: expected Bool, got I64
"#,
    },
];

#[test]
fn semantic_gate_diagnostics_and_spans_are_pinned() {
    for case in CASES {
        run(case);
    }
}

/// These cases had no position before Card 10; keep the real one pinned.
#[test]
fn former_unknown_span_cases_keep_their_position() {
    for name in ["whilec", "strcap0"] {
        let case = CASES.iter().find(|c| c.name == name).expect("case");
        assert!(!case.stderr.contains(":0:0-0:0"), "{name}");
        run(case);
    }
}
