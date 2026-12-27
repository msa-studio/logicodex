//! LEX-HF-5 (`OD-LEX-00-01` section 2, `OD-LEX-HF5-STORAGE-01` section 3; DF-11, DF-12):
//! a matched expression runs once, and every `match` arm is a scope.

#[path = "support/ldx_categories.inc"]
mod ldx;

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
        "logicodex_lexhf5_{name}_{}_{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn compile(dir: &std::path::Path, source: &str) -> Output {
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(["compile", "--profile", "actor", "-o"])
        .arg(dir.join("main"))
        .arg(&path)
        .output()
        .expect("run logicodex")
}

fn supported() -> bool {
    cfg!(all(target_os = "linux", target_arch = "x86_64"))
}

fn assert_output(name: &str, source: &str, expected: &[i64]) {
    if !supported() {
        return;
    }
    let dir = scratch(name);
    let output = compile(&dir, source);
    assert!(
        output.status.success(),
        "{name}: compile failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        ldx::categories(&String::from_utf8_lossy(&output.stderr))
    );
    // A `match` that re-runs its value can loop forever.
    let run = Command::new("timeout")
        .arg("60")
        .arg(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&run.stdout);
    let got: Vec<&str> = stdout.split_whitespace().collect();
    let expected: Vec<String> = expected.iter().map(i64::to_string).collect();
    assert_eq!(run.status.code(), Some(0), "{name}: {:?}", run.status);
    assert_eq!(got, expected, "{name}");
}

fn assert_rejected(name: &str, source: &str, code: &str) {
    if !supported() {
        return;
    }
    let dir = scratch(name);
    let output = compile(&dir, source);
    let _ = fs::remove_dir_all(&dir);
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{name}: compiled");
    assert!(stderr.contains(code), "{name}: expected {code}\n{stderr}");
}

fn main_of(decls: &str, body: &str) -> String {
    format!("{decls}function main() -> I64 begin\n{body}    return 0;\nend\n")
}

/// `f` prints 900 on every call and returns `value`.
fn f(ty: &str, value: &str) -> String {
    format!("function f() -> {ty} begin\n    print 900;\n    return {value};\nend\n")
}

const MAYBE: &str = "enum Maybe<T> begin\n    Just(T);\n    Nothing;\nend\n";
const COLOR: &str = "enum Color begin\n    Red;\n    Green;\n    Blue;\n end\n";

#[test]
fn inout_call_is_evaluated_once() {
    let source = "function s(INOUT n: I64) -> I64 begin\n    n = n + 1;\n    return n;\nend\nfunction main() -> I64 begin\n    let k: I64 = 0;\n    match s(k) begin\n        3 => begin print 30; end,\n        2 => begin print 20; end,\n        1 => begin print 10; end,\n        _ => begin print 99; end\n    end\n    print k;\n    return 0;\nend\n";
    assert_output("inout", source, &[10, 1]);
}

#[test]
fn integer_call_once() {
    let source = main_of(
        &f("I64", "3"),
        "    match f() begin\n        1 => begin print 1; end,\n        2 => begin print 2; end,\n        3 => begin print 3; end,\n        _ => begin print 99; end\n    end\n",
    );
    assert_output("integer", &source, &[900, 3]);
}

#[test]
fn plain_enum_call_once() {
    let decls = format!("{COLOR}{}", f("Color", "Color::Blue"));
    let source = main_of(
        &decls,
        "    match f() begin\n        Color::Red => begin print 1; end,\n        Color::Green => begin print 2; end,\n        Color::Blue => begin print 3; end\n    end\n",
    );
    assert_output("plain_enum", &source, &[900, 3]);
}

#[test]
fn option_call_once() {
    let source = main_of(
        &f("Option<I64>", "Some(3)"),
        "    match f() begin\n        None => begin print 1; end,\n        Some(v) => begin print v; end\n    end\n",
    );
    assert_output("option", &source, &[900, 3]);
}

#[test]
fn result_call_once() {
    let source = main_of(
        &f("Result<I64, I64>", "Ok(3)"),
        "    match f() begin\n        Err(e) => begin print e; end,\n        Ok(v) => begin print v; end\n    end\n",
    );
    assert_output("result", &source, &[900, 3]);
}

