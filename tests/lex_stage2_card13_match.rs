//! LEX-BC Stage 2 Card 13 (RFC `rfc-lex-bc.md` P0-3, DF-6): `match` is checked
//! by `semantic_gate`. Every case runs in the root file and in an imported
//! module, in English and in Malay.

use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str, main: &str, module: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldx_card13_{name}_{}", std::process::id()));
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
