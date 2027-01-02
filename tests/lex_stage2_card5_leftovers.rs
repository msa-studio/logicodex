//! LEX-BC Stage 2 Card 5 leftovers: character match patterns; `Some`/`None`
//! cannot name a constant, a parameter or a function.

use std::path::PathBuf;
use std::process::Command;

/// Compiles `main` (plus an optional `ops` module); returns stdout or stderr.
fn build(name: &str, main: &str, module: Option<&str>) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("ldx_card5_{name}_{}", std::process::id()));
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
    if !compile.status.success() {
        return Err(String::from_utf8_lossy(&compile.stderr).into_owned());
    }
    let run = Command::new(dir.join("main"))
        .output()
        .expect("run project");
    assert!(run.status.success(), "run failed");
    Ok(String::from_utf8_lossy(&run.stdout).into_owned())
}

fn english_match(first: &str, second: &str) -> String {
    format!(
        "let c: U8 = 'b';\nmatch c begin {first} => begin print(1); end, {second} => begin print(2); end, _ => begin print(3); end end\n"
    )
}

fn malay_match(first: &str, second: &str) -> String {
    format!(
        "BINA c: U8 = 'b';\nPADAN c MULA {first} => MULA PAPAR(1); TAMAT, {second} => MULA PAPAR(2); TAMAT, _ => MULA PAPAR(3); TAMAT TAMAT\n"
    )
}

#[test]
fn character_patterns_behave_like_integer_patterns_in_the_root_file() {
    for (id, source) in [
        ("en", english_match("'a'", "'b'")),
        ("ms", malay_match("'a'", "'b'")),
        ("en_int", english_match("97", "98")),
    ] {
        assert_eq!(build(id, &source, None).as_deref(), Ok("2\n"), "{source}");
    }
}

#[test]
fn character_patterns_work_in_an_imported_module() {
    let english = format!(
        "public function run() -> I64 begin\n{}return 0;\nend\n",
        english_match("'a'", "'b'")
    );
    let malay = format!(
        "AWAM FUNGSI run() -> I64 MULA\n{}PULANG 0;\nTAMAT\n",
        malay_match("'a'", "'b'")
    );
    for (id, module) in [("mod_en", english), ("mod_ms", malay)] {
        let output = build(id, "import ops;\nprint ops.run();\n", Some(&module));
        assert_eq!(output.as_deref(), Ok("2\n0\n"), "{module}");
    }
}

#[test]
fn repeated_character_patterns_match_repeated_integer_patterns() {
    let integer = build("dup_int", &english_match("98", "98"), None);
    let character = build("dup_char", &english_match("'b'", "'b'"), None);
    let mixed = build("dup_mixed", &english_match("98", "'b'"), None);
    // The same error; only the arm is longer when written as a character.
    let without_spans = |built: Result<String, String>| {
        built.map_err(|text| {
            text.lines()
                .filter(|line| !line.starts_with("span:"))
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(without_spans(character), without_spans(integer.clone()));
    assert_eq!(without_spans(mixed), without_spans(integer));
}

/// (label, expected context, declaration using `NAME`)
const ENGLISH: [(&str, &str, &str); 6] = [
    ("const", "constant name", "const NAME: I64 = 1;\n"),
    (
        "param",
        "parameter name",
        "function f(NAME: I64) -> I64 begin return 1; end\n",
    ),
    (
        "function",
        "function name",
        "function NAME() -> I64 begin return 1; end\n",
    ),
    (
        "test",
        "test function name",
        "test function NAME() -> I64 begin return 0; end\n",
    ),
    (
        "extern",
        "function name",
        "extern \"C\" fn NAME() -> I64;\n",
    ),
    (
        "extern_param",
        "parameter name",
        "extern \"C\" fn f(NAME: I64) -> I64;\n",
    ),
];

const MALAY: [(&str, &str, &str); 3] = [
    ("const", "constant name", "TETAP NAME: I64 = 1;\n"),
    (
        "param",
        "parameter name",
        "FUNGSI f(NAME: I64) -> I64 MULA PULANG 1; TAMAT\n",
    ),
    (
        "function",
        "function name",
        "FUNGSI NAME() -> I64 MULA PULANG 1; TAMAT\n",
    ),
];

#[test]
fn constructor_names_cannot_be_declared() {
    for module in [false, true] {
        for (label, _, template) in ENGLISH.into_iter().chain(MALAY) {
            for name in ["Some", "None", "ADA", "TIADA"] {
                let source = template.replace("NAME", name);
                let id = format!("decl_{label}");
                let result = if module {
                    build(&id, "import ops;\nprint 1;\n", Some(&source))
                } else {
                    build(&id, &format!("{source}print 1;\n"), None)
                };
                let stderr = result.expect_err(&format!("accepted (module={module}): {source}"));
                assert!(
                    stderr.contains("so it cannot be a name"),
                    "{source}{stderr}"
                );
            }
        }
    }
}

#[test]
fn constructor_names_stay_valid_as_enum_variants() {
    let english = "enum E begin ADA; None; end\nlet v: E = E::None;\nmatch v begin E::ADA => begin print(1); end, E::None => begin print(2); end end\n";
    let malay = "enum E begin ADA; None; end\nBINA v: E = E::ADA;\nPADAN v MULA E::ADA => MULA PAPAR(1); TAMAT, E::None => MULA PAPAR(2); TAMAT TAMAT\n";
    for (id, source, expected) in [("var_en", english, "2\n"), ("var_ms", malay, "1\n")] {
        assert_eq!(build(id, source, None).as_deref(), Ok(expected), "{source}");
        let (declaration, body) = source.split_once('\n').expect("two parts");
        let module =
            format!("{declaration}\npublic function run() -> I64 begin\n{body}return 0;\nend\n");
        let output = build(id, "import ops;\nprint ops.run();\n", Some(&module));
        assert_eq!(output, Ok(format!("{expected}0\n")), "{module}");
    }
}
