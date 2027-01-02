//! SYN-3 (`OD-SYNTAX-01`, section 5): a word has exactly the meaning, strength and
//! order of its sign; `^` is gone; a word of the language is no name.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

fn folder() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ldx_syn3_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    dir
}

fn compiler(dir: &PathBuf, source: &str, arguments: &[&str]) -> Output {
    std::fs::write(dir.join("main.ldx"), source).expect("write source");
    Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .current_dir(dir)
        .args(arguments)
        .output()
        .expect("run compiler")
}

fn prints(source: &str) -> Vec<String> {
    let dir = folder();
    let built = compiler(&dir, source, &["compile", "main.ldx", "-o", "program"]);
    let text = String::from_utf8_lossy(&built.stderr).into_owned();
    assert!(built.status.success(), "{source}\n{text}");
    let ran = Command::new(dir.join("program")).output().expect("run");
    assert!(ran.status.success(), "{source}\n{ran:?}");
    let _ = std::fs::remove_dir_all(dir);
    let lines = String::from_utf8_lossy(&ran.stdout);
    lines.lines().map(str::to_string).collect()
}

fn refused(source: &str, language: &str) -> String {
    let dir = folder();
    let output = compiler(&dir, source, &["check", "main.ldx", "--lang", language]);
    let _ = std::fs::remove_dir_all(dir);
    assert!(!output.status.success(), "accepted: {source}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The printed IR of a program, without its name.
fn ir(source: &str) -> String {
    let dir = folder();
    let arguments = [
        "compile",
        "main.ldx",
        "-o",
        "p.o",
        "--object-only",
        "--emit-ir",
    ];
    let built = compiler(&dir, source, &arguments);
    let text = String::from_utf8_lossy(&built.stderr).into_owned();
    assert!(built.status.success(), "{source}\n{text}");
    let ir = std::fs::read_to_string(dir.join("p.ll")).expect("read IR");
    let _ = std::fs::remove_dir_all(dir);
    ir
}

const AND: [&str; 5] = ["&&", "and", "AND", "dan", "DAN"];
const OR: [&str; 5] = ["||", "or", "OR", "atau", "ATAU"];
const NOT: [&str; 5] = ["!", "not", "NOT", "bukan", "BUKAN"];
const XOR: [&str; 5] = ["bit_xor", "xor", "XOR", "BIT_XOR", "XOR_BIT"];

/// Every mixture without brackets: the same IR, so the same strength and order.
#[test]
fn a_word_gives_the_same_ir_as_its_sign() {
    let program = |i: usize| {
        let (and, or, not, xor) = (AND[i], OR[i], NOT[i], XOR[i]);
        format!(
            "function loud(x: Bool) -> Bool begin print 7; return x; end
function f(a: Bool, b: Bool, c: Bool, x: I64, y: I64) -> I64 begin
    let n: I64 = 0;
    if a {or} b {and} c begin n += 1; end
    if {not} a {and} b {or} c begin n += 2; end
    if {not} a == b begin n += 4; end
    if x < y {and} {not} (x == y) {or} {not} {not} c begin n += 8; end
    if loud(a) {and} loud(b) {or} loud(c) begin n += 16; end
    n = n {xor} x & y | x {xor} y + 1;
    while {not} (n < 1000) begin n = n / 2; end
    return n;
end
print f(true, false, true, 6, 11);
"
        )
    };
    let signs = ir(&program(0));
    for i in 1..AND.len() {
        assert!(ir(&program(i)) == signs, "{}", program(i));
    }
}

#[test]
fn the_logic_is_that_of_the_model() {
    let mut source = String::from(
        "function f(a: Bool, b: Bool, c: Bool) -> I64 begin
    let n: I64 = 0;
    if a or b and not c begin n += 1; end
    if not a == b begin n += 2; end
    if not (a and b) or c begin n += 4; end
    return n;
end
",
    );
    let mut expected = Vec::new();
    for bits in 0..8 {
        let (a, b, c) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
        source.push_str(&format!("print f({a}, {b}, {c});\n"));
        #[allow(clippy::nonminimal_bool)]
        let model = (a || b && !c) as i64 + 2 * (!a == b) as i64 + 4 * (!(a && b) || c) as i64;
        expected.push(model.to_string());
    }
    assert_eq!(prints(&source), expected);
}

#[test]
fn the_right_side_of_and_or_runs_only_when_it_is_needed() {
    let source = "function say(n: I64, x: Bool) -> Bool begin print n; return x; end
if say(1, false) and say(2, true) begin print 90; end
if say(3, true) or say(4, true) begin print 91; end
if say(5, true) and say(6, true) begin print 92; end
";
    assert_eq!(prints(source), ["1", "3", "91", "5", "6", "92"]);
}

#[test]
fn xor_works_on_integers_of_every_size() {
    let mut source = String::new();
    let mut expected = Vec::new();
    for (ty, a, b) in [
        ("i8", 90, 51),
        ("u8", 170, 255),
        ("i64", -7, 12),
        ("u32", 9, 9),
    ] {
        source.push_str(&format!("print {a}{ty} xor {b}{ty};\n"));
        let wide: i64 = a ^ b;
        expected.push(wide.to_string());
    }
    source.push_str("let x: I64 = 5;\nx = x xor 3;\nprint x;\n");
    expected.push("6".to_string());
    assert_eq!(prints(&source), expected);
}

#[test]
fn not_on_a_number_is_a_type_error_and_no_surprise() {
    let text = refused("let a: I64 = 1;\nif not a == 2 begin print 1; end\n", "en");
    assert!(text.contains("code: LDX-"), "{text}");
    let text = refused("let a: Bool = true;\nlet b: Bool = a xor true;\n", "en");
    assert!(text.contains("code: LDX-"), "{text}");
}

#[test]
fn the_old_sign_names_the_word() {
    for (source, code, place, english, malay) in [
        (
            "print 5 ^ 3;\n",
            "LDX-0250",
            "1:9-1:10",
            "`^` is not an operator; write `xor` for bitwise XOR",
            "`^` bukan operator; tulis `xor` untuk XOR bit",
        ),
        (
            "let x: I64 = 5;\nx ^= 3;\n",
            "LDX-0251",
            "2:3-2:5",
            "`^=` is not an operator; write `x = x xor y`",
            "`^=` bukan operator; tulis `x = x xor y`",
        ),
    ] {
        for (language, text) in [("en", english), ("ms", malay)] {
            let found = refused(source, language);
            assert!(found.contains(&format!("code: {code}")), "{found}");
            assert!(found.contains(&format!("main.ldx:{place}")), "{found}");
            assert!(found.contains(text), "{found}");
        }
    }
    // As a character, in a text and in a comment it stays what it is.
    assert_eq!(prints("# a ^ b\nprint '^';\nprint \"^\";\n"), ["94", "^"]);
}

#[test]
fn a_word_of_the_language_is_no_name() {
    for word in ["and", "or", "not", "xor", "bukan", "open", "while", "Some"] {
        for template in [
            "let NAME: I64 = 1;\n",
            "function NAME() -> I64 begin return 1; end\n",
            "function f(NAME: I64) -> I64 begin return 1; end\n",
            "struct NAME begin a: I64; end\n",
            "const NAME: I64 = 1;\n",
            "for NAME in 0..<3 begin print 1; end\n",
        ] {
            if word == "Some" && template.starts_with("struct") {
                continue;
            }
            let source = template.replace("NAME", word);
            let text = refused(&source, "en");
            let message = format!("`{word}` is a word of the language, so it cannot be a name");
            assert!(text.contains("code: LDX-0252"), "{source}\n{text}");
            assert!(text.contains(&message), "{source}\n{text}");
        }
        let text = refused(&format!("let {word}: I64 = 1;\n"), "ms");
        let message = format!("`{word}` ialah perkataan dalam bahasa ini");
        assert!(text.contains(&message), "{text}");
    }
    // A missing name, a sign or a literal is not called a word.
    for source in [
        "let = 1;\n",
        "struct begin a: I64; end\n",
        "let 5: I64 = 1;\n",
        "let \"a\": I64 = 1;\n",
    ] {
        let text = refused(source, "en");
        assert!(!text.contains("LDX-0252"), "{source}\n{text}");
    }
    // Longer names that hold a word, and fields, stay valid.
    let source = "struct P begin android: I64; end
let order: I64 = 1;
let nothing: I64 = 2;
let p: P = P(3);
print order + nothing + p.android;
";
    assert_eq!(prints(source), ["6"]);
}

#[test]
fn both_malay_names_append_a_byte() {
    let source = "BINA t: TEKS[8] = \"a\";
teks_tambah_bait(t, 98);
teks_tolak_bait(t, 99);
text_push_byte(t, 100);
PAPAR t;
";
    assert_eq!(prints(source), ["abcd"]);
}

/// A full copy of an older dictionary still lists `^`.
#[test]
fn an_older_dictionary_still_loads() {
    let dir = folder();
    let dict = r#"{"tokens": {"BIT_XOR": {"expert": "bit_xor", "primary_ms": "XOR_BIT", "aliases": ["^", "BIT_XOR", "silang"]}}}"#;
    std::fs::write(dir.join("old.json"), dict).expect("write dictionary");
    let arguments = ["check", "main.ldx", "--dict", "old.json", "--lang", "en"];
    let output = compiler(&dir, "print 5 silang 3;\n", &arguments);
    assert!(output.status.success(), "{output:?}");
    let output = compiler(&dir, "print 5 ^ 3;\n", &arguments);
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(text.contains("LDX-0250"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}
