//! SYN-1 RED matrix: a user dictionary may add words, but cannot change the language.
//! Every case goes through the real `check` and `compile` commands with `--dict`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_logicodex")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_syn1_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create SYN-1 project");
    dir
}

fn write_dict(dir: &Path, name: &str, dict: &Value) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(dict).expect("serialize dictionary"),
    )
    .expect("write dictionary");
    path
}

fn write_raw_dict(dir: &Path, name: &str, raw: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, raw).expect("write raw dictionary");
    path
}

fn source_path(dir: &Path, source: &str) -> PathBuf {
    let path = dir.join("main.ldx");
    std::fs::write(&path, source).expect("write source");
    path
}

fn invoke(command: &str, dir: &Path, source: &Path, dict: &Path) -> Output {
    let mut args = vec![command.to_owned(), source.to_str().unwrap().to_owned()];
    if command == "compile" {
        args.extend([
            "-o".to_owned(),
            dir.join("main").to_str().unwrap().to_owned(),
        ]);
    }
    args.extend(["--dict".to_owned(), dict.to_str().unwrap().to_owned()]);
    Command::new(bin())
        .args(&args)
        .current_dir(dir)
        .output()
        .expect("spawn logicodex command")
}

fn invoke_limited(command: &str, dir: &Path, source: &Path, dict: &Path) -> Output {
    let mut args = vec![command.to_owned(), source.to_str().unwrap().to_owned()];
    if command == "compile" {
        args.extend([
            "-o".to_owned(),
            dir.join("main").to_str().unwrap().to_owned(),
        ]);
    }
    args.extend(["--dict".to_owned(), dict.to_str().unwrap().to_owned()]);
    Command::new("bash")
        .args(["-c", "ulimit -v 1048576; exec timeout 5s \"$@\"", "syn1"])
        .arg(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn limited logicodex command")
}

fn output_text(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_refused(
    dir: &Path,
    source: &str,
    dict: &Path,
    label: &str,
    expected_message: &str,
    compile_leaves_no_executable: bool,
) {
    let src = source_path(dir, source);
    for command in ["check", "compile"] {
        let output = invoke(command, dir, &src, dict);
        let text = output_text(&output);
        assert!(
            !output.status.success(),
            "{label}: {command} accepted:\n{text}"
        );
        assert!(
            text.contains(expected_message),
            "{label}: {command} did not contain expected message\nexpected: {expected_message}\nactual: {text}"
        );
        if command == "compile" && compile_leaves_no_executable {
            assert!(
                !dir.join("main").exists(),
                "{label}: compile left an executable"
            );
        }
    }
}

fn assert_refused_limited(
    dir: &Path,
    source: &str,
    dict: &Path,
    label: &str,
    expected_message: &str,
) {
    let src = source_path(dir, source);
    for command in ["check", "compile"] {
        let output = invoke_limited(command, dir, &src, dict);
        let text = output_text(&output);
        assert!(
            !output.status.success(),
            "{label}: {command} accepted:\n{text}"
        );
        assert!(
            text.contains(expected_message),
            "{label}: {command} did not contain expected message\nexpected: {expected_message}\nactual: {text}"
        );
        if command == "compile" {
            assert!(
                !dir.join("main").exists(),
                "{label}: compile left an executable"
            );
        }
    }
}

fn assert_accepted_and_runs(dir: &Path, source: &str, dict: &Path, expected: &str) {
    let src = source_path(dir, source);
    let check = invoke("check", dir, &src, dict);
    assert!(
        check.status.success(),
        "check rejected accepted case:\n{}",
        output_text(&check)
    );
    let compile = invoke("compile", dir, &src, dict);
    assert!(
        compile.status.success(),
        "compile rejected accepted case:\n{}",
        output_text(&compile)
    );
    let run = Command::new(dir.join("main"))
        .current_dir(dir)
        .output()
        .expect("run accepted SYN-1 program");
    assert!(run.status.success(), "accepted program failed to run");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected);
}

fn small_token(identity: &str, spelling: &str) -> Value {
    json!({
        "tokens": {
            identity: {"expert": spelling, "primary_ms": spelling, "aliases": []}
        },
        "identifiers": {}
    })
}

fn small_identifier(canonical: &str, alias: &str) -> Value {
    json!({
        "tokens": {},
        "identifiers": {
            canonical: {"canonical": canonical, "primary_ms": alias, "aliases": []}
        }
    })
}

fn expected_conflict(path: &Path, spelling: &str, existing: &str, requested: &str) -> String {
    format!(
        "dictionary {}: `{spelling}` already means {existing}, so it cannot mean {requested}; choose a spelling that is not used yet",
        path.display()
    )
}

#[test]
fn small_dictionary_conflicts_are_refused_with_messages() {
    let cases = [
        (
            "plus_minus",
            small_token("PLUS", "-"),
            "print 5 - 3;\n",
            "-",
            "-",
            "+",
        ),
        (
            "let_if",
            small_token("LET", "if"),
            "if true begin print 1; end\n",
            "if",
            "IF",
            "LET",
        ),
        (
            "if_text_len",
            small_token("IF", "text_len"),
            "print 1;\n",
            "text_len",
            "text_len",
            "IF",
        ),
        (
            "text_clear_text_len",
            small_identifier("text_clear", "text_len"),
            "print 1;\n",
            "text_len",
            "text_len",
            "text_clear",
        ),
    ];
    for (name, dict, source, spelling, existing, requested) in cases {
        let dir = project(name);
        let path = write_dict(&dir, "dict.json", &dict);
        let expected = expected_conflict(&path, spelling, existing, requested);
        assert_refused(&dir, source, &path, name, &expected, true);
    }
}

#[test]
fn invalid_spellings_are_refused_with_dictionary_spelling_messages() {
    let cases = [
        ("empty", small_token("IF", ""), "print 1 @ 2;\n", ""),
        ("space", small_token("IF", "ka lau"), "print 1;\n", "ka lau"),
        ("digit_start", small_token("IF", "9x"), "print 1;\n", "9x"),
        (
            "new_symbol",
            small_token("PLUS", "@"),
            "print 5 @ 3;\n",
            "@",
        ),
    ];
    for (name, dict, source, spelling) in cases {
        let dir = project(name);
        let path = write_dict(&dir, "dict.json", &dict);
        let expected = format!(
            "dictionary {}: `{spelling}` is not a word; begin with a letter or `_`, then use only letters, digits and `_`",
            path.display()
        );
        assert_refused_limited(&dir, source, &path, name, &expected);
    }
}

#[test]
fn target_conflicts_are_refused_with_dictionary_conflict_messages() {
    let cases = [
        (
            "text_clear_while",
            small_identifier("text_clear", "while"),
            "while",
            "text_clear",
        ),
        (
            "text_clear_for",
            small_identifier("text_clear", "for"),
            "for",
            "text_clear",
        ),
        (
            "text_clear_in",
            small_identifier("text_clear", "in"),
            "in",
            "text_clear",
        ),
        (
            "text_clear_some",
            small_identifier("text_clear", "Some"),
            "Some",
            "text_clear",
        ),
        (
            "text_clear_none",
            small_identifier("text_clear", "None"),
            "None",
            "text_clear",
        ),
        (
            "text_clear_teks",
            small_identifier("text_clear", "teks_panjang"),
            "teks_panjang",
            "text_clear",
        ),
        (
            "text_clear_ok",
            small_identifier("text_clear", "Ok"),
            "Ok",
            "text_clear",
        ),
        (
            "text_clear_err",
            small_identifier("text_clear", "Err"),
            "Err",
            "text_clear",
        ),
    ];
    for (name, dict, spelling, requested) in cases {
        let dir = project(name);
        let path = write_dict(&dir, "dict.json", &dict);
        let existing = if name == "text_clear_while" {
            "WHILE"
        } else if name == "text_clear_teks" {
            "text_len"
        } else if name == "text_clear_ok" {
            "OK"
        } else if name == "text_clear_err" {
            "ERR"
        } else {
            spelling
        };
        let expected = expected_conflict(&path, spelling, existing, requested);
        assert_refused(&dir, "print 1;\n", &path, name, &expected, true);
    }
}

#[test]
fn unknown_identifier_canonical_is_refused_with_target_message() {
    let dir = project("unknown_canonical");
    let dict = json!({
        "tokens": {},
        "identifiers": {"new_name": {"canonical": "does_not_exist", "primary_ms": "nama_baru", "aliases": []}}
    });
    let path = write_dict(&dir, "dict.json", &dict);
    let expected = format!(
        "dictionary {}: `nama_baru` points to `does_not_exist`, which the language does not have",
        path.display()
    );
    assert_refused(
        &dir,
        "print 1;\n",
        &path,
        "unknown canonical",
        &expected,
        true,
    );
}

#[test]
fn same_target_spellings_are_accepted() {
    let accepted = [
        (
            "plus_same",
            small_token("PLUS", "+"),
            "print 5 + 3;\n",
            "8\n",
        ),
        ("ok_same", small_token("OK", "Ok"), "print 1;\n", "1\n"),
        (
            "for_same",
            small_identifier("for", "for"),
            "print 1;\n",
            "1\n",
        ),
        (
            "some_same",
            small_identifier("Some", "Some"),
            "print 1;\n",
            "1\n",
        ),
    ];
    for (name, dict, source, expected) in accepted {
        let dir = project(name);
        let path = write_dict(&dir, "dict.json", &dict);
        assert_accepted_and_runs(&dir, source, &path, expected);
    }
}

#[test]
fn duplicate_json_keys_have_the_same_parse_message_in_both_orders() {
    let dir = project("duplicate_keys");
    let token_a = write_raw_dict(
        &dir,
        "tokens-a.json",
        r#"{"tokens":{"IF":{"expert":"IF","primary_ms":"IF","aliases":[]},"IF":{"expert":"IF","primary_ms":"JIKA","aliases":[]}}}"#,
    );
    let token_b = write_raw_dict(
        &dir,
        "tokens-b.json",
        r#"{"tokens":{"IF":{"expert":"IF","primary_ms":"JIKA","aliases":[]},"IF":{"expert":"IF","primary_ms":"IF","aliases":[]}}}"#,
    );
    let id_a = write_raw_dict(
        &dir,
        "identifiers-a.json",
        r#"{"tokens":{},"identifiers":{"text_len":{"canonical":"text_len","primary_ms":"text_len","aliases":[]},"text_len":{"canonical":"text_len","primary_ms":"panjang","aliases":[]}}}"#,
    );
    let id_b = write_raw_dict(
        &dir,
        "identifiers-b.json",
        r#"{"tokens":{},"identifiers":{"text_len":{"canonical":"text_len","primary_ms":"panjang","aliases":[]},"text_len":{"canonical":"text_len","primary_ms":"text_len","aliases":[]}}}"#,
    );
    for path in [token_a, token_b, id_a, id_b] {
        let src = source_path(&dir, "print 1;\n");
        let mut expected: Option<String> = None;
        for _ in 0..5 {
            let output = invoke("check", &dir, &src, &path);
            let text = output_text(&output);
            assert!(!output.status.success(), "duplicate key accepted: {text}");
            assert!(
                text.contains("failed to parse dictionary") && text.contains("duplicate key `"),
                "wrong duplicate message: {text}"
            );
            if let Some(previous) = &expected {
                assert_eq!(
                    previous, &text,
                    "duplicate diagnostic changed with map order"
                );
            } else {
                expected = Some(text);
            }
        }
    }
}

#[test]
fn one_spelling_with_two_targets_has_the_same_conflict_in_both_orders() {
    let dir = project("same_spelling_two_targets");
    let first = write_raw_dict(
        &dir,
        "first.json",
        r#"{"tokens":{},"identifiers":{"text_clear":{"canonical":"text_clear","primary_ms":"sama","aliases":[]},"text_len":{"canonical":"text_len","primary_ms":"text_len","aliases":["sama"]}}}"#,
    );
    let second = write_raw_dict(
        &dir,
        "second.json",
        r#"{"tokens":{},"identifiers":{"text_len":{"canonical":"text_len","primary_ms":"text_len","aliases":["sama"]},"text_clear":{"canonical":"text_clear","primary_ms":"sama","aliases":[]}}}"#,
    );
    let src = source_path(&dir, "print 1;\n");
    for path in [first, second] {
        let expected = format!(
            "dictionary {}: `sama` already means text_clear, so it cannot mean text_len; choose a spelling that is not used yet",
            path.display()
        );
        let mut previous = None;
        for _ in 0..5 {
            let output = invoke("check", &dir, &src, &path);
            let text = output_text(&output);
            assert!(!output.status.success(), "two targets accepted: {text}");
            assert!(text.contains(&expected), "wrong two-target message: {text}");
            if let Some(previous) = &previous {
                assert_eq!(
                    previous, &text,
                    "two-target diagnostic changed with map order"
                );
            }
            previous = Some(text);
        }
    }
}

#[test]
fn several_conflicts_are_reported_sorted_by_spelling() {
    let dir = project("several_conflicts");
    let dict = json!({
        "tokens": {
            "PLUS": {"expert": "-", "primary_ms": "-", "aliases": []},
            "LET": {"expert": "if", "primary_ms": "if", "aliases": []},
            "IF": {"expert": "text_len", "primary_ms": "text_len", "aliases": []}
        },
        "identifiers": {}
    });
    let path = write_dict(&dir, "dict.json", &dict);
    let src = source_path(&dir, "print 1;\n");
    let expected_rows = [
        expected_conflict(&path, "-", "-", "+"),
        expected_conflict(&path, "if", "IF", "LET"),
        expected_conflict(&path, "text_len", "text_len", "IF"),
    ];
    let expected = expected_rows.join("\n");
    for _ in 0..5 {
        for command in ["check", "compile"] {
            let output = invoke(command, &dir, &src, &path);
            let text = output_text(&output);
            assert!(!output.status.success(), "conflicts accepted: {text}");
            let normalized = text
                .lines()
                .map(str::trim_start)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                normalized.contains(&expected),
                "conflicts were not sorted or complete:\n{normalized}"
            );
            if command == "compile" {
                assert!(!dir.join("main").exists(), "compile left an executable");
            }
        }
    }
}

