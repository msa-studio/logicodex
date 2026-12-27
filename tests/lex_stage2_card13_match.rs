//! LEX-BC Stage 2 Card 13 (RFC `rfc-lex-bc.md` P0-3, DF-6): `match` is checked
//! by `semantic_gate`. Every case runs in the root file and in an imported
//! module, in English and in Malay.

use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str, main: &str, module: Option<&str>) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ldx_card13_{name}_{}_{seq}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    std::fs::write(dir.join("main.ldx"), main).expect("write source");
    if let Some(module) = module {
        std::fs::write(dir.join("ops.ldx"), module).expect("write module");
    }
    dir
}

fn compile(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .env("LOGICODEX_STD", concat!(env!("CARGO_MANIFEST_DIR"), "/lib"))
        .args(args)
        .output()
        .expect("compile");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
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
            "struct" => "BENTUK",
            "enum" => "PILIHAN",
            "match" => "PADAN",
            "Some" => "ADA",
            "None" => "TIADA",
            "Ok" => "JADI",
            "Err" => "RALAT",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// The root and imported forms of one program, in both languages.
fn forms(decls: &str, body: &str) -> [(&'static str, String, Option<String>); 4] {
    let root = format!("{decls}{body}");
    let module = format!("public function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n".to_string();
    [
        ("en_root", root.clone(), None),
        ("ms_root", malay(&root), None),
        ("en_module", main.clone(), Some(module.clone())),
        ("ms_module", main, Some(malay(&module))),
    ]
}

/// `(code, span, message)` of each diagnostic in a compiler report.
fn diagnostics(text: &str) -> Vec<(String, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(code) = line.strip_prefix("code: ") {
            let span = lines.get(at + 1).copied().unwrap_or_default();
            let message = lines.get(at + 2).copied().unwrap_or_default();
            found.push((code.to_string(), span.to_string(), message.to_string()));
        }
    }
    found
}

/// Every form fails with exactly the listed codes, in order, in both
/// languages. Returns the English and Malay diagnostics of the root form.
fn rejects(
    name: &str,
    decls: &str,
    body: &str,
    codes: &[&str],
) -> [Vec<(String, String, String)>; 2] {
    let mut root = Vec::new();
    for (form, main, module) in forms(decls, body) {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted\n{main}\n{module:?}");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            assert!(!text.contains("0:0"), "{form} {lang}: {text}");
            for (_, span, _) in &found {
                assert!(span.starts_with("span: "), "{form} {lang}: {text}");
            }
            if form == "en_root" {
                root.push(found);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    let ms = root.pop().expect("ms");
    let en = root.pop().expect("en");
    [en, ms]
}

/// The column of `col` (English source) in the Malay source of the same line.
fn column_in(ms: bool, line: Option<&str>, col: usize) -> usize {
    match (ms, line) {
        (true, Some(line)) if col > 1 => malay(&line[..col - 1]).chars().count() + 1,
        _ => col,
    }
}

fn starts_at(diagnostic: &(String, String, String), at: &str) {
    assert!(
        diagnostic.1.starts_with(&format!("span: main.ldx:{at}-")),
        "{diagnostic:?} should start at {at}"
    );
}

// ---- card 12 leftovers ---------------------------------------------------

#[test]
fn an_unknown_payload_type_is_reported_once() {
    let [en, ms] = rejects(
        "payload_unknown",
        "enum P begin A(Foo); end\n",
        "let n: I64 = 0;\n",
        &["LDX-0132"],
    );
    assert_eq!(en[0].2, "Error: Type `Foo` was not found");
    assert!(ms[0].2.contains("`Foo`"), "{ms:?}");
    starts_at(&en[0], "1:16");
}

#[test]
fn a_struct_holding_itself_by_value_is_a_recursive_field() {
    for (name, decls, field, at) in [
        ("direct", "struct S begin g: S; end\n", "g", "1:1"),
        (
            "generic",
            "struct S begin g: G<S>; end\nenum G<T> begin A(T); B; end\n",
            "g",
            "1:1",
        ),
        ("option", "struct H begin o: Option<H>; end\n", "o", "1:1"),
    ] {
        let [en, _] = rejects(name, decls, "let n: I64 = 0;\n", &["LDX-0096"]);
        let owner = decls.split_whitespace().nth(1).expect("struct name");
        assert_eq!(
            en[0].2,
            format!("Error: Struct `{owner}` contains recursive by-value field `{field}`"),
            "{name}"
        );
        starts_at(&en[0], at);
    }
}

// ---- `match` checked by the gate ----------------------------------------

const COLOR: &str = "enum Color begin\n Red;\n Green;\n Blue;\nend\n";
const OTHER: &str = "enum Other begin\n Red;\n Cyan;\nend\n";

/// Position of `line` (1-based, inside `body`) in the root form.
fn at(decls: &str, line: usize, col: usize) -> String {
    format!("{}:{col}", decls.lines().count() + line)
}

fn arm(pattern: &str) -> String {
    format!(" {pattern} => begin print 1; end")
}

fn one_match(value_decl: &str, arms: &[String]) -> String {
    format!(
        "{value_decl}\nmatch {} begin\n{}\nend\n",
        value_decl_name(value_decl),
        arms.join(",\n")
    )
}

fn value_decl_name(value_decl: &str) -> &str {
    value_decl
        .strip_prefix("let ")
        .and_then(|rest| rest.split(':').next())
        .expect("a let")
}

fn expect(name: &str, decls: &str, body: &str, expected: &[(&str, usize, usize, &str)]) {
    let codes: Vec<&str> = expected.iter().map(|e| e.0).collect();
    let [en, _ms] = rejects(name, decls, body, &codes);
    for (found, (_, line, col, message)) in en.iter().zip(expected) {
        starts_at(found, &at(decls, *line, *col));
        assert_eq!(&found.2, message, "{name}");
    }
}

fn not_covered(enum_variant: &str) -> String {
    format!("Error: `match` does not cover `{enum_variant}`; add an arm for it or a `_` arm")
}

#[test]
fn a_missing_variant_is_named_for_each_kind_of_enum() {
    expect(
        "missing_plain",
        COLOR,
        &one_match("let c: Color = Color::Red;", &[arm("Color::Red")]),
        &[
            ("LDX-0202", 2, 7, &not_covered("Color::Green")),
            ("LDX-0202", 2, 7, &not_covered("Color::Blue")),
        ],
    );
    expect(
        "missing_payload",
        "enum E begin\n A(I64);\n B;\n C(U8);\nend\n",
        &one_match("let e: E = E::B;", &[arm("E::A(v)"), arm("E::B")]),
        &[("LDX-0202", 2, 7, &not_covered("E::C"))],
    );
    expect(
        "missing_generic",
        "enum G<T> begin\n A(T);\n B;\nend\n",
        &one_match("let g: G<I64> = G::B;", &[arm("G::A(v)")]),
        &[("LDX-0202", 2, 7, &not_covered("G::B"))],
    );
    expect(
        "missing_option",
        "",
        &one_match("let o: Option<I64> = None;", &[arm("Some(v)")]),
        &[("LDX-0202", 2, 7, &not_covered("Option::None"))],
    );
    expect(
        "missing_result",
        "",
        &one_match("let r: Result<I64, I64> = Ok(1);", &[arm("Ok(v)")]),
        &[("LDX-0202", 2, 7, &not_covered("Result::Err"))],
    );
}

#[test]
fn an_integer_or_text_match_needs_a_wildcard() {
    let needs = |ty: &str| format!("Error: `match` on {ty} needs a `_` arm");
    expect(
        "int_no_wildcard",
        "",
        &one_match("let n: I64 = 3;", &[arm("1"), arm("2")]),
        &[("LDX-0203", 2, 7, &needs("I64"))],
    );
    expect(
        "text_no_wildcard",
        "",
        &one_match("let s: STR[8] = \"ab\";", &[arm("\"ab\"")]),
        &[("LDX-0203", 2, 7, &needs("STR[8]"))],
    );
    // `true` and `false` stay rejected as patterns, so a `Bool` always needs `_`.
    expect(
        "bool_no_wildcard",
        "",
        &one_match("let b: Bool = true;", &[arm("1")]),
        &[
            (
                "LDX-0206",
                3,
                2,
                "Error: This arm does not fit a value of type Bool",
            ),
            ("LDX-0203", 2, 7, &needs("Bool")),
        ],
    );
}

#[test]
fn an_arm_after_a_wildcard_can_never_run() {
    let never = "Error: This arm comes after `_`, so it can never run";
    expect(
        "after_wildcard",
        "",
        &one_match("let n: I64 = 3;", &[arm("1"), arm("_"), arm("3")]),
        &[("LDX-0204", 5, 2, never)],
    );
    expect(
        "second_wildcard",
        "",
        &one_match("let n: I64 = 3;", &[arm("_"), arm("_")]),
        &[("LDX-0204", 4, 2, never)],
    );
    // An arm after `_` gets this error only, also when it repeats an earlier arm.
    expect(
        "repeat_after_wildcard",
        "",
        &one_match("let n: I64 = 3;", &[arm("1"), arm("_"), arm("1")]),
        &[("LDX-0204", 5, 2, never)],
    );
    expect(
        "enum_after_wildcard",
        COLOR,
        &one_match("let c: Color = Color::Red;", &[arm("_"), arm("Color::Red")]),
        &[("LDX-0204", 4, 2, never)],
    );
}

#[test]
fn a_repeated_arm_is_rejected_also_when_spelled_differently() {
    let repeats = |pattern: &str| format!("Error: Arm `{pattern}` repeats an earlier arm");
    expect(
        "repeat_int",
        "",
        &one_match("let n: I64 = 3;", &[arm("1"), arm("2"), arm("1"), arm("_")]),
        &[("LDX-0205", 5, 2, &repeats("1"))],
    );
    expect(
        "repeat_char_and_code",
        "",
        &one_match("let u: U8 = 97u8;", &[arm("'a'"), arm("97"), arm("_")]),
        &[("LDX-0205", 4, 2, &repeats("97"))],
    );
    expect(
        "repeat_variant",
        COLOR,
        &one_match(
            "let c: Color = Color::Red;",
            &[arm("Color::Red"), arm("Color::Red"), arm("_")],
        ),
        &[("LDX-0205", 4, 2, &repeats("Color::Red"))],
    );
    expect(
        "repeat_text",
        "",
        &one_match(
            "let s: STR[8] = \"ab\";",
            &[arm("\"ab\""), arm("\"ab\""), arm("_")],
        ),
        &[("LDX-0205", 4, 2, &repeats("\"ab\""))],
    );
}

#[test]
fn an_arm_that_does_not_fit_the_value_is_rejected() {
    let fits = |ty: &str| format!("Error: This arm does not fit a value of type {ty}");
    expect(
        "text_on_int",
        "",
        &one_match("let n: I64 = 3;", &[arm("\"a\""), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("I64"))],
    );
    expect(
        "char_on_int",
        "",
        &one_match("let n: I64 = 3;", &[arm("'a'"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("I64"))],
    );
    expect(
        "enum_on_int",
        COLOR,
        &one_match("let n: I64 = 3;", &[arm("Color::Red"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("I64"))],
    );
    expect(
        "some_on_int",
        "",
        &one_match("let n: I64 = 3;", &[arm("Some(v)"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("I64"))],
    );
    expect(
        "none_on_int",
        "",
        &one_match("let n: I64 = 3;", &[arm("None"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("I64"))],
    );
    expect(
        "ok_on_option",
        "",
        &one_match("let o: Option<I64> = None;", &[arm("Ok(v)"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("Option<I64>"))],
    );
    expect(
        "int_on_enum",
        COLOR,
        &one_match("let c: Color = Color::Red;", &[arm("1"), arm("_")]),
        &[("LDX-0206", 3, 2, &fits("Color"))],
    );
    // A literal of the right kind that does not fit keeps its range error.
    expect(
        "out_of_range",
        "",
        &one_match("let u: U8 = 97u8;", &[arm("300"), arm("_")]),
        &[(
            "LDX-0081",
            3,
            2,
            "Error: Integer literal 300 is out of range for type U8",
        )],
    );
}

#[test]
fn an_arm_of_another_enum_is_rejected_and_does_not_cover() {
    let other =
        format!("{COLOR}{OTHER}enum H<T> begin\n A(T);\nend\nenum G<T> begin\n A(T);\n B;\nend\n");
    expect(
        "other_plain",
        &other,
        &one_match("let c: Color = Color::Red;", &[arm("Other::Red"), arm("_")]),
        &[(
            "LDX-0107",
            3,
            2,
            "Error: Enum variant `Other::Red` does not match expected enum `Color` in match",
        )],
    );
    // It does not count as covering `Color::Red`.
    expect(
        "other_does_not_cover",
        &other,
        &one_match(
            "let c: Color = Color::Red;",
            &[arm("Other::Red"), arm("Color::Green"), arm("Color::Blue")],
        ),
        &[
            (
                "LDX-0107",
                3,
                2,
                "Error: Enum variant `Other::Red` does not match expected enum `Color` in match",
            ),
            ("LDX-0202", 2, 7, &not_covered("Color::Red")),
        ],
    );
    expect(
        "other_generic",
        &other,
        &one_match("let g: G<I64> = G::B;", &[arm("H::A(v)"), arm("_")]),
        &[(
            "LDX-0107",
            3,
            2,
            "Error: Enum variant `H::A` does not match expected enum `G` in match",
        )],
    );
}

#[test]
fn an_undefined_matched_value_has_its_own_error_only() {
    let not_found = "Error: Name 'zz' was not found";
    expect(
        "only_wildcard",
        "",
        "match zz begin\n _ => begin print 1; end\nend\n",
        &[("LDX-0122", 1, 7, not_found)],
    );
    expect(
        "with_arms",
        "",
        "match zz begin\n 1 => begin print 1; end,\n 2 => begin print 2; end\nend\n",
        &[("LDX-0122", 1, 7, not_found)],
    );
    expect(
        "variant_arms",
        COLOR,
        "match zz begin\n Color::Red => begin print 1; end\nend\n",
        &[("LDX-0122", 1, 7, not_found)],
    );
}

#[test]
fn a_binding_name_may_not_be_repeated_in_one_arm() {
    expect(
        "duplicate_binding",
        "enum P begin\n A(I64, I64);\nend\n",
        "let p: P = P::A(1, 2);\nmatch p begin\n P::A(x, x) => begin print x; end\nend\n",
        &[(
            "LDX-0001",
            3,
            2,
            "Error: Name 'x' is defined more than once",
        )],
    );
}

#[test]
fn a_built_in_pattern_needs_a_type_in_the_root_and_in_a_module() {
    expect(
        "match_none",
        "",
        "match None begin\n Some(v) => begin print 1; end,\n None => begin print 2; end\nend\n",
        &[(
            "LDX-0012",
            1,
            7,
            "Error: Type parameter `T` of `Option` cannot be inferred; add a type annotation to the binding",
        )],
    );
}

fn runs(name: &str, decls: &str, body: &str, expected: &str) {
    for (form, main, module) in forms(decls, body) {
        let id = format!("{name}_{form}");
        if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            return;
        }
        let dir = project(&id, &main, module.as_deref());
        let (ok, text) = compile(&dir, &["compile", "main.ldx"]);
        assert!(ok, "{id}\n{main}\n{module:?}\n{text}");
        let run = Command::new(dir.join("main")).output().expect("run");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(run.status.code(), Some(0), "{id}");
        assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{id}");
    }
}

#[test]
fn a_complete_or_wildcard_match_runs_as_before() {
    runs(
        "accepted",
        &format!("{COLOR}enum E begin\n A(I64);\n B;\nend\nfunction c() -> Color begin\n print 900;\n return Color::Blue;\nend\n"),
        "match c() begin\n Color::Red => begin print 1; end,\n Color::Green => begin print 2; end,\n Color::Blue => begin print 3; end\nend\n\
let e: E = E::A(7);\nmatch e begin\n E::A(v) => begin print v; end,\n E::B => begin print 0; end\nend\n\
let o: Option<I64> = Some(4);\nmatch o begin\n None => begin print 0; end,\n Some(v) => begin print v; end\nend\n\
let n: I64 = 5;\nmatch n begin\n 1 => begin print 1; end,\n _ => begin print 8; end\nend\n\
let u: U8 = 97u8;\nmatch u begin\n 'b' => begin print 1; end,\n _ => begin print 9; end\nend\n\
let k: Color = Color::Green;\nmatch k begin\n Color::Red => begin print 1; end,\n _ => begin print 5; end\nend\n",
        "900\n3\n7\n4\n8\n9\n5\n",
    );
}

// ---- review repairs: every matched value and arm is checked ---------------

const WILD: &str = " _ => begin print 1; end\n";

#[test]
fn a_single_variant_match_still_checks_its_matched_value() {
    let one = "enum E begin\n A;\nend\n";
    rejects(
        "single_variant_const_index",
        one,
        "let a: [E; 1] = [E::A];\nmatch a[3] begin\n E::A => begin print 1; end\nend\n",
        &["LDX-0023"],
    );
    // The same access beside a wildcard arm.
    rejects(
        "wildcard_const_index",
        one,
        "let a: [E; 1] = [E::A];\nmatch a[3] begin\n E::A => begin print 1; end,\n _ => begin print 2; end\nend\n",
        &["LDX-0023"],
    );
}

#[test]
fn a_wildcard_only_match_still_checks_its_matched_value() {
    rejects(
        "moved_aggregate",
        "",
        &format!("let a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n{WILD}end\n"),
        &["LDX-0021"],
    );
    rejects(
        "field_of_scalar",
        "",
        &format!("let x: I64 = 1;\nmatch x.zz begin\n{WILD}end\n"),
        &["LDX-0066"],
    );
    rejects(
        "index_out_of_range",
        "",
        &format!("let a: [I64; 2] = [1, 2];\nmatch a[5] begin\n{WILD}end\n"),
        &["LDX-0023"],
    );
    rejects(
        "unknown_function",
        "",
        &format!("match nope() begin\n{WILD}end\n"),
        &["LDX-0123"],
    );
    // The control: the same moved value is rejected by `print`.
    rejects(
        "moved_aggregate_print",
        "",
        "let a: STR[8] = \"hello\";\nlet b = a;\nprint a;\n",
        &["LDX-0021"],
    );
}

#[test]
fn a_moved_or_invalid_value_is_rejected_with_arms_too() {
    rejects(
        "moved_with_arms",
        "",
        "let a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n \"hello\" => begin print 1; end,\n _ => begin print 2; end\nend\n",
        &["LDX-0021"],
    );
}

#[test]
fn an_arm_after_a_wildcard_has_no_error_of_its_own_kind() {
    let never = "Error: This arm comes after `_`, so it can never run";
    expect(
        "built_in_after_wildcard",
        "",
        "let x: I64 = 1;\nmatch x begin\n _ => begin print 1; end,\n None => begin print 2; end\nend\n",
        &[("LDX-0204", 4, 2, never)],
    );
    expect(
        "some_after_wildcard_on_int",
        "",
        "let x: I64 = 1;\nmatch x begin\n _ => begin print 1; end,\n Some(v) => begin print v; end\nend\n",
        &[("LDX-0204", 4, 2, never)],
    );
    expect(
        "variant_after_wildcard_on_option",
        "",
        "let x: Option<I64> = Some(1);\nmatch x begin\n _ => begin print 1; end,\n Some(v) => begin print v; end\nend\n",
        &[("LDX-0204", 4, 2, never)],
    );
    expect(
        "other_enum_after_wildcard_on_option",
        "enum Q<T> begin\n A(T);\nend\n",
        "let x: Option<I64> = Some(1);\nmatch x begin\n _ => begin print 1; end,\n Q::A(v) => begin print v; end\nend\n",
        &[("LDX-0204", 4, 2, never)],
    );
}

#[test]
fn a_literal_arm_on_a_generic_enum_does_not_fit_it() {
    let fits = |ty: &str| format!("Error: This arm does not fit a value of type {ty}");
    expect(
        "literal_between_option_arms",
        "",
        "let x: Option<I64> = Some(1);\nmatch x begin\n Some(v) => begin print v; end,\n 1 => begin print 1; end,\n _ => begin print 2; end\nend\n",
        &[("LDX-0206", 4, 2, &fits("Option<I64>"))],
    );
    expect(
        "literal_between_result_arms",
        "",
        "let x: Result<I64, I64> = Ok(1);\nmatch x begin\n Ok(v) => begin print v; end,\n 1 => begin print 1; end,\n _ => begin print 2; end\nend\n",
        &[("LDX-0206", 4, 2, &fits("Result<I64, I64>"))],
    );
    expect(
        "literal_before_option_arm",
        "",
        "let x: Option<I64> = Some(1);\nmatch x begin\n 1 => begin print 1; end,\n Some(v) => begin print v; end,\n _ => begin print 2; end\nend\n",
        &[("LDX-0206", 3, 2, &fits("Option<I64>"))],
    );
}

// ---- repair 2: one diagnostic per fault, at the span of its own cause ------

/// Every form fails with exactly the listed diagnostics, in order. A line is
/// 1-based inside `body`; a form gets its own file and offset. The start is
/// checked in each form and language, the end in English.
fn rejects_exactly(name: &str, decls: &str, body: &str, expected: &[(&str, usize, usize, usize)]) {
    let codes: Vec<&str> = expected.iter().map(|e| e.0).collect();
    for (form, main, module) in forms(decls, body) {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        let (file, offset) = if module.is_some() {
            ("ops.ldx", 1)
        } else {
            ("main.ldx", decls.lines().count())
        };
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} {lang}: {text}");
            for (diagnostic, (_, line, col, end)) in found.iter().zip(expected) {
                let col = column_in(form.starts_with("ms_"), body.lines().nth(line - 1), *col);
                let start = format!("span: {file}:{}:{col}-", line + offset);
                assert!(diagnostic.1.starts_with(&start), "{form} {lang}: {text}");
                if lang == "en" && form.starts_with("en_") {
                    let whole = format!("{start}{}:{end}", line + offset);
                    assert_eq!(diagnostic.1, whole, "{form} {lang}: {text}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

const Q: &str = "enum Q<T> begin\n A(T);\nend\n";

#[test]
fn a_generic_enum_arm_after_a_wildcard_is_only_unreachable() {
    rejects_exactly(
        "generic_after_wildcard",
        Q,
        "let x: I64 = 1;\nmatch x begin\n _ => begin print 1; end,\n Q::A(v) => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 31)],
    );
    // The valid arm of a plain enum is not rejected beside it.
    rejects_exactly(
        "plain_and_generic_after_wildcard",
        &format!("enum E begin\n A;\nend\n{Q}"),
        "let x: E = E::A;\nmatch x begin\n E::A => begin print 1; end,\n _ => begin print 1; end,\n Q::A(v) => begin print 1; end\nend\n",
        &[("LDX-0204", 5, 2, 31)],
    );
}

#[test]
fn an_undefined_matched_value_of_a_generic_enum_has_its_own_error_only() {
    rejects_exactly(
        "undefined_generic",
        Q,
        "match zz begin\n Q::A(v) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0122", 1, 7, 9)],
    );
}

#[test]
fn an_invalid_matched_value_is_reported_once_where_it_is_written() {
    let arms = " 1 => begin print 1; end,\n 2 => begin print 1; end,\n _ => begin print 1; end\n";
    rejects_exactly(
        "index_many_arms",
        "",
        &format!("let a: [I64; 1] = [1];\nmatch a[3] begin\n{arms}end\n"),
        &[("LDX-0023", 2, 7, 11)],
    );
    rejects_exactly(
        "field_many_arms",
        "",
        &format!("let x: I64 = 1;\nmatch x.zz begin\n{arms}end\n"),
        &[("LDX-0066", 2, 7, 11)],
    );
    rejects_exactly(
        "call_many_arms",
        "",
        &format!("match nope() begin\n{arms}end\n"),
        &[("LDX-0123", 1, 7, 13)],
    );
    rejects_exactly(
        "undefined_many_arms",
        "",
        &format!("match zz begin\n{arms}end\n"),
        &[("LDX-0122", 1, 7, 9)],
    );
    rejects_exactly(
        "moved_many_arms",
        "",
        "let a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n \"a\" => begin print 1; end,\n \"b\" => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0021", 3, 7, 8)],
    );
    rejects_exactly(
        "variant_index_many_arms",
        COLOR,
        "let a: [Color; 1] = [Color::Red];\nmatch a[3] begin\n Color::Red => begin print 1; end,\n Color::Green => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0023", 2, 7, 11)],
    );
}

#[test]
fn one_wrong_arm_does_not_hide_another_or_the_missing_coverage() {
    let fits = |ty: &str| format!("Error: This arm does not fit a value of type {ty}");
    expect(
        "two_wrong_arms",
        "",
        "let x: I64 = 1;\nmatch x begin\n None => begin print 1; end,\n \"a\" => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[
            ("LDX-0206", 3, 2, &fits("I64")),
            ("LDX-0206", 4, 2, &fits("I64")),
        ],
    );
    rejects_exactly(
        "two_wrong_arms_spans",
        "",
        "let x: I64 = 1;\nmatch x begin\n None => begin print 1; end,\n \"a\" => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0206", 3, 2, 28), ("LDX-0206", 4, 2, 27)],
    );
    rejects_exactly(
        "wrong_arm_and_missing_none",
        "",
        "let o: Option<I64> = Some(1);\nmatch o begin\n Some(v) => begin print v; end,\n Ok(w) => begin print w; end\nend\n",
        &[("LDX-0206", 4, 2, 29), ("LDX-0202", 2, 7, 8)],
    );
}

#[test]
fn an_out_of_range_arm_keeps_its_range_error_without_a_wildcard() {
    rejects_exactly(
        "range_with_wildcard",
        "",
        "let u: U8 = 97u8;\nmatch u begin\n 300 => begin print 1; end,\n _ => begin print 2; end\nend\n",
        &[("LDX-0081", 3, 2, 27)],
    );
    rejects_exactly(
        "range_without_wildcard",
        "",
        "let u: U8 = 97u8;\nmatch u begin\n 300 => begin print 1; end\nend\n",
        &[("LDX-0203", 2, 7, 8), ("LDX-0081", 3, 2, 27)],
    );
}

// ---- repair 3: payload arity belongs to the gate, at the span of its arm ----

const G: &str = "enum G<T> begin\n A(T);\n B;\nend\n";

#[test]
fn an_arm_after_a_wildcard_is_unreachable_whatever_its_payload() {
    rejects_exactly(
        "arity_after_wildcard",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n _ => begin print 1; end,\n G::A => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 28)],
    );
    rejects_exactly(
        "excess_after_wildcard",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n _ => begin print 1; end,\n G::A(a, b) => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 34)],
    );
    rejects_exactly(
        "plain_payload_after_wildcard",
        "enum E begin\n A;\nend\n",
        "let x: E = E::A;\nmatch x begin\n _ => begin print 1; end,\n E::A(v) => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 31)],
    );
}

