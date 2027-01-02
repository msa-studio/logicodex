//! LEX-BC Stage 2 Card 6: `for i in a..<b` / `UNTUK i DALAM a..<b`. The range is
//! half-open, both bounds run once, left to right, and `i` is read-only.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, PartialEq)]
enum Outcome {
    /// Compile-time rejection: the diagnostic text.
    Rejected(String),
    /// Exit code and stdout.
    Ran(Option<i32>, String),
}

/// Compiles `main` (plus an optional `ops` module) and runs it.
fn build(name: &str, main: &str, module: Option<&str>) -> Outcome {
    let dir: PathBuf = std::env::temp_dir().join(format!("ldx_for_{name}_{}", std::process::id()));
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
        )
    } else {
        Outcome::Rejected(ldx::categories(&String::from_utf8_lossy(&compile.stderr)))
    };
    let _ = std::fs::remove_dir_all(&dir);
    outcome
}

fn malay(source: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(match word.as_str() {
            "public" => "AWAM",
            "function" => "FUNGSI",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "if" => "JIKA",
            "break" => "HENTI",
            "continue" => "TERUS",
            "INOUT" => "UBAH",
            "for" => "UNTUK",
            "in" => "DALAM",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// `body` as root top-level statements and as an imported function, in both
/// languages. `decls` are the functions and types it uses.
fn forms(decls: &str, body: &str) -> [(&'static str, String, Option<String>); 4] {
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n";
    [
        ("en_root", root.clone(), None),
        ("ms_root", malay(&root), None),
        ("en_module", main.to_string(), Some(module.clone())),
        ("ms_module", main.to_string(), Some(malay(&module))),
    ]
}

fn prints(name: &str, decls: &str, body: &str, expected: &str) {
    for (form, main, module) in forms(decls, body) {
        assert_eq!(
            build(&format!("{name}_{form}"), &main, module.as_deref()),
            Outcome::Ran(Some(0), expected.to_string()),
            "{form}\n{main}\n{module:?}"
        );
    }
}

/// Every form is rejected with `code` and with `text` in the message.
fn rejected(name: &str, decls: &str, body: &str, code: &str, text: &str) {
    for (form, main, module) in forms(decls, body) {
        match build(&format!("{name}_{form}"), &main, module.as_deref()) {
            Outcome::Rejected(found) => assert!(
                found.contains(code) && found.contains(text),
                "{form}\n{body}\n{found}"
            ),
            other => panic!("{form}: accepted\n{body}\n{other:?}"),
        }
    }
}

#[test]
fn the_owner_examples() {
    prints(
        "basic",
        "",
        "for i in 0..<3 begin print(i); end\n",
        "0\n1\n2\n",
    );
    assert_eq!(
        build(
            "malay_twin",
            "UNTUK i DALAM 0..<3 MULA PAPAR i; TAMAT\n",
            None
        ),
        build("english_twin", "for i in 0..<3 begin print(i); end\n", None),
    );
}

#[test]
fn empty_and_reversed_ranges_run_nothing() {
    prints(
        "empty",
        "",
        "for i in 3..<3 begin print(i); end\nfor i in 5..<2 begin print(i); end\n\
for i in -1..<-4 begin print(i); end\nprint(9);\n",
        "9\n",
    );
}

#[test]
fn continue_advances_and_break_stops() {
    prints(
        "control",
        "",
        "for i in 0..<6 begin\nif i == 1 begin continue; end\nif i == 4 begin break; end\n\
print(i);\nend\n",
        "0\n2\n3\n",
    );
}

#[test]
fn loops_nest_follow_each_other_and_return() {
    prints(
        "nest",
        "function first(n: I64) -> I64 begin\nfor i in 0..<n begin\n\
if i == 2 begin return i; end\nend\nreturn -1;\nend\n",
        "for i in 0..<2 begin\nfor j in i..<2 begin print(i * 10 + j); end\nend\n\
for i in 7..<8 begin print(i); end\nprint(first(9));\nprint(first(1));\n",
        "0\n1\n11\n7\n2\n-1\n",
    );
}

#[test]
fn bounds_run_once_left_to_right() {
    prints(
        "once",
        "function lo() -> I64 begin print(100); return 0; end\n\
function hi() -> I64 begin print(200); return 3; end\n",
        "for i in lo()..<hi() begin print(i); end\nfor i in hi()..<lo() begin print(i); end\n",
        "100\n200\n0\n1\n2\n200\n100\n",
    );
    prints(
        "fixed",
        "function bump(INOUT n: I64) -> I64 begin n += 10; return 2; end\n",
        "let s: I64 = 0;\nlet n: I64 = 3;\nfor i in s..<n begin s += 5; n += 5; print(i); end\n\
let a: I64 = 0;\nfor i in a..<bump(a) begin print(i); end\nprint(a);\n",
        "0\n1\n2\n0\n1\n10\n",
    );
}

#[test]
fn bounds_are_ordinary_expressions() {
    prints(
        "expressions",
        "struct P begin lo: I64; hi: I64; end\n",
        "let p: P = P(1, 3);\nlet a: [I64; 2] = [3, 5];\n\
for i in p.lo..<p.hi begin print(i); end\nfor i in a[0]..<a[1] begin print(i); end\n\
for i in (p.hi + 3)..<p.hi + 4 begin print(i); end\nfor i in 0 ..< p.lo begin print(i); end\n",
        "1\n2\n3\n4\n6\n0\n",
    );
}

#[test]
fn a_literal_takes_the_type_of_the_other_bound() {
    prints(
        "literal_type",
        "function show(n: U8) -> I64 begin print(n); return 0; end\n\
function id<T>(x: T) -> T begin return x; end\n",
        "let lo: U8 = 2;\nlet hi: U8 = 3;\n\
for i in 0..<lo begin let r: I64 = show(i); end\n\
for i in lo..<4 begin let r: I64 = show(id(i)); end\n\
for i in lo..<hi begin let r: I64 = show(id(i)); end\n",
        "0\n1\n2\n3\n2\n",
    );
}

#[test]
fn full_range_limits_do_not_overflow() {
    prints(
        "limits",
        "",
        "for i in 9223372036854775805..<9223372036854775807 begin print(i); end\n\
for i in -9223372036854775807 - 1..<-9223372036854775806 begin print(i); end\n\
for i in 18446744073709551613u64..<18446744073709551615u64 begin print(i); end\n\
for i in -9223372036854775808..<-9223372036854775807 begin print(i); end\n\
let top: U8 = 255;\nfor i in 253..<top begin print(i); end\n",
        "9223372036854775805\n9223372036854775806\n\
-9223372036854775808\n-9223372036854775807\n\
18446744073709551613\n18446744073709551614\n-9223372036854775808\n253\n254\n",
    );
}

#[test]
fn the_loop_variable_is_read_only() {
    let inout = "function bump(INOUT n: I64) -> I64 begin n += 1; return 0; end\n";
    for (id, decls, statement) in [
        ("assign", "", "i = 1;"),
        ("compound", "", "i += 1;"),
        ("inout", inout, "let r: I64 = bump(i);"),
        (
            "nested",
            "",
            "if i == 0 begin while i < 9 begin i = 9; end end",
        ),
    ] {
        rejected(
            id,
            decls,
            &format!("for i in 0..<3 begin {statement} end\n"),
            "code: TypeMismatch",
            "loop variable",
        );
    }
}

#[test]
fn a_let_may_copy_or_replace_the_loop_variable() {
    prints(
        "copy",
        "",
        "for i in 0..<2 begin let n: I64 = i; n += 5; print(n); let i: I64 = 7; i += 1; print(i); end\n",
        "5\n8\n6\n8\n",
    );
}

#[test]
fn different_or_non_integer_bounds_are_rejected() {
    for (id, body) in [
        (
            "width",
            "let a: U8 = 0;\nlet b: I64 = 3;\nfor i in a..<b begin print(i); end\n",
        ),
        (
            "reverse",
            "let a: I64 = 0;\nlet b: U8 = 3;\nfor i in a..<b begin print(i); end\n",
        ),
        ("bool", "for i in false..<true begin print(i); end\n"),
        (
            "float",
            "let a: F64 = 0.0;\nlet b: F64 = 2.0;\nfor i in a..<b begin print(i); end\n",
        ),
        ("mixed", "for i in 0..<true begin print(i); end\n"),
    ] {
        rejected(id, "", body, "code: TypeMismatch", "");
    }
}

#[test]
fn the_loop_variable_ends_with_the_loop() {
    rejected(
        "scope",
        "",
        "for i in 0..<1 begin print(i); end\nprint(i);\n",
        "code: ",
        "i",
    );
}

#[test]
fn some_and_none_cannot_name_the_loop_variable() {
    for name in ["Some", "None"] {
        let source = format!("for {name} in 0..<1 begin print(1); end\n");
        assert!(matches!(
            build(&format!("ctor_{name}"), &source, None),
            Outcome::Rejected(_)
        ));
    }
}

#[test]
fn the_loop_words_stay_ordinary_names_elsewhere() {
    let english = "let for: I64 = 1;\nlet in: I64 = 2;\nlet UNTUK: I64 = 3;\n\
let DALAM: I64 = 4;\nlet untuk: I64 = 5;\nlet dalam: I64 = 6;\n\
for += 10;\nin = in + 10;\nprint(for + in + UNTUK + DALAM + untuk + dalam);\n\
for for in UNTUK..<DALAM begin print(for); end\nfor in in in..<13 begin print(in); end\n";
    let decls = "function for(in: I64) -> I64 begin return in; end\n\
function UNTUK(DALAM: I64) -> I64 begin return DALAM; end\n";
    let calls = "print(for(1) + UNTUK(2));\n";
    let source = format!("{decls}{english}{calls}");
    let module =
        format!("public function run() -> I64 begin\n{english}{calls}return 0;\nend\n{decls}");
    let expected = Outcome::Ran(Some(0), "41\n3\n12\n3\n".to_string());
    let main = "import ops;\nlet r: I64 = ops.run();\n";
    assert_eq!(build("names_root", &source, None), expected, "{source}");
    assert_eq!(build("names_module", main, Some(&module)), expected);
    // The same names in a Malay program.
    let to_malay = |text: &str| {
        text.replace("public function", "AWAM FUNGSI")
            .replace("function ", "FUNGSI ")
            .replace("begin", "MULA")
            .replace("end\n", "TAMAT\n")
            .replace("let ", "BINA ")
            .replace("print(", "PAPAR(")
            .replace("return ", "PULANG ")
            .replace("for for in", "UNTUK for DALAM")
            .replace("for in in in", "UNTUK in DALAM in")
    };
    assert_eq!(build("names_root_ms", &to_malay(&source), None), expected);
    assert_eq!(
        build("names_module_ms", main, Some(&to_malay(&module))),
        expected
    );
}

#[test]
fn lower_case_malay_words_and_dari_do_not_start_a_loop() {
    for (id, source) in [
        ("lower", "untuk i dalam 0..<3 MULA PAPAR i; TAMAT\n"),
        ("lower_in", "UNTUK i dalam 0..<3 MULA PAPAR i; TAMAT\n"),
        ("dari", "UNTUK i DARI 0 HINGGA 3 MULA PAPAR i; TAMAT\n"),
        ("spaced_dots", "for i in 0. .3 begin print(i); end\n"),
    ] {
        assert!(
            matches!(build(id, source, None), Outcome::Rejected(_)),
            "{source}"
        );
    }
}

#[test]
fn ten_million_turns_keep_the_stack_constant() {
    prints(
        "stack",
        "",
        "let n: I64 = 0;\nfor i in 0..<10000000 begin\nlet a: [I64; 4] = [1, i, 2, 3];\n\
n += a[0];\nend\nprint(n);\n",
        "10000000\n",
    );
}