#[test]
fn generic_enum_call_once() {
    let decls = format!("{MAYBE}{}", f("Maybe<I64>", "Maybe::Just(3)"));
    let source = main_of(
        &decls,
        "    match f() begin\n        Maybe::Nothing => begin print 1; end,\n        Maybe::Just(v) => begin print v; end\n    end\n",
    );
    assert_output("generic_enum", &source, &[900, 3]);
}

#[test]
fn index_expression_once() {
    let source = main_of(
        &f("I64", "1"),
        "    let a: [I64; 3] = [5, 6, 7];\n    match a[f()] begin\n        5 => begin print 5; end,\n        7 => begin print 7; end,\n        6 => begin print 6; end,\n        _ => begin print 99; end\n    end\n",
    );
    assert_output("index", &source, &[900, 6]);
}

#[test]
fn arithmetic_expression_once() {
    let source = main_of(
        &f("I64", "1"),
        "    match f() + 1 begin\n        1 => begin print 1; end,\n        3 => begin print 3; end,\n        2 => begin print 2; end,\n        _ => begin print 99; end\n    end\n",
    );
    assert_output("arithmetic", &source, &[900, 2]);
}

#[test]
fn wildcard_only_still_evaluates_once() {
    for (name, decls, value) in [
        ("integer", String::new(), ("I64", "1")),
        ("plain", COLOR.to_string(), ("Color", "Color::Red")),
        ("option", String::new(), ("Option<I64>", "Some(1)")),
        ("result", String::new(), ("Result<I64, I64>", "Ok(1)")),
        (
            "generic",
            MAYBE.to_string(),
            ("Maybe<I64>", "Maybe::Just(1)"),
        ),
    ] {
        let source = main_of(
            &format!("{decls}{}", f(value.0, value.1)),
            "    match f() begin\n        _ => begin print 1; end\n    end\n",
        );
        assert_output(&format!("only_{name}"), &source, &[900, 1]);
    }
}

#[test]
fn wildcard_only_index_and_arithmetic_evaluate_once() {
    let source = main_of(
        &f("I64", "1"),
        "    let a: [I64; 3] = [5, 6, 7];\n    match a[f()] begin\n        _ => begin print 1; end\n    end\n    match f() + 1 begin\n        _ => begin print 2; end\n    end\n",
    );
    assert_output("only_index", &source, &[900, 1, 900, 2]);
}

#[test]
fn wildcard_only_keeps_zero_one_and_many_statements() {
    for scrutinee in ["f()", "x", "7"] {
        let call: &[i64] = if scrutinee == "f()" { &[900] } else { &[] };
        for (count, body, printed) in [
            (0, "", &[][..]),
            (1, "print 1;", &[1][..]),
            (
                3,
                "print 1;\n            print 2;\n            print 3;",
                &[1, 2, 3][..],
            ),
        ] {
            let source = main_of(
                &f("I64", "1"),
                &format!("    let x: I64 = 7;\n    match {scrutinee} begin\n        _ => begin\n            {body}\n        end\n    end\n    print x;\n"),
            );
            let expected = [call, printed, &[7]].concat();
            assert_output(&format!("body_{count}"), &source, &expected);
        }
    }
}

#[test]
fn generic_enum_variable_wildcard_only_keeps_all_statements() {
    let source = main_of(
        MAYBE,
        "    let m: Maybe<I64> = Maybe::Just(1);\n    match m begin\n        _ => begin\n            print 1;\n            print 2;\n        end\n    end\n",
    );
    assert_output("generic_body", &source, &[1, 2]);
}

#[test]
fn nested_match() {
    let source = main_of(
        &f("Option<I64>", "Some(3)"),
        "    match f() begin\n        Some(v) => begin\n            match f() begin\n                Some(w) => begin print v + w; end,\n                None => begin print 0; end\n            end\n            match v + 1 begin\n                _ => begin\n                    print v;\n                    print 4;\n                end\n            end\n        end,\n        None => begin print 0; end\n    end\n",
    );
    assert_output("nested", &source, &[900, 900, 6, 3, 4]);
}

