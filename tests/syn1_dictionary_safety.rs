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

fn core_map() -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(
        &std::fs::read_to_string(root.join("dict/core_map.json")).expect("read core map"),
    )
    .expect("parse core map")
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

fn source_path(dir: &Path, source: &str) -> PathBuf {
    let path = dir.join("main.ldx");
    std::fs::write(&path, source).expect("write source");
    path
}

fn invoke(command: &str, dir: &Path, source: &Path, dict: &Path) -> Output {
    let output = if command == "check" {
        Command::new(bin())
            .args([
                "check",
                source.to_str().unwrap(),
                "--dict",
                dict.to_str().unwrap(),
            ])
            .current_dir(dir)
            .output()
            .expect("spawn logicodex check")
    } else {
        Command::new(bin())
            .args([
                "compile",
                source.to_str().unwrap(),
                "-o",
                dir.join("main").to_str().unwrap(),
                "--dict",
                dict.to_str().unwrap(),
            ])
            .current_dir(dir)
            .output()
            .expect("spawn logicodex compile")
    };
    assert!(
        !output.stdout.is_empty() || !output.stderr.is_empty() || output.status.success(),
        "{command} produced no observable result"
    );
    output
}

fn invoke_limited(command: &str, dir: &Path, source: &Path, dict: &Path) -> Output {
    let output_path = dir.join("main");
    let output_path = output_path.to_str().unwrap();
    let args = if command == "check" {
        vec![
            "check",
            source.to_str().unwrap(),
            "--dict",
            dict.to_str().unwrap(),
        ]
    } else {
        vec![
            "compile",
            source.to_str().unwrap(),
            "-o",
            output_path,
            "--dict",
            dict.to_str().unwrap(),
        ]
    };
    let mut shell = Command::new("bash");
    shell
        .args(["-c", "ulimit -v 1048576; exec timeout 5s \"$@\"", "syn1"])
        .arg(bin())
        .args(args)
        .current_dir(dir);
    shell.output().expect("spawn limited logicodex command")
}

fn run_pair(dir: &Path, source: &str, dict: &Path) -> (Output, Output) {
    let src = source_path(dir, source);
    (
        invoke("check", dir, &src, dict),
        invoke("compile", dir, &src, dict),
    )
}

fn assert_refused(dir: &Path, source: &str, dict: &Path, label: &str) {
    let (check, compile) = run_pair(dir, source, dict);
    for (command, output) in [("check", check), ("compile", compile)] {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "{label}: {command} unexpectedly accepted:\n{text}"
        );
        assert!(!text.is_empty(), "{label}: {command} found nothing to test");
    }
}

