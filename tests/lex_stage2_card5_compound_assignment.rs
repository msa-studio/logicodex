//! LEX-BC Stage 2 Card 5: `+= -= *= /= %= &= |= ^= <<= >>=`. Each gives the
//! result of its long form; the value runs before the index, and both run once.

use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, PartialEq)]
enum Outcome {
    /// Compile-time rejection: the diagnostic text.
    Rejected(String),
    /// Exit code, stdout, stderr.
    Ran(Option<i32>, String, String),
}

/// Compiles `main` (plus an optional `ops` module) and runs it.
fn build(name: &str, main: &str, module: Option<&str>) -> Outcome {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ldx_compound_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    std::fs::write(dir.join("main.ldx"), main).expect("write source");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg("compile")
        .arg(dir.join("main.ldx"))
        .output()
        .expect("compile project");
    let outcome = if compile.status.success() {
        let run = Command::new(dir.join("main"))
            .output()
            .expect("run project");
        Outcome::Ran(
            run.status.code(),
            String::from_utf8_lossy(&run.stdout).into_owned(),
            String::from_utf8_lossy(&run.stderr).into_owned(),
        )
    } else {
        Outcome::Rejected(String::from_utf8_lossy(&compile.stderr).into_owned())
    };
    let _ = std::fs::remove_dir_all(&dir);
    outcome
}

fn stdout(name: &str, main: &str, module: Option<&str>) -> String {
    match build(name, main, module) {
        Outcome::Ran(Some(0), out, _) => out,
        other => panic!("{main}\n{module:?}\n{other:?}"),
    }
}

/// `code: X` lines of a rejection; spans differ between the two forms.
fn codes(name: &str, source: &str) -> Vec<String> {
    match build(name, source, None) {
        Outcome::Rejected(text) => {
            let found: Vec<String> = text
                .lines()
                .filter(|line| line.starts_with("code:") || line.starts_with("Ralat:"))
                .map(str::to_string)
                .collect();
            assert!(!found.is_empty(), "no diagnostic: {text}");
            found
        }
        other => panic!("accepted: {source}\n{other:?}"),
    }
}

/// `xor` has no short form (`OD-SYNTAX-01`).
const OPERATORS: [&str; 9] = ["+", "-", "*", "/", "%", "&", "|", "<<", ">>"];

#[test]
fn every_operator_matches_its_long_form() {
    for (ty, start, by) in [("I64", "-97", "3"), ("U8", "200", "3")] {
        let (mut short, mut long) = (String::new(), String::new());
        for (i, op) in OPERATORS.iter().enumerate() {
            let head = format!(
                "let x{i}: {ty} = {start};\nlet a{i}: [{ty}; 2] = [{start}, {start}];\nlet n{i}: {ty} = {by};\n"
            );
            let tail = format!("print(x{i});\nprint(a{i}[1]);\n");
            short += &format!("{head}x{i} {op}= n{i};\na{i}[1] {op}= {by};\n{tail}");
            long += &format!("{head}x{i} = x{i} {op} n{i};\na{i}[1] = a{i}[1] {op} {by};\n{tail}");
        }
        assert_eq!(
            stdout(&format!("short_{ty}"), &short, None),
            stdout(&format!("long_{ty}"), &long, None),
        );
    }
}

#[test]
fn floats_and_expression_values_match_the_long_form() {
    let short = "let f: F64 = 1.5;\nf += 2.25;\nf /= 0.5;\nprint(f as i64);\nlet x: U8 = 5;\nx *= 2 + 3;\nprint(x);\n";
    let long = "let f: F64 = 1.5;\nf = f + 2.25;\nf = f / 0.5;\nprint(f as i64);\nlet x: U8 = 5;\nx = x * (2 + 3);\nprint(x);\n";
    assert_eq!(
        stdout("float_short", short, None),
        stdout("float_long", long, None)
    );
}

const TRACE: &str = "function idx() -> I64 begin print(\"idx\"); return 1; end\n\
function val() -> I64 begin print(\"val\"); return 5; end\n";

#[test]
fn value_runs_before_index_and_each_runs_once() {
    let source = format!(
        "{TRACE}let a: [I64; 3] = [10, 20, 30];\na[idx()] += val();\nprint(a[1]);\na[idx()] -= 1;\nprint(a[1]);\n"
    );
    assert_eq!(stdout("order", &source, None), "val\nidx\n25\nidx\n24\n");
}

#[test]
fn value_is_read_before_the_index_can_change_it() {
    let source = "function bump(INOUT n: I64) -> I64 begin n += 100; return 0; end\n\
let n: I64 = 1;\nlet a: [I64; 2] = [0, 0];\na[bump(n)] += n;\nprint(a[0]);\nprint(n);\n";
    assert_eq!(stdout("held_value", source, None), "1\n101\n");
}