#[test]
fn a_payload_error_hides_neither_another_arm_nor_the_missing_coverage() {
    rejects_exactly(
        "arity_and_text_arm",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A => begin print 1; end,\n \"a\" => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 28),
            ("LDX-0206", 4, 2, 27),
            ("LDX-0202", 2, 7, 8),
        ],
    );
    rejects_exactly(
        "mixed_arms",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a, b) => begin print 1; end,\n G::Z => begin print 1; end,\n 1 => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 34),
            ("LDX-0013", 4, 2, 28),
            ("LDX-0206", 5, 2, 25),
            ("LDX-0202", 2, 7, 8),
        ],
    );
}

#[test]
fn a_malformed_payload_points_at_its_own_arm() {
    rejects_exactly(
        "excess_bindings",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a, b) => begin print 1; end,\n G::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 34)],
    );
    rejects_exactly(
        "zero_payload_variant_with_binding",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a) => begin print 1; end,\n G::B(v) => begin print 1; end\nend\n",
        &[("LDX-0014", 4, 2, 31)],
    );
    rejects_exactly(
        "plain_enum_binding",
        "enum E begin\n A;\n B;\nend\n",
        "let x: E = E::A;\nmatch x begin\n E::A(v) => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 31), ("LDX-0202", 2, 7, 8)],
    );
}