#[test]
fn break_and_continue_inside_arms() {
    let source = main_of(
        "function next(INOUT n: I64) -> I64 begin\n    n = n + 1;\n    return n;\nend\n",
        "    let k: I64 = 0;\n    loop begin\n        match next(k) begin\n            2 => begin continue; end,\n            4 => begin break; end,\n            _ => begin\n                print k;\n            end\n        end\n    end\n    loop begin\n        match next(k) begin\n            _ => begin\n                if k < 7 begin\n                    continue;\n                end\n                break;\n            end\n        end\n    end\n    print k;\n",
    );
    assert_output("break_continue", &source, &[1, 3, 7]);
}

/// A `break`, `continue` or `return` in an arm keeps the flow after it unreachable.
#[test]
fn moves_before_a_leaving_arm_stay_accepted() {
    let source = main_of(
        "function eat(SINK s: STR[8]) begin\n    print 1;\nend\nfunction g(SINK s: STR[8], k: I64) -> I64 begin\n    while k > 0 begin\n        eat(s);\n        match k begin\n            _ => begin print 6; return 2; end\n        end\n    end\n    return 3;\nend\n",
        "    let t: STR[8] = \"a\";\n    let k: I64 = 1;\n    loop begin\n        eat(t);\n        match k begin\n            _ => begin print 5; break; end\n        end\n    end\n    let u: STR[8] = \"a\";\n    print g(u, 1);\n",
    );
    assert_output("leaving", &source, &[1, 5, 1, 6, 2]);
}

#[test]
fn match_as_the_last_statement_satisfies_the_return() {
    let decls = format!(
        "{MAYBE}{}function a() -> I64 begin\n    match f() begin\n        Some(v) => begin return v; end,\n        None => begin return 0; end\n    end\nend\nfunction b() -> I64 begin\n    match f() begin\n        _ => begin\n            print 2;\n            return 2;\n        end\n    end\nend\nfunction keep(x: I64) -> I64 begin\n    match x begin\n        _ => begin\n            let y = x + 1;\n            return y;\n        end\n    end\nend\nfunction d() -> I64 begin\n    match f() begin\n        1 => begin return 1; end,\n        _ => begin return 4; end\n    end\nend\n",
        f("Option<I64>", "Some(1)")
    )
    .replace("match f() begin\n        1 =>", "match keep(0) begin\n        1 =>");
    let source = main_of(
        &decls,
        "    print a();\n    print b();\n    print keep(2);\n    print d();\n",
    );
    assert_output("last", &source, &[900, 1, 900, 2, 2, 3, 1]);
}

#[test]
fn a_match_that_can_fall_through_still_misses_a_return() {
    let source = main_of(
        &format!(
            "{}function a() -> I64 begin\n    match f() begin\n        1 => begin return 1; end,\n        _ => begin print 99; end\n    end\nend\n",
            f("I64", "1")
        ),
        "    print a();\n",
    );
    assert_rejected("fall_through", &source, "TypeMismatch");
}

#[test]
fn generated_names_do_not_collide_with_user_names() {
    let source = main_of(
        &f("I64", "1"),
        "    let value: I64 = 5;\n    let match_value: I64 = 6;\n    let ldx_match_value: I64 = 7;\n    match f() begin\n        1 => begin print value + match_value + ldx_match_value; end,\n        _ => begin print 99; end\n    end\n",
    );
    assert_output("names", &source, &[900, 18]);
    let reserved = main_of("", "    let __ldx_match_value: I64 = 1;\n");
    assert_rejected("reserved", &reserved, "ParserUnsupportedFeature");
}

#[test]
fn malay_twin() {
    let source = "FUNGSI s(UBAH n: I64) -> I64 MULA\n    n = n + 1;\n    PULANG n;\nTAMAT\nFUNGSI main() -> I64 MULA\n    BINA k: I64 = 0;\n    match s(k) MULA\n        2 => MULA PAPAR 20; TAMAT,\n        1 => MULA PAPAR 10; TAMAT,\n        _ => MULA PAPAR 99; TAMAT\n    TAMAT\n    match s(k) MULA\n        _ => MULA\n            PAPAR k;\n            PAPAR 5;\n        TAMAT\n    TAMAT\n    PULANG 0;\nTAMAT\n";
    assert_output("malay", source, &[10, 2, 5]);
}

