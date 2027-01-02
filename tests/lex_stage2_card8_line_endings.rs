//! LEX-BC Stage 2 Card 8: a line ending ends a statement, lines continue only
//! inside `(` and `[`, and a plain function may follow an `extern` declaration.

use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::Parser;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, PartialEq)]
enum Outcome {
    /// Compile-time rejection: the diagnostic text.
    Rejected(String),
    /// Exit code and stdout.
    Ran(Option<i32>, String),
}

static NEXT_PROJECT: AtomicUsize = AtomicUsize::new(0);

fn build(name: &str, files: &[(&str, String)]) -> Outcome {
    // Tests run in parallel and may reuse a name.
    let unique = NEXT_PROJECT.fetch_add(1, Ordering::Relaxed);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ldx_lines_{name}_{}_{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create project");
    for (file, source) in files {
        std::fs::write(dir.join(file), source).expect("write source");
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
        Outcome::Rejected(String::from_utf8_lossy(&compile.stderr).into_owned())
    };
    let _ = std::fs::remove_dir_all(&dir);
    outcome
}

/// The Malay spelling of `source`; `otherwise` is the word used for `else`.
fn malay(source: &str, otherwise: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in source.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(match word.as_str() {
            "public" => "AWAM",
            "function" | "fn" => "FUNGSI",
            "struct" => "BENTUK",
            "import" => "GUNA",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "break" => "HENTI",
            "continue" => "TERUS",
            "if" => "JIKA",
            "else" => otherwise,
            "INOUT" => "UBAH",
            "for" => "UNTUK",
            "in" => "DALAM",
            "extern" => "LUAR",
            "unsafe" => "BERISIKO",
            "hw_unsafe" => "ZON_PERKAKASAN",
            "addr" => "ALAMAT",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

const GEO: &str = "\
public function poke() -> I64 begin
    print(77)
    return 0
end
";

/// `body` as root top-level statements and as an imported function, in both
/// languages.
fn forms(
    decls: &str,
    body: &str,
    otherwise: &str,
) -> [(&'static str, Vec<(&'static str, String)>); 4] {
    let root = format!("import geo;\n{decls}{body}");
    let module =
        format!("import geo;\npublic function run() -> I64 begin\n{body}return 0\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run()\n".to_string();
    let en = |first: String, rest: Option<String>| {
        let mut files = vec![("main.ldx", first), ("geo.ldx", GEO.to_string())];
        files.extend(rest.map(|source| ("ops.ldx", source)));
        files
    };
    let ms = |files: Vec<(&'static str, String)>| {
        files
            .into_iter()
            .map(|(f, s)| (f, malay(&s, otherwise)))
            .collect()
    };
    [
        ("en_root", en(root.clone(), None)),
        ("ms_root", ms(en(root, None))),
        ("en_module", en(main.clone(), Some(module.clone()))),
        ("ms_module", ms(en(main, Some(module)))),
    ]
}

fn prints(name: &str, decls: &str, body: &str, expected: &str) {
    for (form, files) in forms(decls, body, "MELAINKAN") {
        assert_eq!(
            build(&format!("{name}_{form}"), &files),
            Outcome::Ran(Some(0), expected.to_string()),
            "{form}\n{files:?}"
        );
    }
}

fn rejected(name: &str, decls: &str, body: &str, text: &str) {
    for (form, files) in forms(decls, body, "MELAINKAN") {
        match build(&format!("{name}_{form}"), &files) {
            Outcome::Rejected(found) => {
                assert!(found.contains(text), "{form}\n{body}\n{found}")
            }
            other => panic!("{form}: accepted\n{body}\n{other:?}"),
        }
    }
}

#[test]
fn every_listed_statement_ends_at_the_line() {
    let decls = "\
struct Q begin y: I64; end
function bump(INOUT n: I64) -> I64 begin
    n += 1
    return n
end
";
    let body = "\
let n: I64 = 0
let a: [I64; 2] = [1, 2]
let s: Q = Q(1)
n = 5
n += 1
a[0] = 7
a[1] += 1
s.y = 4
s.y += 1
bump(n)
geo.poke()
print(n)
print a[0] + a[1]
print(s.y)
for i in 0..<5 begin
    if i == 1 begin
        continue
    end
    if i == 3 begin
        break
    end
    print(i)
end
";
    prints("statements", decls, body, "77\n7\n10\n5\n0\n2\n");
}

#[test]
fn a_block_closing_word_ends_the_statement() {
    let decls = "function one() -> I64 begin return 1 end\n";
    let body = "\
let n: I64 = 0
if true begin n += 1 end
if true begin n = n + 1 end
for i in 0..<2 begin continue end
for i in 0..<2 begin break end
if true begin let m: I64 = 5 end
if true begin one() end
if true begin print n end
print(one())
";
    prints("closing", decls, body, "2\n1\n");
}

#[test]
fn lines_continue_inside_brackets() {
    let decls = "\
function sum3(
    x: I64,
    y: I64,
    z: I64
) -> I64 begin
    return x + y + z
end
";
    let body = "\
let a: [
    I64; 3
] = [
    1,
    2, // a comment inside the brackets

    3
]
a[
    0
] = 1
let s: I64 = sum3(a[
    0
], (a[1]
    + a[2]
), 3 +
    1
)
print(
    s
)
if (s
    > 0) begin print(a[2
    ]) end
";
    prints("brackets", decls, body, "10\n3\n");
}

#[test]
fn a_following_line_is_not_joined() {
    let setup = "let a: I64 = 5\nlet b: I64 = 2\nlet x: I64 = 0\n";
    for (id, next) in [("minus", "- b"), ("bracket", "[b]"), ("paren", "(b)")] {
        rejected(
            id,
            "",
            &format!("{setup}x = a\n{next}\nprint(x)\n"),
            "; after expression",
        );
    }
}

#[test]
fn a_line_ending_after_an_operator_is_an_error() {
    let setup = "let a: I64 = 5\nlet x: I64 = 0\n";
    for (id, line) in [
        ("plus", "x = a +\na"),
        ("minus", "x = a -\na"),
        ("assign", "x =\na"),
        ("compound", "x +=\na"),
        ("let_value", "let y: I64 =\na"),
        ("print_value", "print\na"),
        ("return_value", "return\na"),
    ] {
        rejected(
            id,
            "",
            &format!("{setup}{line}\nprint(x)\n"),
            "unexpected token",
        );
    }
}

#[test]
fn else_on_its_own_line_stays_with_its_if() {
    let decls = "\
function pick(x: I64) -> I64 begin
    if x == 1 begin return 10 end
    else if x == 2 begin return 20 end

    // still the same chain
    else
    if x == 3 begin return 30 end
    else
    begin return 40 end
    return 0
end
";
    let body = "print(pick(1))\nprint(pick(2))\nprint(pick(3))\nprint(pick(4))\n";
    for otherwise in ["MELAINKAN", "SEBALIKNYA"] {
        for (form, files) in forms(decls, body, otherwise) {
            assert_eq!(
                build(&format!("else_{otherwise}_{form}"), &files),
                Outcome::Ran(Some(0), "10\n20\n30\n40\n".to_string()),
                "{form} {files:?}"
            );
        }
    }
}

#[test]
fn an_unsafe_block_follows_the_ordinary_rule() {
    prints(
        "unsafe",
        "",
        "unsafe begin\n    let n: I64 = 1\n    n += 1\n    print(n)\nend\n",
        "2\n",
    );
}

#[test]
fn hardware_zones_and_declarations_still_need_semicolons() {
    for (id, inside, text) in [
        ("let_line", "let n: I64 = 1\n", "; after let statement"),
        ("let_end", "let n: I64 = 1 ", "; after let statement"),
        ("assign", "let n: I64 = 1; n = 2\n", "; after assignment"),
        ("compound", "let n: I64 = 1; n += 2 ", "; after assignment"),
        ("print", "print(1)\n", "; after print statement"),
        ("call", "geo.poke()\n", "; after expression"),
        (
            "nested",
            "if true begin print(1) end\n",
            "; after print statement",
        ),
    ] {
        rejected(
            &format!("zone_{id}"),
            "",
            &format!("hw_unsafe begin\n{inside}end\n"),
            text,
        );
    }
    rejected(
        "zone_break",
        "",
        "for i in 0..<1 begin hw_unsafe begin break end end\n",
        "; after break statement",
    );
    rejected(
        "declaration",
        "",
        "hw_unsafe begin\nHW gpio: I32 = addr 65280\nend\n",
        "; after hardware declaration",
    );
}

#[test]
fn a_plain_function_may_follow_an_extern_declaration() {
    let decls = "\
extern \"C\" fn abs(x: I32) -> I32;
function total(xs: [I64; 3]) -> I64 begin
    return xs[0] + xs[1] + xs[2]
end
extern \"C\" fn labs(x: I64) -> I64;
fn llabs(x: I64) -> I64;

function pair() -> [I64; 2] begin
    let w: [I64; 2] = [5, 6]
    return w
end
";
    let body = "let a: [I64; 3] = [1, 2, 3]\nprint(total(a))\nprint(pair()[1])\n";
    for (form, files) in forms(decls, body, "MELAINKAN") {
        let outcome = build(&format!("extern_{form}"), &files);
        if form.ends_with("root") {
            assert_eq!(
                outcome,
                Outcome::Ran(Some(0), "6\n6\n".to_string()),
                "{form}"
            );
        } else {
            // Modules take no `extern` yet: the file parses and reaches that rule.
            let Outcome::Rejected(found) = &outcome else {
                panic!("{form} {outcome:?}");
            };
            // One per `extern` declaration, each at its own line.
            assert_eq!(
                found.matches("code: LDX-0109\n").count(),
                2,
                "{form} {found}"
            );
            assert!(found.contains("span: ops.ldx:8:1-"), "{form} {found}");
            assert!(found.contains("span: ops.ldx:12:1-"), "{form} {found}");
        }
    }
}

#[test]
fn every_call_form_ends_at_the_line() {
    let lexicon = Lexicon::from_path(Path::new("dict/core_map.json")).expect("dictionary");
    for call in [
        "f()",
        "m.f(1)",
        "a.b.f(1)",
        "ch.send(1)",
        "ch.recv()",
        "ch.try_send(1)",
        "ch.try_recv()",
        "ch.timeout_recv(1)",
        "spawn K()",
        "sleep(1)",
        "yield()",
    ] {
        let source = format!("{call}\n{call} // again\n");
        let tokens = Lexer::new(&source, &lexicon).tokenize().expect("tokens");
        let program = Parser::new(tokens).parse();
        assert_eq!(program.map(|p| p.statements.len()).ok(), Some(2), "{call}");
    }
}