// ---- repair 3: the match is checked whole; branches come after acceptance ----

#[test]
fn ownership_is_judged_per_arm_on_the_match_itself() {
    let move_in_one = "let a: STR[8] = \"hello\";\nlet n: I64 = 1;\nmatch n begin\n 1 => begin let b = a; end,\n _ => begin print 2; end\nend\nmatch a begin\n _ => begin print 3; end\nend\n";
    rejects_exactly(
        "moved_in_one_arm",
        "",
        move_in_one,
        &[("LDX-0020", 7, 7, 8)],
    );
    // A move in every arm, and a read in the other, are judged arm by arm.
    runs(
        "moved_in_each_arm",
        "",
        "let a: STR[8] = \"hello\";\nlet n: I64 = 1;\nmatch n begin\n 1 => begin let b = a; print 1; end,\n _ => begin let c = a; print 2; end\nend\n",
        "1\n",
    );
}

// ---- repair 4: a qualified pattern is judged by the gate like a local one ----

const DEP: &str = "public enum G<T> begin\n A(T);\n B;\nend\n";

/// A qualified-pattern program in both languages: its enum in `dep.ldx`, the
/// body in the root and in an imported `ops.ldx` that imports `dep` itself.
/// Every diagnostic is `(code, line inside body, column, end column)`; the
/// start is checked in each form and language, the end in English source, and the
/// root and imported messages must agree.
fn rejects_qualified(name: &str, body: &str, expected: &[(&str, usize, usize, usize)]) {
    let codes: Vec<&str> = expected.iter().map(|e| e.0).collect();
    let mut messages: Vec<Vec<(String, String)>> = Vec::new();
    for (form, lang_ms) in [
        ("root", false),
        ("root", true),
        ("inner", false),
        ("inner", true),
    ] {
        let root = format!("import dep;\n{body}");
        let inner =
            format!("import dep;\npublic function run() -> I64 begin\n{body}return 0;\nend\n");
        let (main, ops, file, offset) = if form == "root" {
            (root, None, "main.ldx", 1)
        } else {
            (
                "import ops;\nlet r: I64 = ops.run();\n".to_string(),
                Some(inner),
                "ops.ldx",
                2,
            )
        };
        let tr = |text: &str| {
            if lang_ms {
                malay(text)
            } else {
                text.to_string()
            }
        };
        let dir = project(
            &format!("{name}_{form}_{lang_ms}"),
            &tr(&main),
            ops.as_deref().map(tr).as_deref(),
        );
        std::fs::write(dir.join("dep.ldx"), tr(DEP)).expect("write dep");
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang_ms} {lang}: accepted");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} ms={lang_ms} {lang}: {text}");
            assert!(!text.contains("__ldx_"), "{form} {lang}: {text}");
            for (diagnostic, (_, line, col, end)) in found.iter().zip(expected) {
                let col = column_in(lang_ms, body.lines().nth(line - 1), *col);
                let start = format!("span: {file}:{}:{col}-", line + offset);
                assert!(diagnostic.1.starts_with(&start), "{form} {lang}: {text}");
                if lang == "en" && !lang_ms {
                    let whole = format!("{start}{}:{end}", line + offset);
                    assert_eq!(diagnostic.1, whole, "{form} {lang}: {text}");
                }
            }
            if lang == "en" {
                messages.push(found.iter().map(|d| (d.0.clone(), d.2.clone())).collect());
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        messages.windows(2).all(|pair| pair[0] == pair[1]),
        "root and imported messages differ: {messages:?}"
    );
}