#[test]
fn three_million_turns_of_a_multi_arm_match() {
    let source = main_of(
        "function next(INOUT n: I64) -> I64 begin\n    n = n + 1;\n    return n % 3;\nend\n",
        "    let n: I64 = 0;\n    let x: I64 = 0;\n    let y: I64 = 0;\n    let z: I64 = 0;\n    let i: I64 = 0;\n    while i < 3000000 begin\n        match next(n) begin\n            0 => begin x = x + 1; end,\n            1 => begin y = y + 1; end,\n            _ => begin\n                let one = 1;\n                z = z + one;\n            end\n        end\n        i = i + 1;\n    end\n    print n;\n    print x;\n    print y;\n    print z;\n",
    );
    assert_output(
        "turns",
        &source,
        &[3_000_000, 1_000_000, 1_000_000, 1_000_000],
    );
}

#[test]
fn an_arm_name_does_not_leak_from_a_matched_call() {
    let source = main_of(
        &f("I64", "1"),
        "    match f() begin\n        _ => begin let x = 1; end\n    end\n    print x;\n",
    );
    assert_rejected("leak_call", &source, "UnknownName");
}

#[test]
fn an_arm_name_does_not_leak_from_a_matched_variable_or_literal() {
    for scrutinee in ["v", "1"] {
        let source = main_of(
            "",
            &format!("    let v: I64 = 1;\n    match {scrutinee} begin\n        _ => begin let x = 1; end\n    end\n    print x;\n"),
        );
        assert_rejected("leak_plain", &source, "UnknownName");
    }
}

#[test]
fn an_arm_name_does_not_leak_from_a_single_variant_generic_enum() {
    let decls = "enum Only<T> begin\n    Just(T);\nend\n";
    let source = main_of(
        decls,
        "    let o: Only<I64> = Only::Just(1);\n    match o begin\n        Only::Just(v) => begin let x = v; end\n    end\n    print x;\n",
    );
    assert_rejected("leak_single", &source, "UnknownName");
    let returns = main_of(
        &format!("{decls}function g(o: Only<I64>) -> I64 begin\n    match o begin\n        Only::Just(v) => begin return v; end\n    end\nend\n"),
        "    print g(Only::Just(4));\n",
    );
    assert_output("single_returns", &returns, &[4]);
}

// One matched value per ownership class `match` accepts today: none may become a move.

#[test]
fn owned_text_field_stays_readable() {
    let decls = "struct P begin\n    t: STR[8];\nend\nfunction mk() -> P begin\n    print 900;\n    return P(\"b\");\nend\n";
    let source = main_of(
        decls,
        "    let p: P = P(\"a\");\n    match p.t begin\n        \"a\" => begin print 1; end,\n        _ => begin print 2; end\n    end\n    match p.t begin\n        _ => begin print 3; end\n    end\n    match mk().t begin\n        \"a\" => begin print 4; end,\n        \"b\" => begin print 5; end,\n        _ => begin print 99; end\n    end\n    match mk().t begin\n        _ => begin print 6; end\n    end\n    print text_len(p.t);\n",
    );
    assert_output("text_field", &source, &[1, 3, 900, 5, 900, 6, 1]);
}

#[test]
fn owned_values_from_calls_and_variables() {
    let decls = "struct P begin\n    t: STR[8];\nend\nfunction mk() -> P begin\n    print 900;\n    return P(\"b\");\nend\nfunction g() -> STR[8] begin\n    print 901;\n    return \"a\";\nend\n";
    let source = main_of(
        decls,
        "    match g() begin\n        \"b\" => begin print 1; end,\n        \"a\" => begin print 2; end,\n        _ => begin print 99; end\n    end\n    match g() begin\n        _ => begin print 3; end\n    end\n    match mk() begin\n        _ => begin print 4; end\n    end\n    let p: P = P(\"a\");\n    match p begin\n        _ => begin print 5; end\n    end\n    print text_len(p.t);\n",
    );
    assert_output("owned", &source, &[901, 2, 901, 3, 900, 4, 5, 1]);
}