fn assert_accepted_and_runs(dir: &Path, source: &str, dict: &Path, expected: &str) {
    let src = source_path(dir, source);
    let check = invoke("check", dir, &src, dict);
    assert!(
        check.status.success(),
        "check rejected accepted case:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let compile = invoke("compile", dir, &src, dict);
    assert!(
        compile.status.success(),
        "compile rejected accepted case:\n{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(dir.join("main"))
        .current_dir(dir)
        .output()
        .expect("run accepted SYN-1 program");
    assert!(run.status.success(), "accepted program failed to run");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected);
}

fn add_token_alias(dict: &mut Value, identity: &str, alias: &str) {
    dict["tokens"][identity]["aliases"]
        .as_array_mut()
        .expect("token aliases")
        .push(Value::String(alias.to_owned()));
}

fn replace_token_spelling(dict: &mut Value, identity: &str, spelling: &str) {
    dict["tokens"][identity]["expert"] = Value::String(spelling.to_owned());
    dict["tokens"][identity]["primary_ms"] = Value::String(spelling.to_owned());
    dict["tokens"][identity]["aliases"] = json!([]);
}

fn add_identifier_alias(dict: &mut Value, canonical: &str, alias: &str) {
    dict["identifiers"][canonical]["aliases"]
        .as_array_mut()
        .expect("identifier aliases")
        .push(Value::String(alias.to_owned()));
}

fn add_plus_symbol(dict: &mut Value) {
    add_token_alias(dict, "PLUS", "-");
}

fn add_let_if(dict: &mut Value) {
    add_token_alias(dict, "LET", "if");
}

fn add_builtin_name(dict: &mut Value) {
    add_identifier_alias(dict, "text_clear", "text_len");
}

fn add_empty_symbol(dict: &mut Value) {
    replace_token_spelling(dict, "IF", "");
}

fn add_space_spelling(dict: &mut Value) {
    add_token_alias(dict, "IF", "ka lau");
}

#[test]
fn five_known_dictionary_safety_rows_are_refused_before_source() {
    let cases: [(&str, fn(&mut Value), &str); 5] = [
        ("plus_symbol", add_plus_symbol, "print 5 - 3;\n"),
        ("let_if", add_let_if, "if true begin print 1; end\n"),
        ("builtin_name", add_builtin_name, "print text_len(\"x\");\n"),
        ("empty_symbol", add_empty_symbol, "print 1 @ 2;\n"),
        (
            "space_spelling",
            add_space_spelling,
            "ka lau true begin print 1; end\n",
        ),
    ];
    for (name, edit, source) in cases {
        let dir = project(name);
        let mut dict = core_map();
        edit(&mut dict);
        let path = write_dict(&dir, "dict.json", &dict);
        if name == "empty_symbol" {
            let src = source_path(&dir, source);
            for command in ["check", "compile"] {
                let output = invoke_limited(command, &dir, &src, &path);
                let text = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                assert!(
                    !output.status.success(),
                    "empty symbol was accepted by {command}: {text}"
                );
                assert!(
                    text.contains("dictionary"),
                    "empty symbol lacked a dictionary diagnostic: {text}"
                );
            }
        } else {
            assert_refused(&dir, source, &path, name);
        }
    }
}

#[test]
fn reserved_loop_and_constructor_names_need_the_same_target() {
    let dir = project("reserved_targets");
    let mut dict = core_map();
    for alias in ["for", "in", "Some", "None", "Ok", "Err"] {
        add_identifier_alias(&mut dict, "text_clear", alias);
    }
    let path = write_dict(&dir, "dict.json", &dict);
    assert_refused(
        &dir,
        "print 1;\n",
        &path,
        "reserved names with another target",
    );
}

#[test]
fn keyword_and_builtin_name_conflicts_are_refused() {
    let dir = project("keyword_builtin_conflict");
    let mut dict = core_map();
    add_identifier_alias(&mut dict, "text_clear", "if");
    add_identifier_alias(&mut dict, "text_len", "text_clear");
    let path = write_dict(&dir, "dict.json", &dict);
    assert_refused(
        &dir,
        "if true begin print 1; end\n",
        &path,
        "keyword/builtin conflict",
    );
}

#[test]
fn duplicate_keys_and_conflicting_aliases_are_refused() {
    let dir = project("duplicates");
    let duplicate = dir.join("duplicate.json");
    std::fs::write(
        &duplicate,
        r#"{"tokens":{"IF":{"expert":"IF","primary_ms":"JIKA","aliases":["if"]},"IF":{"expert":"IF","primary_ms":"JIKA","aliases":["kalau"]}}}"#,
    )
    .expect("write duplicate-key dictionary");
    assert_refused(
        &dir,
        "kalau true begin print 1; end\n",
        &duplicate,
        "duplicate JSON key",
    );

    let mut dict = core_map();
    add_identifier_alias(&mut dict, "text_clear", "text_len");
    add_identifier_alias(&mut dict, "text_copy", "array_len");
    let path = write_dict(&dir, "conflicts.json", &dict);
    let (check, compile) = run_pair(&dir, "print text_len(\"x\");\n", &path);
    for output in [check, compile] {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "conflicting aliases were accepted: {text}"
        );
        assert!(
            text.contains("array_len") && text.contains("text_len"),
            "conflicts were not all reported: {text}"
        );
    }
}

#[test]
fn unknown_identifier_canonical_is_refused() {
    let dir = project("unknown_canonical");
    let mut dict = core_map();
    dict["identifiers"]["new_name"] = json!({
        "canonical": "does_not_exist",
        "primary_ms": "nama_baru",
        "aliases": []
    });
    let path = write_dict(&dir, "dict.json", &dict);
    assert_refused(&dir, "print 1;\n", &path, "unknown identifier canonical");
}

#[test]
fn accepted_new_word_full_copy_old_format_and_empty_dictionary_run() {
    let source = "kalau true begin print 7; end\n";
    let dir = project("accepted_v2");
    let mut dict = core_map();
    add_token_alias(&mut dict, "IF", "kalau");
    let path = write_dict(&dir, "dict.json", &dict);
    assert_accepted_and_runs(&dir, source, &path, "7\n");

    let old_dir = project("accepted_v1");
    let old = json!({"tokens": [{"identity": "IF", "lexemes": ["IF", "kalau"]}]});
    let old_path = write_dict(&old_dir, "dict.json", &old);
    assert_accepted_and_runs(&old_dir, source, &old_path, "7\n");

    let empty_dir = project("accepted_empty");
    let empty_path = write_dict(
        &empty_dir,
        "dict.json",
        &json!({"tokens": {}, "identifiers": {}}),
    );
    assert_accepted_and_runs(&empty_dir, "print 7;\n", &empty_path, "7\n");
}

#[test]
fn normal_variable_name_stays_valid_with_a_dictionary() {
    let dir = project("ordinary_identifier");
    let mut dict = core_map();
    add_token_alias(&mut dict, "IF", "kalau");
    let path = write_dict(&dir, "dict.json", &dict);
    assert_accepted_and_runs(
        &dir,
        "let normal_name: I64 = 7; print normal_name;\n",
        &path,
        "7\n",
    );
}