#[test]
fn a_qualified_arm_after_a_wildcard_is_only_unreachable() {
    rejects_qualified(
        "q_after_wildcard",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n _ => begin print 1; end,\n dep.G::A => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 32)],
    );
}

#[test]
fn a_qualified_payload_error_hides_neither_another_arm_nor_the_coverage() {
    rejects_qualified(
        "q_arity_and_text_arm",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A => begin print 1; end,\n \"a\" => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 32),
            ("LDX-0206", 4, 2, 27),
            ("LDX-0202", 2, 7, 8),
        ],
    );
    rejects_qualified(
        "q_mixed_arms",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a, b) => begin print 1; end,\n dep.G::Z => begin print 1; end,\n 1 => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 38),
            ("LDX-0013", 4, 2, 32),
            ("LDX-0206", 5, 2, 25),
            ("LDX-0202", 2, 7, 8),
        ],
    );
}

#[test]
fn a_qualified_malformed_payload_points_at_its_own_arm() {
    rejects_qualified(
        "q_zero_payload_with_binding",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a) => begin print 1; end,\n dep.G::B(v) => begin print 1; end\nend\n",
        &[("LDX-0014", 4, 2, 35)],
    );
}

/// Lowering resolves the module of a qualified pattern and keeps the arm as
/// written: it neither counts the arm's values nor builds branches, so the
/// arity error comes from the gate, at the arm. (That a rejected match builds no
/// branches at all is `semantic_gate::matches::tests`.)
#[test]
fn a_qualified_pattern_reaches_the_gate_with_its_arm_as_written() {
    use logicodex::ffi::{CallableRegistry, CapabilityPolicy};
    use logicodex::hir::{
        HirControlOrigin, HirItem, HirMatchPattern, HirStmt, LoweringContext, SymbolTable,
        TestSelection,
    };
    use logicodex::lexer::{Lexer, Lexicon};
    use logicodex::module_loader::load_graph;
    use logicodex::parser::{CompilerPipeline, Parser};
    use logicodex::semantic_gate;
    use logicodex::span::DiagnosticCode;
    use logicodex::types::TypeRegistry;

    fn parse(source: &str) -> logicodex::ast::Program {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let lexicon = Lexicon::from_path(&root.join("dict/core_map.json")).expect("dictionary");
        let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
        Parser::new(tokens)
            .with_pipeline(CompilerPipeline::Hir)
            .parse()
            .expect("parse")
    }

    let main = "import dep;\nlet x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a, b) => begin print 1; end,\n dep.G::B(v) => begin print 2; end\nend\n";
    let dir = project("q_gate", main, None);
    std::fs::write(dir.join("dep.ldx"), DEP).expect("write dep");
    let graph =
        load_graph(&dir.join("main.ldx"), &|source, _| Ok(parse(source))).expect("load graph");
    let _ = std::fs::remove_dir_all(&dir);

    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let lowered = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    }
    .lower_module_graph(graph, TestSelection::All)
    .unwrap_or_else(|error| panic!("lowering judges no arm: {error:?}"));

    // Both arms keep their written variant and number of values; no branch was built.
    let kept: Vec<(String, usize)> = lowered
        .module
        .items
        .iter()
        .filter_map(|item| match &item.node {
            HirItem::Function(function) => Some(&function.body.statements),
            _ => None,
        })
        .flatten()
        .filter_map(|stmt| match &stmt.node {
            HirStmt::Match { arms, .. } => Some(arms),
            _ => None,
        })
        .flatten()
        .filter_map(|arm| match &arm.pattern {
            HirMatchPattern::Variant {
                variant, bindings, ..
            } => Some((variant.clone(), bindings.len())),
            _ => None,
        })
        .collect();
    assert_eq!(kept, [("A".to_string(), 2), ("B".to_string(), 1)]);
    let text = format!("{:?}", lowered.module);
    assert!(
        !text.contains(&format!("{:?}", HirControlOrigin::LoweredExhaustiveMatch)),
        "lowering built branches"
    );

    let found = semantic_gate::validate_lowered_module(
        &lowered,
        types,
        CallableRegistry::default(),
        CapabilityPolicy::with_runtime_builtins(),
    )
    .expect_err("the gate rejects both arms");
    let got: Vec<(DiagnosticCode, u32)> = found
        .iter()
        .map(|d| (d.code, d.primary_span.start_line))
        .collect();
    assert_eq!(
        got,
        [
            (DiagnosticCode::TypeMismatch, 4),
            (DiagnosticCode::TypeMismatch, 5)
        ],
        "{found:?}"
    );
}

