//! LEX-BC Stage 2 Card 7: element chains such as `m[1][0]`, `p.v[1]` and
//! `f()[1]` can be read. Writing through one stays rejected.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::PathBuf;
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
        std::env::temp_dir().join(format!("ldx_chain_{name}_{}_{unique}", std::process::id()));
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
            "struct" => "BENTUK",
            "import" => "GUNA",
            "match" => "PADAN",
            "begin" => "MULA",
            "end" => "TAMAT",
            "let" => "BINA",
            "print" => "PAPAR",
            "return" => "PULANG",
            "INOUT" => "UBAH",
            "for" => "UNTUK",
            "in" => "DALAM",
            "array_len" => "tatasusunan_panjang",
            other => other,
        });
        word.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

const DECLS: &str = "\
struct Q begin y: I64; end
struct P begin q: Q; v: [I64; 3]; end
function row() -> [I64; 2] begin let w: [I64; 2] = [5, 6]; return w; end
";

const SETUP: &str = "\
let w: [I64; 3] = [7, 8, 9];
let m: [[I64; 2]; 2] = [[1, 2], [3, 4]];
let p: P = P(Q(40), w);
let a: [P; 1] = [p];
";

const GEO: &str = "\
public struct V begin v: [I64; 3]; end
public function make() -> V begin let w: [I64; 3] = [11, 12, 13]; return V(w); end
";

/// `body` as root top-level statements and as an imported function, in both
/// languages. Every form can also `geo.make()`.
fn forms(decls: &str, body: &str) -> [(&'static str, Vec<(&'static str, String)>); 4] {
    let root = format!("import geo;\n{decls}{body}");
    let module =
        format!("import geo;\npublic function run() -> I64 begin\n{body}return 0;\nend\n{decls}");
    let main = "import ops;\nlet r: I64 = ops.run();\n".to_string();
    let en = |first: String, rest: Option<String>| {
        let mut files = vec![("main.ldx", first), ("geo.ldx", GEO.to_string())];
        files.extend(rest.map(|source| ("ops.ldx", source)));
        files
    };
    let ms = |files: Vec<(&'static str, String)>| {
        files.into_iter().map(|(f, s)| (f, malay(&s))).collect()
    };
    [
        ("en_root", en(root.clone(), None)),
        ("ms_root", ms(en(root, None))),
        ("en_module", en(main.clone(), Some(module.clone()))),
        ("ms_module", ms(en(main, Some(module)))),
    ]
}

fn prints(name: &str, decls: &str, body: &str, expected: &str) {
    for (form, files) in forms(decls, body) {
        assert_eq!(
            build(&format!("{name}_{form}"), &files),
            Outcome::Ran(Some(0), expected.to_string()),
            "{form}\n{files:?}"
        );
    }
}

/// Every form is rejected with `code` and with `text` in the message.
fn rejected(name: &str, decls: &str, body: &str, code: &str, text: &str) {
    for (form, files) in forms(decls, body) {
        match build(&format!("{name}_{form}"), &files) {
            Outcome::Rejected(found) => assert!(
                found.contains(code) && found.contains(text),
                "{form}\n{body}\n{found}"
            ),
            other => panic!("{form}: accepted\n{body}\n{other:?}"),
        }
    }
}

fn with_setup(body: &str) -> String {
    format!("{SETUP}{body}")
}

#[test]
fn chains_read_the_right_values() {
    for (id, read, expected) in [
        ("nested", "m[1][0]", "3\n"),
        ("field", "p.v[1]", "8\n"),
        ("call", "row()[1]", "6\n"),
        ("field_of_element", "a[0].q.y", "40\n"),
        ("element_of_field", "a[0].v[2]", "9\n"),
        ("imported_call", "geo.make().v[2]", "13\n"),
        ("grouped", "(m)[1][1]", "4\n"),
    ] {
        prints(
            id,
            DECLS,
            &with_setup(&format!("print({read});\n")),
            expected,
        );
    }
}