#[test]
fn unit_call_and_array_literal_stay_accepted() {
    let decls = format!("function u() begin\n    print 902;\nend\n{}", f("I64", "1"));
    let source = main_of(
        &decls,
        "    match u() begin\n        _ => begin print 1; end\n    end\n    match [f()] begin\n        _ => begin print 2; end\n    end\n",
    );
    assert_output("unit_array", &source, &[902, 1, 900, 2]);
}

// `OD-LEX-HF5-PLACE-01` section 3: a field of an element stays a place.

const P: &str = "struct P begin\n    t: STR[8];\n    n: I64;\nend\n";
const ONE: &str = "    let a: [P; 1] = [P(\"a\", 4)];\n";
const TWO: &str = "    let a: [P; 2] = [P(\"a\", 4), P(\"b\", 5)];\n";

/// `i` prints 900 on every call and returns 1.
fn i() -> String {
    format!(
        "{P}function i() -> I64 begin\n    print 900;\n    return 1;\nend\nfunction mk() -> P begin\n    print 901;\n    return P(\"b\", 5);\nend\n"
    )
}

#[test]
fn a_field_of_an_element_is_not_a_move() {
    let source = main_of(
        P,
        &format!("{ONE}    match a[0].n begin\n        4 => begin print 1; end,\n        _ => begin print 2; end\n    end\n"),
    );
    assert_output("element_field", &source, &[1]);
}

#[test]
fn a_text_field_of_an_element_stays_readable() {
    let source = main_of(
        P,
        &format!("{TWO}    match a[1].t begin\n        \"a\" => begin print 1; end,\n        \"b\" => begin print 2; end,\n        _ => begin print 3; end\n    end\n    print text_len(a[1].t);\n"),
    );
    assert_output("element_text", &source, &[2, 1]);
}

#[test]
fn a_computed_index_runs_once() {
    let source = main_of(
        &i(),
        &format!("{TWO}    match a[i()].n begin\n        4 => begin print 1; end,\n        5 => begin print 2; end,\n        _ => begin print 99; end\n    end\n    match a[i()].t begin\n        \"a\" => begin print 3; end,\n        \"b\" => begin print 4; end,\n        _ => begin print 99; end\n    end\n"),
    );
    assert_output("computed_index", &source, &[900, 2, 900, 4]);
}

#[test]
fn a_wildcard_only_computed_index_runs_once() {
    let source = main_of(
        &i(),
        &format!("{TWO}    match a[i()].n begin\n        _ => begin print 1; end\n    end\n    match a[i()].t begin\n        _ => begin print 2; end\n    end\n    print text_len(a[1].t);\n"),
    );
    assert_output("only_computed_index", &source, &[900, 1, 900, 2, 1]);
}

#[test]
fn an_inout_index_selects_one_element() {
    let source = main_of(
        &format!("{P}function nx(INOUT k: I64) -> I64 begin\n    k = k + 1;\n    return k;\nend\n"),
        &format!("{TWO}    let k: I64 = 0;\n    match a[nx(k)].n begin\n        4 => begin print 1; end,\n        5 => begin print 2; end,\n        _ => begin print 99; end\n    end\n    print k;\n"),
    );
    assert_output("inout_index", &source, &[2, 1]);
}

#[test]
fn a_field_of_a_returned_struct_runs_the_call_once() {
    let source = main_of(
        &i(),
        "    match mk().t begin\n        \"a\" => begin print 1; end,\n        \"b\" => begin print 2; end,\n        _ => begin print 99; end\n    end\n    match mk().n begin\n        4 => begin print 3; end,\n        5 => begin print 4; end,\n        _ => begin print 99; end\n    end\n    match mk().n begin\n        _ => begin print 5; end\n    end\n",
    );
    assert_output("returned_field", &source, &[901, 2, 901, 4, 901, 5]);
}