// ---- repair 5: one error for each wrong arm, in a fixed order of faults ----
//
// An arm that is wrong in several ways draws one error: its payload arity
// (`LDX-0014`) first, then a repeated binding (`LDX-0001`), then a repeated
// variant (`LDX-0205`). An arm after `_` is only `LDX-0204`. The other arms,
// the missing coverage and the range errors are judged on their own.

#[test]
fn an_arm_with_a_wrong_payload_is_not_also_a_repeat() {
    rejects_exactly(
        "arity_not_repeat",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a) => begin print 1; end,\n G::A(b,c) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0014", 4, 2, 33)],
    );
    rejects_qualified(
        "q_arity_not_repeat",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a) => begin print 1; end,\n dep.G::A(b,c) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0014", 4, 2, 37)],
    );
}

#[test]
fn an_arm_with_a_wrong_payload_is_not_also_a_repeated_binding() {
    rejects_exactly(
        "arity_not_binding",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a,a) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 33)],
    );
    rejects_qualified(
        "q_arity_not_binding",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a,a) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 37)],
    );
}

#[test]
fn a_repeated_binding_is_one_error_and_hides_the_repeat() {
    rejects_exactly(
        "binding_not_repeat",
        "enum H<T, U> begin\n A(T, U);\n B;\nend\n",
        "let x: H<I64, I64> = H::B;\nmatch x begin\n H::A(a, b) => begin print 1; end,\n H::A(c, c) => begin print 1; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0001", 4, 2, 34)],
    );
}

#[test]
fn each_wrong_arm_still_draws_its_own_one_error() {
    rejects_exactly(
        "each_wrong_arm",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a,a) => begin print 1; end,\n G::B(v) => begin print 1; end,\n G::Z => begin print 1; end,\n 1 => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 33),
            ("LDX-0014", 4, 2, 31),
            ("LDX-0013", 5, 2, 28),
            ("LDX-0206", 6, 2, 25),
        ],
    );
    rejects_qualified(
        "q_each_wrong_arm",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a,a) => begin print 1; end,\n dep.G::B(v) => begin print 1; end,\n dep.G::Z => begin print 1; end,\n 1 => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 37),
            ("LDX-0014", 4, 2, 35),
            ("LDX-0013", 5, 2, 32),
            ("LDX-0206", 6, 2, 25),
        ],
    );
    // Without a `_`, the wrong arms still cover `A`; only `B` is missing.
    rejects_exactly(
        "wrong_arms_cover",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a,a) => begin print 1; end,\n G::A(b,c) => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 33),
            ("LDX-0014", 4, 2, 33),
            ("LDX-0202", 2, 7, 8),
        ],
    );
}