#[test]
fn accepted_full_copy_old_format_empty_dictionary_and_normal_variable() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let full: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("dict/core_map.json")).expect("read core map"),
    )
    .expect("parse core map");
    let mut full_new = full.clone();
    full_new["tokens"]["IF"]["aliases"]
        .as_array_mut()
        .unwrap()
        .push(json!("kalau"));
    let dir = project("accepted_full_copy");
    let path = write_dict(&dir, "dict.json", &full_new);
    assert_accepted_and_runs(&dir, "kalau true begin print 7; end\n", &path, "7\n");

    let old_dir = project("accepted_old_format");
    let old = json!({"tokens": [{"identity": "IF", "lexemes": ["IF", "kalau"]}]});
    let old_path = write_dict(&old_dir, "dict.json", &old);
    assert_accepted_and_runs(
        &old_dir,
        "kalau true begin print 7; end\n",
        &old_path,
        "7\n",
    );

    let empty_dir = project("accepted_empty");
    let empty_path = write_dict(
        &empty_dir,
        "dict.json",
        &json!({"tokens": {}, "identifiers": {}}),
    );
    assert_accepted_and_runs(&empty_dir, "print 7;\n", &empty_path, "7\n");

    let variable_dir = project("ordinary_identifier");
    let variable_path = write_dict(&variable_dir, "dict.json", &small_token("IF", "kalau"));
    assert_accepted_and_runs(
        &variable_dir,
        "let normal_name: I64 = 7; print normal_name;\n",
        &variable_path,
        "7\n",
    );
}