#[test]
fn a_wildcard_only_match_checks_bounds() {
    if !supported() {
        return;
    }
    let dir = scratch("only_bounds");
    let source = main_of(
        P,
        &format!("{TWO}    let k: I64 = 2;\n    print 1;\n    match a[k].n begin\n        _ => begin print 2; end\n    end\n"),
    );
    let output = compile(&dir, &source);
    assert!(output.status.success(), "compile failed: {output:?}");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(70), "{:?}", run.status);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "1");
    assert_eq!(
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
        "logicodex-rt:1001\n"
    );
}

#[test]
fn three_million_turns_of_an_element_field_match() {
    let source = main_of(
        P,
        &format!("{TWO}    let x: I64 = 0;\n    let y: I64 = 0;\n    let i: I64 = 0;\n    while i < 3000000 begin\n        match a[i % 2].n begin\n            4 => begin x = x + 1; end,\n            _ => begin y = y + 1; end\n        end\n        i = i + 1;\n    end\n    print x;\n    print y;\n"),
    );
    assert_output("element_turns", &source, &[1_500_000, 1_500_000]);
}

#[test]
fn malay_twin_of_the_element_field() {
    let source = "BENTUK P MULA\n    t: STR[8];\n    n: I64;\nTAMAT\nFUNGSI main() -> I64 MULA\n    BINA a: [P; 1] = [P(\"a\", 4)];\n    match a[0].n MULA\n        4 => MULA PAPAR 1; TAMAT,\n        _ => MULA PAPAR 2; TAMAT\n    TAMAT\n    PULANG 0;\nTAMAT\n";
    assert_output("malay_element", source, &[1]);
}

// `OD-LEX-HF5-CHECK-01` section 1: a `_`-only value is checked like any other expression.

const ONLY: &str = "begin\n        _ => begin print 1; end\n    end\n";

#[test]
fn a_wildcard_only_value_is_checked() {
    let decls = format!("{P}function eat(SINK p: P) begin\n    print 7;\nend\n");
    for (name, prefix, value, code) in [
        ("element_field", "", "a[0].zz", "TypeMismatch"),
        ("struct_field", "", "P(\"a\", 4).zz", "TypeMismatch"),
        ("bounds", "", "a[5].n", "IndexOutOfBounds"),
        ("index_name", "", "a[zz].n", "UnknownName"),
        ("index_type", "", "a[true].n", "TypeMismatch"),
        ("moved_array", "let b = a;", "a[0].n", "UseAfterMove"),
        ("moved_struct", "eat(p);", "eat(p)", "UseAfterMove"),
        ("function", "", "nope()", "UnknownFunction"),
        ("operand_name", "", "zz + 1", "UnknownName"),
        ("operand_type", "", "1 + \"a\"", "TypeMismatch"),
        // `OD-LEX-HF5-CHECK-01` section 3: each also fails in an ordinary `let`.
        ("zero_divisor", "", "k / 0", "DivisionByZero"),
        ("shift_count", "", "k << 70", "LiteralOutOfRange"),
        ("negated_suffixed", "", "w[-1u8]", "LiteralOutOfRange"),
        ("bool_index", "", "w[true]", "TypeMismatch"),
        ("text_index", "", "w[\"a\"]", "TypeMismatch"),
    ] {
        let source = main_of(
            &decls,
            &format!("{ONE}    let p: P = P(\"a\", 4);\n    let k: I64 = 1;\n    let w: [I64; 3] = [5, 6, 7];\n    {prefix}\n    match {value} {ONLY}"),
        );
        assert_rejected(name, &source, code);
    }
}