// ---- repair 6: an unknown variant of a plain enum is the gate's to judge ----

const P: &str = "enum P begin\n A;\n B;\nend\n";

#[test]
fn an_unknown_plain_variant_arm_after_a_wildcard_is_only_unreachable() {
    rejects_exactly(
        "plain_unknown_after_wildcard",
        P,
        "let x: P = P::A;\nmatch x begin\n _ => begin print 1; end,\n P::Z(v) => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 31)],
    );
    rejects_exactly(
        "plain_unknown_bare_after_wildcard",
        P,
        "let x: P = P::A;\nmatch x begin\n _ => begin print 1; end,\n P::Z => begin print 1; end\nend\n",
        &[("LDX-0204", 4, 2, 28)],
    );
}

#[test]
fn an_undefined_matched_value_of_a_plain_enum_has_its_own_error_only() {
    rejects_exactly(
        "undefined_plain_unknown_arm",
        P,
        "match zz begin\n P::Z(v) => begin print 1; end\nend\n",
        &[("LDX-0122", 1, 7, 9)],
    );
}

#[test]
fn an_unknown_plain_variant_arm_hides_neither_another_arm_nor_the_coverage() {
    rejects_exactly(
        "plain_unknown_arm_keeps_others",
        P,
        "let x: P = P::A;\nmatch x begin\n P::A(v) => begin print 1; end,\n P::Z => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 31),
            ("LDX-0130", 4, 2, 28),
            ("LDX-0202", 2, 7, 8),
        ],
    );
    rejects_exactly(
        "plain_unknown_arm_with_binding_keeps_others",
        P,
        "let x: P = P::A;\nmatch x begin\n P::A(v) => begin print 1; end,\n P::Z(w) => begin print 1; end\nend\n",
        &[
            ("LDX-0014", 3, 2, 31),
            ("LDX-0130", 4, 2, 31),
            ("LDX-0202", 2, 7, 8),
        ],
    );
}

#[test]
fn an_unknown_plain_variant_outside_an_arm_keeps_its_constructor_error() {
    rejects_exactly(
        "plain_unknown_constructor",
        P,
        "print P::Z;\n",
        &[("LDX-0130", 1, 1, 12)],
    );
}

// ---- repair 7: return flow, bindings of a malformed arm, the enum of a bare variant ----

/// Like `rejects_exactly`, for a fault inside `decls` (a function): its line is
/// 1-based inside `decls`. Returns the English diagnostics of each form, so a
/// test may also read the messages.
fn rejects_in_decls(
    name: &str,
    decls: &str,
    body: &str,
    expected: &[(&str, usize, usize, usize)],
) -> Vec<(String, Vec<(String, String, String)>)> {
    let codes: Vec<&str> = expected.iter().map(|e| e.0).collect();
    let mut messages = Vec::new();
    for (form, main, module) in forms(decls, body) {
        let dir = project(&format!("{name}_{form}"), &main, module.as_deref());
        let (file, offset) = if module.is_some() {
            ("ops.ldx", 3 + body.lines().count())
        } else {
            ("main.ldx", 0)
        };
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted");
            let found = diagnostics(&text);
            let got: Vec<&str> = found.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(got, codes, "{form} {lang}: {text}");
            for (diagnostic, (_, line, col, end)) in found.iter().zip(expected) {
                let col = column_in(form.starts_with("ms_"), decls.lines().nth(line - 1), *col);
                let start = format!("span: {file}:{}:{col}-", line + offset);
                assert!(diagnostic.1.starts_with(&start), "{form} {lang}: {text}");
                if lang == "en" && form.starts_with("en_") {
                    let whole = format!("{start}{}:{end}", line + offset);
                    assert_eq!(diagnostic.1, whole, "{form} {lang}: {text}");
                }
            }
            messages.push((format!("{form} {lang}"), found));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    messages
}

fn returning(arms: &str) -> String {
    format!("{P}function f(x: P) -> I64 begin\n match x begin\n{arms} end\nend\n")
}

#[test]
fn an_unknown_variant_arm_is_not_an_arm_that_always_runs() {
    // Lines of the declarations: P is 4 lines, `function f` is line 5.
    let decls = returning("  P::A => begin return 1; end,\n  P::Z => begin return 2; end\n");
    rejects_in_decls(
        "flow_unknown_variant",
        &decls,
        "print f(P::A);\n",
        &[
            ("LDX-0130", 8, 3, 30),
            ("LDX-0202", 6, 8, 9),
            ("LDX-0083", 5, 1, 30),
        ],
    );
}

#[test]
fn a_wildcard_and_every_variant_still_end_the_flow() {
    for (name, arms) in [
        (
            "wild",
            "  P::A => begin return 1; end,\n  _ => begin return 2; end\n",
        ),
        (
            "all",
            "  P::A => begin return 1; end,\n  P::B => begin return 2; end\n",
        ),
    ] {
        for (form, main, module) in forms(&returning(arms), "print f(P::A);\n") {
            let dir = project(&format!("flow_ok_{name}_{form}"), &main, module.as_deref());
            let (ok, text) = compile(&dir, &["check", "main.ldx"]);
            assert!(ok, "{name} {form}: {text}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn an_unknown_variant_after_a_wildcard_does_not_change_the_flow() {
    let decls = returning("  _ => begin return 1; end,\n  P::Z => begin return 2; end\n");
    rejects_in_decls(
        "flow_wild_then_unknown",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0204", 8, 3, 30)],
    );
}

#[test]
fn the_binding_of_a_malformed_arm_is_not_a_name_not_found() {
    rejects_exactly(
        "binding_unknown_variant",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print v; end\nend\n",
        &[
            ("LDX-0130", 3, 2, 31),
            ("LDX-0202", 2, 7, 8),
            ("LDX-0202", 2, 7, 8),
        ],
    );
    rejects_exactly(
        "binding_wrong_arity",
        P,
        "let x: P = P::A;\nmatch x begin\n P::A(v) => begin print v; end,\n P::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 31)],
    );
    rejects_exactly(
        "binding_after_wildcard",
        P,
        "let x: P = P::A;\nmatch x begin\n _ => begin print 1; end,\n P::Z(v) => begin print v; end\nend\n",
        &[("LDX-0204", 4, 2, 31)],
    );
}

#[test]
fn an_arm_body_with_a_bad_binding_still_reports_its_own_errors() {
    // `v` is not reported; `w` is no one's binding, and lowering reports it alone.
    rejects_exactly(
        "binding_body_error",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print v; end,\n _ => begin\n print w;\n end\nend\n",
        &[("LDX-0122", 5, 2, 10)],
    );
}

#[test]
fn an_unqualified_unknown_variant_names_its_enum() {
    let body = "let x: P = P::A;\nmatch x begin\n Z => begin print 1; end,\n _ => begin print 2; end\nend\n";
    for (form, main, module) in forms(P, body) {
        let dir = project(&format!("bare_unknown_{form}"), &main, module.as_deref());
        for lang in ["en", "ms"] {
            let (ok, text) = compile(&dir, &["--lang", lang, "check", "main.ldx"]);
            assert!(!ok, "{form} {lang}: accepted");
            let found = diagnostics(&text);
            assert_eq!(found.len(), 1, "{form} {lang}: {text}");
            assert_eq!(found[0].0, "LDX-0130", "{form} {lang}: {text}");
            assert!(found[0].2.contains("P::Z`"), "{form} {lang}: {text}");
            assert!(!found[0].2.contains("`::Z`"), "{form} {lang}: {text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---- repair 8: unreachable arms, invalid bindings, invalid arms beside `_` ----

#[test]
fn an_unreachable_arm_that_does_not_return_has_no_missing_return() {
    let decls = returning("  _ => begin return 1; end,\n  P::Z => begin print 2; end\n");
    rejects_in_decls(
        "flow_wild_then_nonreturning",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0204", 8, 3, 29)],
    );
    // A known variant after `_` is as unreachable as an unknown one.
    let decls = returning("  _ => begin return 1; end,\n  P::A => begin print 2; end\n");
    rejects_in_decls(
        "flow_wild_then_known_nonreturning",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0204", 8, 3, 29)],
    );
}

#[test]
fn a_reachable_arm_that_does_not_return_still_needs_a_return() {
    let decls = returning("  P::A => begin print 2; end,\n  _ => begin return 1; end\n");
    rejects_in_decls(
        "flow_reachable_nonreturning",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0083", 5, 1, 30)],
    );
    let decls = returning("  P::A => begin return 1; end\n");
    rejects_in_decls(
        "flow_not_exhaustive",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0202", 6, 8, 9), ("LDX-0083", 5, 1, 30)],
    );
}

#[test]
fn a_bad_binding_has_no_type_of_its_own() {
    rejects_exactly(
        "bad_binding_field",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print v.foo; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0130", 3, 2, 35)],
    );
    rejects_exactly(
        "bad_binding_index",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print v[0]; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0130", 3, 2, 34)],
    );
    rejects_exactly(
        "bad_arity_field",
        P,
        "let x: P = P::A;\nmatch x begin\n P::A(v) => begin print v.foo; end,\n P::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 35)],
    );
    rejects_exactly(
        "bad_arity_index",
        P,
        "let x: P = P::A;\nmatch x begin\n P::A(v) => begin print v[0]; end,\n P::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 34)],
    );
    // A name lowering cannot find is still its own error, and the only one.
    rejects_exactly(
        "bad_binding_body_error",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print v.foo; print w; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0122", 3, 32, 40)],
    );
}

#[test]
fn a_bad_generic_binding_has_no_type_of_its_own() {
    rejects_exactly(
        "bad_generic_unknown",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::Z(v) => begin print v.foo; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0013", 3, 2, 35)],
    );
    rejects_exactly(
        "bad_generic_excess_field",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a, b) => begin print b.foo; end,\n G::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 38)],
    );
    rejects_exactly(
        "bad_generic_excess_index",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a, b) => begin print b[0]; end,\n G::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 37)],
    );
    // The first name is the variant's own payload: its type is real.
    rejects_exactly(
        "bad_generic_real_binding",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::A(a, b) => begin print a.foo; end,\n G::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 38), ("LDX-0066", 3, 22, 34)],
    );
}

