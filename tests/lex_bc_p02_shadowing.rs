//! LEX-BC P0-2 (PR #250 review): local names win over constants and module
//! names. Every shadowing program is compiled, run, and compared with the same
//! program after the local is renamed to a name nothing else uses.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_p02_shadow_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, source) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create project");
        std::fs::write(path, source).expect("write source");
    }
    dir.join("main.ldx")
}

fn compiler(command: &str, root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .arg(command)
        .arg(root)
        .args(["--lang", "en"])
        .output()
        .expect("spawn compiler")
}

fn run(files: &[(&str, &str)], name: &str) -> String {
    let root = project(name, files);
    let built = compiler("compile", &root);
    assert!(
        built.status.success(),
        "{name}: {files:?}\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(root.with_extension(""))
        .output()
        .expect("spawn executable");
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

/// `{L}` in any file is the local: run it as `local`, then as a unique name.
fn check(name: &str, local: &str, files: &[(&str, &str)], expected: &str) {
    for (suffix, spelling) in [("renamed", "unique_local"), ("shadow", local)] {
        let sources: Vec<(&str, String)> = files
            .iter()
            .map(|(file, source)| (*file, source.replace("{L}", spelling)))
            .collect();
        let borrowed: Vec<(&str, &str)> = sources.iter().map(|(f, s)| (*f, s.as_str())).collect();
        let case = format!("{name}_{suffix}");
        assert_eq!(run(&borrowed, &case), expected, "{case}");
    }
}

fn module_case(name: &str, functions: &str, main: &str, expected: &str) {
    let module = format!("public const N: I64 = 4;\n{functions}");
    let root = format!("import m;\n{main}");
    check(
        name,
        "N",
        &[("m.ldx", &module), ("main.ldx", &root)],
        expected,
    );
}

#[test]
fn module_parameter_wins_over_module_constant() {
    module_case(
        "param",
        "public function f({L}: I64) -> I64 begin\n    return {L};\nend\n",
        "PAPAR m.f(8);\n",
        "8\n",
    );
}

#[test]
fn module_let_wins_and_is_assignable() {
    module_case(
        "let",
        "public function f(a: I64) -> I64 begin\n    let {L}: I64 = 70;\n    return {L} + a;\nend\n\
         public function g() -> I64 begin\n    let {L}: I64 = 70;\n    {L} = {L} + 2;\n    return {L};\nend\n",
        "PAPAR m.f(1);\nPAPAR m.g();\n",
        "71\n72\n",
    );
}

#[test]
fn module_match_binding_wins_over_module_constant() {
    module_case(
        "match",
        "public function f() -> I64 begin\n    let o: Option<I64> = Some(33);\n    \
         match o begin\n        Some({L}) => begin return {L}; end,\n        None => begin return 0; end\n    \
         end\n    return 1;\nend\n",
        "PAPAR m.f();\n",
        "33\n",
    );
}

#[test]
fn module_generic_parameter_and_let_win_over_module_constant() {
    module_case(
        "generic",
        "public function f<T>({L}: T) -> T begin\n    return {L};\nend\n\
         public function g<T>(a: T) -> T begin\n    let {L}: T = a;\n    return {L};\nend\n",
        "PAPAR m.f(8);\nPAPAR m.g(9);\n",
        "8\n9\n",
    );
}

const GEO: &str = "public const N: I64 = 4;\n";
const S1: &str = "import geo;\nstruct S1 begin\n    N: I64;\nend\n";

fn geo_case(name: &str, main: &str, expected: &str) {
    let root = format!("{S1}{main}");
    check(
        name,
        "geo",
        &[("geo.ldx", GEO), ("main.ldx", &root)],
        expected,
    );
}

#[test]
fn top_level_local_survives_a_function_declaration() {
    geo_case(
        "survives",
        "let {L}: S1 = S1(88);\nfunction other() -> I64 begin\n    return geo.N;\nend\n\
         PAPAR {L}.N;\nPAPAR other();\n",
        "88\n4\n",
    );
}

#[test]
fn block_local_ends_with_its_block() {
    geo_case(
        "if_block",
        "if true begin\n    let {L}: S1 = S1(88);\n    PAPAR {L}.N;\nend\nPAPAR geo.N;\n",
        "88\n4\n",
    );
    geo_case(
        "while_block",
        "let i: I64 = 0;\nwhile i < 1 begin\n    let {L}: S1 = S1(88);\n    PAPAR {L}.N;\n    \
         i = i + 1;\nend\nPAPAR geo.N;\n",
        "88\n4\n",
    );
}

#[test]
fn match_binding_ends_with_its_arm() {
    geo_case(
        "arm",
        "let o: Option<I64> = Some(33);\nmatch o begin\n    Some({L}) => begin PAPAR {L}; end,\n    \
         None => begin PAPAR 0; end\nend\nPAPAR geo.N;\n",
        "33\n4\n",
    );
}

#[test]
fn parameter_ends_with_its_function() {
    geo_case(
        "function_param",
        "function other({L}: S1) -> I64 begin\n    return {L}.N;\nend\n\
         PAPAR other(S1(88));\nPAPAR geo.N;\n",
        "88\n4\n",
    );
}

#[test]
fn initializer_is_resolved_before_its_let_binds() {
    geo_case("initializer", "let {L}: I64 = geo.N;\nPAPAR {L};\n", "4\n");
}

#[test]
fn dotted_module_constant_resolves_and_a_local_still_wins() {
    let root = "import m.geo;\nstruct G begin\n    N: I64;\nend\nstruct S1 begin\n    geo: G;\nend\n\
                function f() -> I64 begin\n    let {L}: S1 = S1(G(88));\n    return {L}.geo.N;\nend\n\
                PAPAR m.geo.N;\nPAPAR f();\nPAPAR m.geo.N + 1;\n";
    check(
        "dotted",
        "m",
        &[("m/geo.ldx", GEO), ("main.ldx", root)],
        "4\n88\n5\n",
    );
}

/// The stderr of a rejected program, with its diagnostic count checked.
fn one_diagnostic(name: &str, files: &[(&str, &str)], text: &str) {
    let output = compiler("check", &project(name, files));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!output.status.success(), "{name} was accepted");
    assert!(stderr.contains(text), "{name}: {stderr}");
    // The CLI adds header lines; every other `Error:` line is one diagnostic.
    let messages = stderr
        .lines()
        .filter(|line| line.starts_with("Error: "))
        .filter(|line| !line.starts_with("Error: code:") && !line.contains("HIR lowering failed"))
        .count();
    assert_eq!(messages, 1, "{name}: {stderr}");
}

#[test]
fn a_failed_constant_is_reported_once_for_its_cause() {
    for (name, source, text) in [
        (
            "overflow",
            "const A: I8 = 100 + 100;\nPAPAR 1;\n",
            "overflow",
        ),
        ("zero", "const A: I64 = 1 / 0;\nPAPAR 1;\n", "zero"),
        (
            "zero_dependent",
            "const A: I64 = 1 / 0;\nconst B: I64 = A + 1;\nPAPAR 1;\n",
            "zero",
        ),
        (
            "cycle",
            "const A: I64 = B;\nconst B: I64 = A;\nPAPAR 1;\n",
            "cycle",
        ),
    ] {
        one_diagnostic(name, &[("main.ldx", source)], text);
    }
}

#[test]
fn unknown_qualified_constant_is_named_as_one() {
    one_diagnostic(
        "unknown_qualified",
        &[
            ("geo.ldx", GEO),
            ("main.ldx", "import geo;\nPAPAR geo.Q1;\n"),
        ],
        "Q1",
    );
    let root = project(
        "unknown_qualified_text",
        &[
            ("geo.ldx", GEO),
            ("main.ldx", "import geo;\nPAPAR geo.Q1;\n"),
        ],
    );
    let stderr = String::from_utf8_lossy(&compiler("check", &root).stderr).into_owned();
    assert!(!stderr.contains("Name `geo`"), "{stderr}");
}

const CALLEE: &str = "public function f() -> I64 begin\n    return 7;\nend\n\
public function id<T>(x: T) -> T begin\n    return x;\nend\n\
public struct S begin\n    x: I64;\nend\n\
public enum Color begin\n    Red;\n    Green;\nend\n";

/// A local first component reaches no module: each program is rejected exactly
/// as the one whose local has a name no module has.
#[test]
fn a_local_first_component_never_falls_through_to_a_module() {
    let in_main = |body: &str| format!("import geo;\nimport m.geo;\n{body}");
    let local = "let {L}: I64 = 1;\n";
    let mut cases = Vec::new();
    for (name, spelled, use_it) in [
        ("call", "geo", "PAPAR {L}.f();\n"),
        ("dotted_call", "m", "PAPAR {L}.geo.f();\n"),
        ("generic_call", "geo", "PAPAR {L}.id(8);\n"),
        ("constructor", "geo", "let s: geo.S = {L}.S(1);\n"),
        ("variant", "geo", "let col: geo.Color = {L}.Color::Red;\n"),
        (
            "pattern",
            "geo",
            "let col: geo.Color = geo.Color::Red;\nmatch col begin\n    \
             {L}.Color::Red => begin PAPAR 1; end,\n    _ => begin PAPAR 2; end\nend\n",
        ),
    ] {
        // The pattern case builds its value before the local exists.
        let body = match use_it.split_once("match col") {
            Some((before, after)) => format!("{before}{local}match col{after}"),
            None => format!("{local}{use_it}"),
        };
        cases.push((name, spelled, in_main(&body)));
    }
    cases.push((
        "parameter",
        "geo",
        in_main("function g({L}: I64) -> I64 begin\n    return {L}.f();\nend\nPAPAR g(1);\n"),
    ));

    let mut wrong = Vec::new();
    for (name, spelled, source) in cases {
        let stderr = |local: &str| {
            let main = source.replace("{L}", local);
            let root = project(
                &format!("reach_{name}_{local}"),
                &[
                    ("geo.ldx", CALLEE),
                    ("m/geo.ldx", CALLEE),
                    ("main.ldx", &main),
                ],
            );
            let output = compiler("check", &root);
            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            (output.status.success(), text)
        };
        let (renamed_ok, renamed) = stderr("unique_local");
        assert!(!renamed_ok, "{name}: the renamed program was accepted");
        assert!(renamed.contains("was not found"), "{name}: {renamed}");
        let (shadow_ok, shadow) = stderr(spelled);
        let messages = |text: &str| {
            text.lines()
                .filter(|line| line.starts_with("Error: "))
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let renamed = renamed.replace("unique_local", spelled);
        if shadow_ok || messages(&shadow) != messages(&renamed) {
            wrong.push(format!(
                "{name}: accepted={shadow_ok}\n{shadow}\nwant {renamed}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_module_is_reachable_again_outside_the_local_scope() {
    let root = "import geo;\nfunction g({L}: I64) -> I64 begin\n    return {L};\nend\n\
                if true begin\n    let {L}: I64 = 1;\n    PAPAR {L};\nend\n\
                PAPAR geo.f();\nPAPAR g(2);\nPAPAR geo.id(8);\n\
                let {L}: I64 = geo.f();\nPAPAR {L};\n";
    check(
        "reach_after",
        "geo",
        &[("geo.ldx", CALLEE), ("main.ldx", root)],
        "1\n7\n2\n8\n7\n",
    );
}