#[test]
fn runtime_errors_are_the_existing_ones() {
    let array = "let a: [I64; 3] = [1, 2, 3];\n";
    let n = "let n: I64 = 7;\n";
    for (id, short, long) in [
        (
            "oob",
            format!("{array}a[9] += 1;\n"),
            format!("{array}let i: I64 = 9;\na[i] = a[i] + 1;\n"),
        ),
        (
            "oob_negative",
            format!("{array}a[-1] += 1;\n"),
            format!("{array}let i: I64 = -1;\na[i] = a[i] + 1;\n"),
        ),
        (
            "div",
            format!("{n}n /= 0;\n"),
            format!("{n}let z: I64 = 0;\nn = n / z;\n"),
        ),
        (
            "rem",
            format!("{n}n %= 0;\n"),
            format!("{n}let z: I64 = 0;\nn = n % z;\n"),
        ),
        (
            "div_u8",
            "let n: U8 = 7;\nn /= 0;\n".to_string(),
            "let n: U8 = 7;\nlet z: U8 = 0;\nn = n / z;\n".to_string(),
        ),
    ] {
        let expected = build(&format!("{id}_long"), &long, None);
        assert!(
            matches!(&expected, Outcome::Ran(Some(code), _, _) if *code != 0),
            "{id}: {expected:?}"
        );
        assert_eq!(
            build(&format!("{id}_short"), &short, None),
            expected,
            "{id}"
        );
    }
}

#[test]
fn fields_and_inout_parameters_work() {
    let source = "struct P begin x: U8; end\n\
function add(INOUT n: I64, INOUT p: P) -> I64 begin n += 2; p.x += 1; return 0; end\n\
let p: P = P(250);\np.x += 1;\nlet n: I64 = 40;\nlet r: I64 = add(n, p);\n\
print(n);\nprint(p.x);\n";
    let long = source
        .replace("n += 2", "n = n + 2")
        .replace("p.x += 1", "p.x = p.x + 1");
    assert_eq!(
        stdout("field_short", source, None),
        stdout("field_long", &long, None)
    );
}

#[test]
fn plain_field_and_inout_values() {
    let source = "struct P begin x: I64; end\n\
function add(INOUT n: I64, INOUT p: P) -> I64 begin n += 2; p.x += 3; return 0; end\n\
let p: P = P(1);\nlet n: I64 = 40;\nlet r: I64 = add(n, p);\np.x *= 10;\nprint(n);\nprint(p.x);\n";
    assert_eq!(stdout("inout_values", source, None), "42\n40\n");
}

#[test]
fn constants_and_wrong_types_are_rejected_like_the_long_form() {
    for (id, head, target, op, value) in [
        ("const", "const C: I64 = 1;\n", "C", "+", "1"),
        (
            "const_var",
            "const C: I64 = 1;\nlet y: I64 = 2;\n",
            "C",
            "+",
            "y",
        ),
        ("bool_value", "let x: I64 = 1;\n", "x", "+", "true"),
        ("bool_target", "let x: bool = true;\n", "x", "+", "1"),
        ("width", "let x: U8 = 1;\nlet y: I64 = 1;\n", "x", "+", "y"),
        ("literal_range", "let x: U8 = 1;\n", "x", "+", "300"),
        ("shift_count", "let x: U8 = 1;\n", "x", "<<", "9"),
        ("text", "let x: STR[8] = \"a\";\n", "x", "+", "\"b\""),
        (
            "element",
            "let a: [I64; 2] = [1, 2];\n",
            "a[0]",
            "+",
            "true",
        ),
        (
            "index_type",
            "let a: [I64; 2] = [1, 2];\n",
            "a[true]",
            "+",
            "1",
        ),
        ("undefined", "", "zz", "+", "1"),
    ] {
        let short = codes(
            &format!("{id}_short"),
            &format!("{head}{target} {op}= {value};\n"),
        );
        let long = codes(
            &format!("{id}_long"),
            &format!("{head}{target} = {target} {op} {value};\n"),
        );
        assert_eq!(short, long, "{id}");
    }
}

#[test]
fn spaced_and_non_place_forms_stay_rejected() {
    for (id, source) in [
        ("spaced", "let x: I64 = 1;\nx + = 1;\n"),
        (
            "call_target",
            "function f() -> I64 begin return 1; end\nf() += 1;\n",
        ),
        (
            "chain_element",
            "struct P begin v: [I64; 2]; end\nlet p: P = P([1, 2]);\np.v[1] += 1;\n",
        ),
        ("sum_target", "let x: I64 = 1;\nx + 1 += 1;\n"),
    ] {
        assert!(
            matches!(build(id, source, None), Outcome::Rejected(_)),
            "{source}"
        );
    }
}