/// The first lines of a failure, without the file name of the dictionary.
fn problems(dir: &Path, name: &str, dict: &Value, language: &str) -> Vec<String> {
    let path = write_dict(dir, name, dict);
    let src = source_path(dir, "print 1;\n");
    let output = Command::new(bin())
        .args(["--lang", language, "check", src.to_str().unwrap()])
        .args(["--dict", path.to_str().unwrap()])
        .output()
        .expect("spawn logicodex check");
    assert!(!output.status.success(), "{name}: {}", output_text(&output));
    let prefix = format!(" {}: ", path.display());
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter_map(|line| line.split_once(&prefix))
        .map(|(_, problem)| problem.to_owned())
        .collect()
}

#[test]
fn problems_of_every_kind_are_reported_together_and_in_order() {
    let dir = project("every_kind");
    let dict = json!({
        "tokens": {
            "PLUS": {"expert": "@", "primary_ms": "?"},
            "LET": {"expert": "if", "primary_ms": "9x"},
            "IF": {"expert": "text_len", "primary_ms": "ka lau"}
        },
        "identifiers": {"q": {"canonical": "nope", "primary_ms": "nama"}}
    });
    let first = problems(&dir, "dict.json", &dict, "en");
    let spellings: Vec<&str> = first
        .iter()
        .map(|line| line.split('`').nth(1).unwrap())
        .collect();
    assert_eq!(
        spellings,
        ["9x", "?", "@", "if", "ka lau", "nama", "text_len"]
    );
    for _ in 0..5 {
        assert_eq!(problems(&dir, "dict.json", &dict, "en"), first);
    }
}