#[test]
fn every_index_is_checked_at_run_time() {
    let cube = "let n: [[I64; 2]; 2] = [[1, 2], [3, 4]];\n\
let c: [[[I64; 2]; 2]; 2] = [n, n];\n";
    for bad in ["5", "0 - 1"] {
        let reference = format!(
            "let a: [I64; 2] = [1, 2];\nlet i: I64 = 0;\ni = {bad};\nprint(1);\nprint(a[i]);\n"
        );
        let expected = build("reference", &[("main.ldx", reference)]);
        assert!(
            matches!(&expected, Outcome::Ran(code, out) if *code != Some(0) && out == "1\n"),
            "{expected:?}"
        );
        for (id, read) in [
            ("first", "c[i][0][0]"),
            ("middle", "c[0][i][0]"),
            ("last", "c[0][0][i]"),
            ("field", "p.v[i]"),
            ("call", "row()[i]"),
        ] {
            let body = with_setup(&format!(
                "{cube}let i: I64 = 0;\ni = {bad};\nprint(1);\nprint({read});\nprint(2);\n"
            ));
            for (form, files) in forms(DECLS, &body) {
                assert_eq!(
                    build(&format!("bounds_{id}_{form}"), &files),
                    expected,
                    "{form} {read}"
                );
            }
        }
    }
}

#[test]
fn constant_indexes_out_of_bounds_do_not_compile() {
    for (id, read) in [
        ("first", "m[2][0]"),
        ("last", "m[0][2]"),
        ("field", "p.v[3]"),
        ("call", "row()[2]"),
    ] {
        rejected(
            id,
            DECLS,
            &with_setup(&format!("print({read});\n")),
            "code: IndexOutOfBounds",
            "",
        );
    }
}

#[test]
fn roots_and_indexes_run_once_left_to_right() {
    let decls = format!(
        "{DECLS}function grid() -> [[I64; 2]; 2] begin print(100); \
let g: [[I64; 2]; 2] = [[1, 2], [3, 4]]; return g; end\n\
function at(n: I64) -> I64 begin print(n); return n; end\n"
    );
    prints(
        "once",
        &decls,
        "print(grid()[at(1)][at(0)]);\n",
        "100\n1\n0\n3\n",
    );
    // A bad middle index stops before the last index runs.
    for (form, files) in forms(
        &decls,
        "let g: [[I64; 2]; 2] = [[1, 2], [3, 4]];\n\
let c: [[[I64; 2]; 2]; 2] = [g, g];\nprint(c[at(0)][at(9)][at(1)]);\n",
    ) {
        assert!(
            matches!(
                build(&format!("stop_{form}"), &files),
                Outcome::Ran(code, out) if code != Some(0) && out == "0\n9\n"
            ),
            "{form}"
        );
    }
}

#[test]
fn chains_feed_bounds_match_arguments_and_compound_assignment() {
    let decls = format!(
        "{DECLS}function show(n: I64) -> I64 begin print(n); return n; end\n\
function sum(r: [I64; 2]) -> I64 begin return r[0] + r[1]; end\n\
function tick() -> [I64; 2] begin print(100); let w: [I64; 2] = [5, 6]; return w; end\n"
    );
    prints(
        "bound",
        &decls,
        &with_setup("for i in m[0][1]..tick()[0] begin print(i); end\n"),
        "100\n2\n3\n4\n",
    );
    prints(
        "match",
        &decls,
        &with_setup(
            "match m[1][0] begin\n3 => begin print(30); end,\n_ => begin print(0); end\nend\n\
match tick()[1] begin\n5 => begin print(50); end,\n6 => begin print(60); end,\n\
_ => begin print(0); end\nend\n\
match p.v[2] begin\n9 => begin print(90); end,\n_ => begin print(0); end\nend\n",
        ),
        "30\n100\n60\n90\n",
    );
    prints(
        "argument",
        &decls,
        &with_setup("let r: I64 = show(p.v[1]);\nprint(sum(m[1]));\nprint(show(tick()[1]));\n"),
        "8\n7\n100\n6\n6\n",
    );
    prints(
        "compound",
        &decls,
        &with_setup(
            "let s: I64 = 0;\nfor i in 0..2 begin s += m[1][i]; end\nprint(s);\n\
s += tick()[1];\nprint(s);\ns += geo.make().v[0];\nprint(s);\n",
        ),
        "7\n100\n13\n24\n",
    );
}

#[test]
fn reading_copies_and_leaves_the_source_alone() {
    prints(
        "copy",
        DECLS,
        &with_setup(
            "let r: [I64; 2] = m[1];\nr[0] = 99;\nprint(r[0]);\nprint(m[1][0]);\n\
let v: [I64; 3] = a[0].v;\nv[1] = 99;\nprint(a[0].v[1]);\n\
let q: Q = a[0].q;\nq.y = 99;\nprint(a[0].q.y);\n\
let x: I64 = p.v[0];\nx += 1;\nprint(x);\nprint(p.v[0]);\n",
        ),
        "99\n3\n8\n40\n8\n7\n",
    );
    rejected(
        "text_move",
        "struct N begin name: STR[8]; end\nstruct H begin list: [N; 1]; end\n",
        "let l: [N; 1] = [N(\"ab\")];\nlet h: H = H(l);\nlet n: N = h.list[0];\n",
        "code: PartialMoveNotSupported",
        "",
    );
}