const MALAY_TRACE: &str = "FUNGSI idx() -> I64 MULA PAPAR(\"idx\"); PULANG 1; TAMAT\n\
FUNGSI val() -> I64 MULA PAPAR(\"val\"); PULANG 5; TAMAT\n";

#[test]
fn malay_root_file() {
    let source = format!(
        "{MALAY_TRACE}BINA a: [I64; 3] = [10, 20, 30];\na[idx()] += val();\nPAPAR a[1];\n\
BINA x: I64 = 12;\nx <<= 2;\nx >>= 1;\nx |= 1;\nx &= 29;\nx = x xor 3;\nPAPAR x;\n"
    );
    assert_eq!(stdout("malay", &source, None), "val\nidx\n25\n26\n");
}

#[test]
fn imported_modules_english_and_malay() {
    let english = "public function run() -> I64 begin\n\
let a: [I64; 3] = [10, 20, 30];\na[idx()] += val();\nprint(a[1]);\nlet x: I64 = 7;\nx %= 4;\nreturn x;\nend\n\
function idx() -> I64 begin print(\"idx\"); return 1; end\n\
function val() -> I64 begin print(\"val\"); return 5; end\n";
    let malay = "AWAM FUNGSI run() -> I64 MULA\n\
BINA a: [I64; 3] = [10, 20, 30];\na[idx()] += val();\nPAPAR a[1];\nBINA x: I64 = 7;\nx %= 4;\nPULANG x;\nTAMAT\n\
FUNGSI idx() -> I64 MULA PAPAR(\"idx\"); PULANG 1; TAMAT\n\
FUNGSI val() -> I64 MULA PAPAR(\"val\"); PULANG 5; TAMAT\n";
    for (id, module) in [("mod_en", english), ("mod_ms", malay)] {
        let output = stdout(id, "import ops;\nprint ops.run();\n", Some(module));
        assert_eq!(output, "val\nidx\n25\n3\n", "{module}");
    }
}

#[test]
fn works_inside_loops_and_match_arms() {
    let source =
        "let i: I64 = 0;\nlet s: I64 = 0;\nwhile i < 100000 begin\n s += i;\n i += 1;\nend\n\
match i begin 100000 => begin s += 1; end, _ => begin s += 2; end end\nprint(s);\n";
    assert_eq!(stdout("loop_match", source, None), "4999950001\n");
}

#[test]
fn value_runs_before_the_target_read_when_an_inout_call_changes_it() {
    let english = |form: [&str; 3]| {
        let [var, field, element] = form;
        format!(
            "struct P begin x: I64; end\n\
public function run() -> I64 begin\n\
let x: I64 = 1;\n{var};\nprint(x);\n\
let p: P = P(1);\n{field};\nprint(p.x);\n\
let a: [I64; 2] = [1, 1];\n{element};\nprint(a[0]);\n\
return 0;\nend\n\
function bump(INOUT n: I64) -> I64 begin n += 100; return 1; end\n\
function bumpf(INOUT q: P) -> I64 begin q.x += 100; return 1; end\n\
function bumpa(INOUT v: [I64; 2]) -> I64 begin v[0] += 100; return 1; end\n"
        )
    };
    let malay = |form: [&str; 3]| {
        english(form)
            .replace("public function", "AWAM FUNGSI")
            .replace("function ", "FUNGSI ")
            .replace("begin", "MULA")
            .replace("end\n", "TAMAT\n")
            .replace("end;", "TAMAT;")
            .replace("let ", "BINA ")
            .replace("print(", "PAPAR(")
            .replace("return ", "PULANG ")
    };
    let compound = ["x += bump(x)", "p.x += bumpf(p)", "a[0] += bumpa(a)"];
    let long = [
        "x = x + bump(x)",
        "p.x = p.x + bumpf(p)",
        "a[0] = a[0] + bumpa(a)",
    ];
    for (id, form, expected) in [
        ("compound", compound, "102\n102\n102\n"),
        ("long", long, "2\n2\n2\n"),
    ] {
        for (lang, source) in [("en", english(form)), ("ms", malay(form))] {
            let root = format!("{source}let r: I64 = run();\n");
            assert_eq!(
                stdout(&format!("alias_root_{id}_{lang}"), &root, None),
                expected,
                "{root}"
            );
            assert_eq!(
                stdout(
                    &format!("alias_mod_{id}_{lang}"),
                    "import ops;\nlet r: I64 = ops.run();\n",
                    Some(&source)
                ),
                expected,
                "{source}"
            );
        }
    }
}