#[test]
fn a_keyword_cannot_take_any_spelling_of_a_built_in_name() {
    let dir = project("keyword_takes_name");
    for (spelling, name) in [
        ("teks_panjang", "text_len"),
        ("UNTUK", "for"),
        ("for", "for"),
        ("ADA", "Some"),
        ("Some", "Some"),
    ] {
        let found = problems(&dir, "dict.json", &small_token("IF", spelling), "en");
        assert_eq!(
            found,
            [format!(
                "`{spelling}` already means {name}, so it cannot mean IF; choose a spelling that is not used yet"
            )]
        );
    }
}

#[test]
fn one_spelling_for_two_keywords_is_refused_in_both_formats_and_orders() {
    let dir = project("two_keywords");
    let word = |s: &str| json!({"expert": s, "primary_ms": s});
    let dicts = [
        json!({"tokens": {"IF": word("zz"), "LET": word("zz")}}),
        json!({"tokens": [{"identity": "IF", "lexemes": ["zz"]}, {"identity": "LET", "lexemes": ["zz"]}]}),
        json!({"tokens": [{"identity": "LET", "lexemes": ["zz"]}, {"identity": "IF", "lexemes": ["zz"]}]}),
    ];
    for dict in dicts {
        assert_eq!(
            problems(&dir, "dict.json", &dict, "en"),
            ["`zz` already means IF, so it cannot mean LET; choose a spelling that is not used yet"]
        );
    }
    let raw = r#"{"tokens":{"LET":{"expert":"zz","primary_ms":"zz"},"IF":{"expert":"zz","primary_ms":"zz"}}}"#;
    let path = write_raw_dict(&dir, "reverse.json", raw);
    let expected = expected_conflict(&path, "zz", "IF", "LET");
    assert_refused(&dir, "print 1;\n", &path, "reverse", &expected, true);
}