#[test]
fn writing_through_a_chain_is_rejected() {
    for (id, write) in [
        ("field_set", "p.v[1] = 2;"),
        ("field_add", "p.v[1] += 1;"),
        ("nested_set", "m[1][0] = 2;"),
        ("nested_add", "m[1][0] += 1;"),
        ("call_set", "row()[1] = 2;"),
        ("call_add", "row()[1] += 2;"),
        ("imported_set", "geo.make().v[2] = 1;"),
        ("member_set", "a[0].q.y = 2;"),
        ("member_add", "a[0].q.y += 1;"),
        ("member_struct", "a[0].q = Q(1);"),
        ("member_element", "a[0].v[1] = 2;"),
        ("grouped_base", "(p.v)[1] = 2;"),
        ("grouped_target", "(p.v[1]) = 2;"),
        ("grouped_element", "(m)[1] = m[0];"),
        ("grouped_field", "(a[0].v[1]) = 2;"),
    ] {
        rejected(
            id,
            DECLS,
            &with_setup(&format!("{write}\n")),
            "writing through an element chain is not yet supported",
            "",
        );
    }
}

#[test]
fn replace_and_swap_stay_unavailable() {
    for (id, call) in [
        ("replace", "replace(p.v[1], 2);"),
        ("swap", "swap(m[1][0], m[0][0]);"),
    ] {
        rejected(id, DECLS, &with_setup(&format!("{call}\n")), "code: ", id);
    }
}

#[test]
fn a_whole_array_field_can_be_assigned() {
    let decls = format!("{DECLS}struct O begin p: P; end\n");
    for (id, place) in [
        ("field", "p.v"),
        ("nested", "o.p.v"),
        ("element", "(a[0]).v"),
    ] {
        let root = place.trim_end_matches(".v");
        prints(
            &format!("assign_{id}"),
            &decls,
            &with_setup(&format!(
                "let z: [I64; 3] = [23, 24, 25];\nlet o: O = O(p);\nlet keep: P = {root};\n\
{place} = z;\nz[0] = 99;\nprint({place}[0]);\nprint(keep.v[0]);\n"
            )),
            "23\n7\n",
        );
    }
}

#[test]
fn array_len_takes_any_array_read() {
    let decls = format!(
        "{DECLS}function grid() -> [[I64; 2]; 2] begin print(100); \
let g: [[I64; 2]; 2] = [[1, 2], [3, 4]]; return g; end\n\
function at(n: I64) -> I64 begin print(n); return n; end\n"
    );
    for (id, argument, expected) in [
        ("field", "p.v", "3\n"),
        ("element", "m[1]", "2\n"),
        ("field_of_element", "a[0].v", "3\n"),
        ("call", "row()", "2\n"),
        ("imported_call", "geo.make().v", "3\n"),
        ("once", "grid()[at(1)]", "100\n1\n2\n"),
    ] {
        prints(
            &format!("len_{id}"),
            &decls,
            &with_setup(&format!("print(array_len({argument}));\n")),
            expected,
        );
    }
}

#[test]
fn array_len_checks_the_indexes_of_a_computed_base() {
    for (form, files) in forms(
        DECLS,
        &with_setup("let i: I64 = 0;\ni = 5;\nprint(1);\nprint(array_len(m[i]));\nprint(2);\n"),
    ) {
        assert!(
            matches!(
                build(&format!("len_bounds_{form}"), &files),
                Outcome::Ran(code, out) if code != Some(0) && out == "1\n"
            ),
            "{form}"
        );
    }
    rejected(
        "len_constant",
        DECLS,
        &with_setup("print(array_len(m[2]));\n"),
        "code: IndexOutOfBounds",
        "",
    );
}

#[test]
fn a_non_array_index_base_is_named_without_calling_for_a_local() {
    rejected(
        "len_scalar",
        DECLS,
        &with_setup("print(array_len(p.q));\n"),
        "code: TypeMismatch",
        "Index base must be a fixed array, got",
    );
}