#[test]
fn a_wildcard_only_bounds_check_is_rejected_on_wasm() {
    let dir = scratch("only_wasm");
    let path = dir.join("main.ldx");
    let source = main_of(
        P,
        &format!("{ONE}    let k: I64 = 0;\n    match a[k].n {ONLY}"),
    );
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--target", "wasm", "--emit-ir", "-o"])
        .arg(dir.join("main"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "compiled");
    assert!(
        stderr.contains("RuntimeFailureUnavailableOnTarget"),
        "{stderr}"
    );
}

// `OD-LEX-HF5-CHECK-01` section 2: a constant index stays unbound, one test per row.

fn element_match(index: &str) -> String {
    main_of(
        P,
        &format!("{TWO}    let k: I64 = 0;\n    match a[{index}].n begin\n        4 => begin print 1; end,\n        _ => begin print 2; end\n    end\n"),
    )
}

#[test]
fn a_negative_constant_index_is_a_compile_error() {
    assert_rejected("negative", &element_match("-1"), "IndexOutOfBounds");
}

#[test]
fn a_summed_constant_index_is_a_compile_error() {
    assert_rejected("sum", &element_match("1 + 5"), "IndexOutOfBounds");
}

#[test]
fn a_subtracted_constant_index_selects_its_element() {
    assert_output("difference", &element_match("1 - 1"), &[1]);
}

#[test]
fn a_negated_zero_index_selects_its_element() {
    assert_output("negated_zero", &element_match("-0"), &[1]);
}

#[test]
fn a_multiplied_constant_index_selects_its_element() {
    assert_output("product", &element_match("0 * 7"), &[1]);
}

#[test]
fn a_divided_index_selects_its_element() {
    assert_output("quotient", &element_match("0 / 7"), &[1]);
}

#[test]
fn a_variable_sum_index_selects_its_element() {
    assert_output("variable_sum", &element_match("k + 0"), &[1]);
}

#[test]
fn an_overflowing_constant_index_traps_at_runtime() {
    if !supported() {
        return;
    }
    let dir = scratch("overflow");
    let output = compile(&dir, &element_match("9223372036854775807 + 1"));
    assert!(output.status.success(), "compile failed: {output:?}");
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run program");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(run.status.code(), Some(70), "{:?}", run.status);
    assert_eq!(
        ldx::categories(&String::from_utf8_lossy(&run.stderr)),
        "logicodex-rt:1001\n"
    );
}

#[test]
fn a_suffixed_literal_index_needs_no_guard_on_wasm() {
    let dir = scratch("suffixed_wasm");
    let path = dir.join("main.ldx");
    fs::write(&path, element_match("1u8")).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .args(["compile", "--target", "wasm", "--emit-ir", "-o"])
        .arg(dir.join("main"))
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    assert!(output.status.success(), "{output:?}");
}

// ---- card 13 closing tests (RFC 8.6, DF-6): a `match` is judged by semantic_gate ----

/// The rendered diagnostics of `check`, both languages on each line.
fn rendered(name: &str, source: &str) -> String {
    let dir = scratch(name);
    let path = dir.join("main.ldx");
    fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .arg("check")
        .arg(&path)
        .output()
        .expect("run logicodex");
    let _ = fs::remove_dir_all(&dir);
    assert!(!output.status.success(), "{name}: accepted");
    ldx::categories(&String::from_utf8_lossy(&output.stderr))
}

/// `(code, span, Malay / English text)` of every diagnostic, in order, and no other.
fn assert_diagnostics(name: &str, source: &str, expected: &[(&str, &str, &str)]) {
    if !supported() {
        return;
    }
    let text = rendered(name, source);
    let block = |(code, span, message): &(&str, &str, &str)| {
        ldx::categories(&format!("code: {code}\nspan: {span}\n{message}\n"))
    };
    let blocks: Vec<String> = expected.iter().map(block).collect();
    assert_eq!(
        text.matches("code: ").count(),
        expected.len(),
        "{name}: {text}"
    );
    let mut from = 0;
    for block in &blocks {
        let at = text[from..]
            .find(block)
            .unwrap_or_else(|| panic!("{name}: missing or out of order\n{block}\nin\n{text}"));
        from += at + block.len();
    }
}

const E_AB: &str = "enum E begin\n A;\n B;\nend\n";

fn in_main(decls: &str, body: &str) -> String {
    format!("{decls}function main() -> I64 begin\n{body}    return 0;\nend\n")
}

const NOT_COVER_B: &str = "Ralat: `match` tidak meliputi `E::B`; tambah cabang untuknya atau cabang `_` / Error: `match` does not cover `E::B`; add an arm for it or a `_` arm";

#[test]
fn df6_a_missing_variant_is_named_in_both_languages() {
    let body =
        "    let e: E = E::A;\n    match e begin\n        E::A => begin print 1; end\n    end\n";
    assert_diagnostics(
        "df6_missing",
        &in_main(E_AB, body),
        &[("LDX-0202", "main.ldx:7:11-7:12", NOT_COVER_B)],
    );
    let malay = "PILIHAN E MULA\n A;\n B;\nTAMAT\nFUNGSI main() -> I64 MULA\n    BINA e: E = E::A;\n    match e MULA\n        E::A => MULA PAPAR 1; TAMAT\n    TAMAT\n    PULANG 0;\nTAMAT\n";
    assert_diagnostics(
        "df6_missing_ms",
        malay,
        &[("LDX-0202", "main.ldx:7:11-7:12", NOT_COVER_B)],
    );
}

#[test]
fn df6_an_integer_bool_or_text_match_needs_a_wildcard() {
    let needs = |ty: &str| {
        format!(
            "Ralat: `match` pada {ty} memerlukan cabang `_` / Error: `match` on {ty} needs a `_` arm"
        )
    };
    assert_diagnostics(
        "df6_int",
        &in_main(
            "",
            "    let n: I64 = 3;\n    match n begin\n        1 => begin print 1; end\n    end\n",
        ),
        &[("LDX-0203", "main.ldx:3:11-3:12", &needs("I64"))],
    );
    assert_diagnostics(
        "df6_bool",
        &in_main("", "    let b: Bool = true;\n    match b begin\n        1 => begin print 1; end\n    end\n"),
        &[
            (
                "LDX-0206",
                "main.ldx:4:9-4:32",
                "Ralat: Cabang ini tidak sesuai untuk nilai berjenis Bool / Error: This arm does not fit a value of type Bool",
            ),
            ("LDX-0203", "main.ldx:3:11-3:12", &needs("Bool")),
        ],
    );
    assert_diagnostics(
        "df6_text",
        &in_main("", "    let s: STR[8] = \"ab\";\n    match s begin\n        \"ab\" => begin print 1; end\n    end\n"),
        &[("LDX-0203", "main.ldx:3:11-3:12", &needs("STR[8]"))],
    );
}

#[test]
fn df6_an_arm_after_a_wildcard_and_a_repeated_arm_are_rejected() {
    assert_diagnostics(
        "df6_after_wildcard",
        &in_main("", "    let n: I64 = 3;\n    match n begin\n        _ => begin print 1; end,\n        3 => begin print 2; end\n    end\n"),
        &[(
            "LDX-0204",
            "main.ldx:5:9-5:32",
            "Ralat: Cabang ini berada selepas `_`, jadi ia tidak akan dijalankan / Error: This arm comes after `_`, so it can never run",
        )],
    );
    assert_diagnostics(
        "df6_repeated",
        &in_main("", "    let n: I64 = 3;\n    match n begin\n        1 => begin print 1; end,\n        1 => begin print 2; end,\n        _ => begin print 3; end\n    end\n"),
        &[(
            "LDX-0205",
            "main.ldx:5:9-5:32",
            "Ralat: Cabang `1` mengulangi cabang terdahulu / Error: Arm `1` repeats an earlier arm",
        )],
    );
}

#[test]
fn df6_an_undefined_wildcard_only_matched_value_is_reported_once() {
    let name_not_found = "Ralat: Nama 'zz' tidak ditemui / Error: Name 'zz' was not found";
    assert_diagnostics(
        "df6_undefined",
        &in_main(
            "",
            "    match zz begin\n        _ => begin print 1; end\n    end\n",
        ),
        &[("LDX-0122", "main.ldx:2:11-2:13", name_not_found)],
    );
    let malay = "FUNGSI main() -> I64 MULA\n    match zz MULA\n        _ => MULA PAPAR 1; TAMAT\n    TAMAT\n    PULANG 0;\nTAMAT\n";
    assert_diagnostics(
        "df6_undefined_ms",
        malay,
        &[("LDX-0122", "main.ldx:2:11-2:13", name_not_found)],
    );
}