#[test]
fn every_problem_is_shown_in_malay() {
    let dir = project("malay");
    let dict = json!({
        "tokens": {"LET": {"expert": "if", "primary_ms": "9x"}},
        "identifiers": {"q": {"canonical": "nope", "primary_ms": "nama"}}
    });
    assert_eq!(
        problems(&dir, "dict.json", &dict, "ms"),
        [
            "`9x` bukan perkataan yang sah; mulakan dengan huruf atau `_`, kemudian guna huruf, digit dan `_` sahaja",
            "`if` sudah bermaksud IF, jadi ia tidak boleh bermaksud LET; pilih ejaan yang belum digunakan",
            "`nama` menunjuk kepada `nope`, yang tiada dalam bahasa ini",
        ]
    );
}

/// The scanner reads only ASCII words, so other letters would never match.
#[test]
fn a_letter_that_the_scanner_does_not_read_is_refused() {
    let dir = project("other_letters");
    let found = problems(&dir, "dict.json", &small_token("IF", "jikalé"), "en");
    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("`jikalé` is not a word"), "{found:?}");
}

/// The example of the handbook: its dictionary and its program.
#[test]
fn the_handbook_example_works() {
    let handbook = std::fs::read_to_string("docs/HANDBOOK.md").expect("read handbook");
    let (_, section) = handbook
        .split_once("### User dictionaries (`--dict`)")
        .expect("section on dictionaries");
    let block = |language: &str| {
        let (_, rest) = section
            .split_once(&format!("```{language}\n"))
            .expect("code block");
        rest.split_once("```").expect("end of code block").0
    };
    let dir = project("handbook");
    let path = write_raw_dict(&dir, "words.json", block("json"));
    assert!(block("text").contains("kalau"));
    assert_accepted_and_runs(&dir, block("text"), &path, "1\n");
}