#[test]
fn a_bad_qualified_binding_has_no_type_of_its_own() {
    rejects_qualified(
        "q_bad_unknown_field",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::Z(v) => begin print v.foo; end,\n _ => begin print 1; end\nend\n",
        &[("LDX-0013", 3, 2, 39)],
    );
    rejects_qualified(
        "q_bad_excess_index",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::A(a, b) => begin print b[0]; end,\n dep.G::B => begin print 1; end\nend\n",
        &[("LDX-0014", 3, 2, 41)],
    );
}

#[test]
fn an_invalid_arm_is_not_the_otherwise_arm() {
    rejects_exactly(
        "invalid_before_wildcard",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z => begin print 1; end,\n _ => begin print x.foo; end\nend\n",
        &[("LDX-0130", 3, 2, 28), ("LDX-0066", 4, 13, 25)],
    );
    rejects_exactly(
        "invalid_binding_before_wildcard",
        P,
        "let x: P = P::A;\nmatch x begin\n P::Z(v) => begin print 1; end,\n _ => begin print x.foo; end\nend\n",
        &[("LDX-0130", 3, 2, 31), ("LDX-0066", 4, 13, 25)],
    );
    rejects_exactly(
        "generic_invalid_before_wildcard",
        G,
        "let x: G<I64> = G::B;\nmatch x begin\n G::Z => begin print 1; end,\n _ => begin print x.foo; end\nend\n",
        &[("LDX-0013", 3, 2, 28), ("LDX-0093", 4, 13, 25)],
    );
    rejects_qualified(
        "q_invalid_before_wildcard",
        "let x: dep.G<I64> = dep.G::B;\nmatch x begin\n dep.G::Z => begin print 1; end,\n _ => begin print x.foo; end\nend\n",
        &[("LDX-0013", 3, 2, 32), ("LDX-0093", 4, 13, 25)],
    );
}

#[test]
fn an_invalid_arm_does_not_end_the_flow_before_a_wildcard() {
    let decls = returning("  P::Z => begin return 1; end,\n  _ => begin print 2; end\n");
    rejects_in_decls(
        "flow_invalid_before_nonreturning_wildcard",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0130", 7, 3, 30), ("LDX-0083", 5, 1, 30)],
    );
}

// ---- repair 9: an arm that cannot run adds no fallthrough and needs no return ----

#[test]
fn an_invalid_arm_adds_no_fallthrough_to_returning_arms() {
    let decls = returning(
        "  P::Z => begin print 2; end,\n  P::A => begin return 1; end,\n  P::B => begin return 2; end\n",
    );
    rejects_in_decls(
        "flow_invalid_print_exhaustive_returns",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0130", 7, 3, 29)],
    );
    let decls = returning("  P::Z => begin print 2; end,\n  _ => begin return 1; end\n");
    rejects_in_decls(
        "flow_invalid_print_returning_wildcard",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0130", 7, 3, 29)],
    );
}

#[test]
fn an_invalid_arm_does_not_hide_a_genuine_fallthrough() {
    let decls = returning("  P::Z => begin print 2; end,\n  _ => begin print 3; end\n");
    rejects_in_decls(
        "flow_invalid_print_nonreturning_wildcard",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0130", 7, 3, 29), ("LDX-0083", 5, 1, 30)],
    );
    let decls = returning("  P::A => begin print 2; end,\n  P::B => begin return 2; end\n");
    rejects_in_decls(
        "flow_valid_nonreturning_variant",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0083", 5, 1, 30)],
    );
    let decls = returning("  P::Z => begin return 1; end,\n  P::A => begin return 2; end\n");
    rejects_in_decls(
        "flow_invalid_and_missing_variant",
        &decls,
        "print f(P::A);\n",
        &[
            ("LDX-0130", 7, 3, 30),
            ("LDX-0202", 6, 8, 9),
            ("LDX-0083", 5, 1, 30),
        ],
    );
}

// ---- repair 10: an arm the gate rejected adds no fallthrough, whatever its test ----

#[test]
fn a_wrong_literal_arm_needs_no_return() {
    let decls = returning("  1 => begin print 2; end,\n  _ => begin return 1; end\n");
    rejects_in_decls(
        "flow_wrong_literal_arm",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0206", 7, 3, 26)],
    );
}

#[test]
fn a_repeated_variant_arm_needs_no_return() {
    let decls = returning(
        "  P::A => begin return 1; end,\n  P::A => begin print 2; end,\n  P::B => begin return 2; end\n",
    );
    rejects_in_decls(
        "flow_repeated_variant_arm",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0205", 8, 3, 29)],
    );
}

#[test]
fn a_wrong_payload_arm_needs_no_return() {
    let decls = returning("  P::A(v) => begin print 2; end,\n  _ => begin return 1; end\n");
    rejects_in_decls(
        "flow_wrong_payload_arm",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0014", 7, 3, 32)],
    );
}

// ---- repair 11: a rejected arm leaks no ownership flow and hides no matched-value check ----

fn rejected_loop_exit(exit: &str) -> String {
    format!(
        "{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nlet x: P = P::A;\nloop begin\n match x begin\n  1 => begin let b = a; {exit} end,\n  _ => begin break; end\n end\nend\nmatch a begin\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    )
}

#[test]
fn a_rejected_arm_break_moves_nothing_into_the_loop() {
    rejects_in_decls(
        "rejected_break",
        &rejected_loop_exit("break;"),
        "print f();\n",
        &[("LDX-0206", 10, 3, 35)],
    );
}

#[test]
fn a_rejected_arm_continue_moves_nothing_into_the_loop() {
    rejects_in_decls(
        "rejected_continue",
        &rejected_loop_exit("continue;"),
        "print f();\n",
        &[("LDX-0206", 10, 3, 38)],
    );
}

#[test]
fn a_rejected_arm_after_a_wildcard_leaks_no_loop_exit() {
    let decls = format!(
        "{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nloop begin\n match 1 begin\n  _ => begin break; end,\n  P::A => begin let b = a; break; end\n end\nend\nmatch a begin\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    );
    let found = rejects_in_decls(
        "dead_after_wildcard",
        &decls,
        "print f();\n",
        &[("LDX-0204", 10, 3, 38)],
    );
    assert!(!found.is_empty());
}

#[test]
fn a_rejected_comparison_arm_does_not_hide_a_moved_matched_value() {
    let decls = format!(
        "{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n 1 => begin print 1; end,\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "moved_value_wrong_literal",
        &decls,
        "print f();\n",
        &[("LDX-0206", 9, 2, 25), ("LDX-0021", 8, 7, 8)],
    );
}

#[test]
fn a_wrong_enum_arm_does_not_hide_a_moved_matched_value() {
    let decls = format!(
        "{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n P::A => begin print 1; end,\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "moved_value_wrong_enum",
        &decls,
        "print f();\n",
        &[("LDX-0206", 9, 2, 28), ("LDX-0021", 8, 7, 8)],
    );
}

// ---- repair 12: a constant hides no match diagnostic; an incomplete enum match keeps its uncovered path ----

const K: &str = "const K: I64 = 1;\n";

#[test]
fn a_constant_does_not_hide_a_moved_matched_value_of_a_rejected_arm() {
    let decls = format!(
        "{K}{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nlet b = a;\nmatch a begin\n 1 => begin print 1; end,\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "const_moved_value_wrong_literal",
        &decls,
        "print f();\n",
        &[("LDX-0206", 10, 2, 25), ("LDX-0021", 9, 7, 8)],
    );
}

#[test]
fn a_constant_does_not_hide_a_body_error_beside_an_unknown_variant() {
    let decls = format!(
        "{K}{P}function f() -> I64 begin\nlet x: P = P::A;\nmatch x begin\n P::Z => begin print 1; end,\n _ => begin print x.foo; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "const_unknown_variant_body_error",
        &decls,
        "print f();\n",
        &[("LDX-0130", 9, 2, 28), ("LDX-0066", 10, 13, 25)],
    );
}

#[test]
fn a_constant_does_not_hide_a_missing_return_after_an_invalid_arm() {
    let decls = format!(
        "{K}{}",
        returning("  P::Z => begin return 1; end,\n  _ => begin print 2; end\n")
    );
    rejects_in_decls(
        "const_flow_invalid_before_nonreturning_wildcard",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0130", 8, 3, 30), ("LDX-0083", 6, 1, 30)],
    );
}

#[test]
fn a_constant_error_is_still_reported() {
    let decls = "const K: I64 = 1 / 0;\nfunction f() -> I64 begin\nreturn K;\nend\n";
    let found = rejects_in_decls(
        "const_error_kept",
        decls,
        "print f();\n",
        &[("LDX-0056", 1, 1, 22)],
    );
    assert!(!found.is_empty());
}

#[test]
fn an_incomplete_match_that_returns_leaves_the_uncovered_path_open() {
    let decls = format!(
        "{P}function f(x: P) -> I64 begin\nlet a: STR[8] = \"hello\";\nlet b = a;\nmatch x begin\n P::A => begin return 1; end\nend\nmatch a begin\n _ => begin print 1; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "incomplete_returning_arm",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0202", 8, 7, 8), ("LDX-0021", 11, 7, 8)],
    );
}

#[test]
fn an_incomplete_match_that_moves_makes_a_later_use_possibly_moved() {
    let decls = format!(
        "{P}function f(x: P) -> I64 begin\nlet a: STR[8] = \"hello\";\nmatch x begin\n P::A => begin let b = a; end\nend\nmatch a begin\n _ => begin print 1; end\nend\nreturn 0;\nend\n"
    );
    rejects_in_decls(
        "incomplete_moving_arm",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0202", 7, 7, 8), ("LDX-0020", 10, 7, 8)],
    );
}

// ---- repair 13: an out-of-range literal arm cannot run: it adds no return path and no ownership flow ----

fn range_arm_flow(arm: &str, rest: &str) -> String {
    format!(
        "{K}{P}function f(x: P) -> I64 begin\nlet a: STR[8] = \"hello\";\nlet u: U8 = 97u8;\nmatch u begin\n{arm}end\n{rest}end\n"
    )
}

#[test]
fn an_out_of_range_arm_does_not_hide_a_returning_wildcard() {
    let decls = range_arm_flow(
        " 300 => begin print 1; end,\n _ => begin return 1; end\n",
        "",
    );
    rejects_in_decls(
        "range_arm_return",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0081", 10, 2, 27)],
    );
}

#[test]
fn an_out_of_range_arm_that_moves_leaves_the_value_alive() {
    let decls = range_arm_flow(
        " 300 => begin let b = a; end,\n _ => begin print 1; end\n",
        "match a begin\n _ => begin print 1; end\nend\nreturn 0;\n",
    );
    rejects_in_decls(
        "range_arm_move",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0081", 10, 2, 29)],
    );
}

#[test]
fn an_out_of_range_arm_keeps_its_own_body_errors() {
    let decls = range_arm_flow(
        " 300 => begin let b = a; let c = a; end,\n _ => begin return 1; end\n",
        "",
    );
    rejects_in_decls(
        "range_arm_body_error",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0081", 10, 2, 40), ("LDX-0021", 10, 34, 35)],
    );
}

fn range_loop_exit(exit: &str) -> String {
    format!(
        "{K}{P}function f() -> I64 begin\nlet a: STR[8] = \"hello\";\nlet u: U8 = 97u8;\nloop begin\n match u begin\n  300 => begin let b = a; {exit} end,\n  _ => begin break; end\n end\nend\nmatch a begin\n _ => begin print 3; end\nend\nreturn 0;\nend\n"
    )
}

#[test]
fn an_out_of_range_arm_break_moves_nothing_into_the_loop() {
    rejects_in_decls(
        "range_break",
        &range_loop_exit("break;"),
        "print f();\n",
        &[("LDX-0081", 11, 3, 37)],
    );
}

#[test]
fn an_out_of_range_arm_continue_moves_nothing_into_the_loop() {
    rejects_in_decls(
        "range_continue",
        &range_loop_exit("continue;"),
        "print f();\n",
        &[("LDX-0081", 11, 3, 40)],
    );
}

#[test]
fn an_in_range_literal_arm_still_flows() {
    let decls = range_arm_flow(
        " 200 => begin return 2; end,\n _ => begin print 1; end\n",
        "",
    );
    rejects_in_decls(
        "range_arm_in_range_missing_return",
        &decls,
        "print f(P::A);\n",
        &[("LDX-0083", 6, 1, 30)],
    );
}
