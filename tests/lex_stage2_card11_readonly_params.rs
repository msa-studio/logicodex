//! LEX-BC Stage 2 Card 11 (D7): a mode-less parameter is read-only.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use logicodex::messages::{self, LANG_EN, LANG_MS};

const LANGS: [&str; 3] = ["en", "ms", "both"];
const KEY: &str = "semantic_gate.parameter_readonly";

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_card11_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project");
        for (file, source) in files {
            std::fs::write(dir.join(file), source).expect("write source");
        }
        Project(dir)
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .current_dir(&self.0)
            .env(
                "LOGICODEX_STD",
                Path::new(env!("CARGO_MANIFEST_DIR")).join("lib"),
            )
            .env_remove("LOGICODEX_LANG")
            .env_remove("RUST_BACKTRACE")
            .args(args)
            .output()
            .expect("run logicodex")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn root_and_imported(name: &str, source: &str) -> [(&'static str, Project); 2] {
    let root = Project::new(&format!("{name}_root"), &[("main.ldx", source)]);
    let imported = Project::new(
        &format!("{name}_imp"),
        &[
            (
                "main.ldx",
                "import dep;\nfunction main() -> I64 begin\n    return 0;\nend\n",
            ),
            ("dep.ldx", source),
        ],
    );
    [("main.ldx", root), ("dep.ldx", imported)]
}

/// Modules do not support `actor` (LDX-0109), so actor sources are root-only.
fn projects(name: &str, source: &str) -> Vec<(&'static str, Project)> {
    let mut projects = Vec::from(root_and_imported(name, source));
    if source.starts_with("actor") {
        projects.truncate(1);
    }
    projects
}

fn message(key: &str, fields: &[(&str, &str)], lang: &str) -> String {
    let fields: Vec<(&str, String)> = fields
        .iter()
        .map(|(name, value)| (*name, value.to_string()))
        .collect();
    let text = |language: &str| messages::render_language(key, language, &fields);
    match lang {
        "en" => text(LANG_EN),
        "ms" => text(LANG_MS),
        _ => format!("{} / {}", text(LANG_MS), text(LANG_EN)),
    }
}

/// `source` is rejected, root and imported, in every language, with exactly
/// `errors`: (catalog key, parameter name or "", `line:column`).
fn rejected(name: &str, source: &str, errors: &[(&str, &str, &str)]) {
    for (file, project) in projects(name, source) {
        for lang in LANGS {
            let output = project.run(&["check", "main.ldx", "--lang", lang]);
            let text = String::from_utf8_lossy(&output.stderr).into_owned();
            let context = format!("{name} {file} {lang}: {text}");
            assert!(!output.status.success(), "{context}");
            let lines = |prefix: &str| -> Vec<String> {
                text.lines()
                    .filter_map(|line| line.strip_prefix(prefix))
                    .map(str::to_string)
                    .collect()
            };
            let codes: Vec<String> = errors
                .iter()
                .map(|(key, ..)| messages::catalog().code(key).expect("code").to_string())
                .collect();
            assert_eq!(lines("code: "), codes, "{context}");
            let spans = lines("span: ");
            assert_eq!(spans.len(), errors.len(), "{context}");
            for (span, (key, param, at)) in spans.iter().zip(errors) {
                assert!(span.starts_with(&format!("{file}:{at}-")), "{context}");
                let fields: &[(&str, &str)] = if param.is_empty() {
                    &[]
                } else {
                    &[("name", param)]
                };
                let expected = message(key, fields, lang);
                assert!(text.lines().any(|line| line == expected), "{context}");
            }
        }
    }
}

const DECLS: &str =
    "struct P begin\n    x: I64;\nend\nfunction bump(INOUT n: I64) begin\n    n = n + 1;\nend\n";
const MAIN: &str = "function main() -> I64 begin\n    return 0;\nend\n";

/// `body` starts on line 8.
fn in_function(param: &str, body: &str) -> String {
    format!("{DECLS}function f({param}) begin\n{body}end\n{MAIN}")
}

#[test]
fn catalog_entry_is_exact() {
    assert_eq!(messages::catalog().code(KEY), Some("LDX-0199"));
    assert_eq!(
        message(KEY, &[("name", "n")], "en"),
        "Error: Parameter `n` is read-only; copy it into a `let` before changing it"
    );
    assert_eq!(
        message(KEY, &[("name", "n")], "ms"),
        "Ralat: Parameter `n` hanya boleh dibaca; salin ke dalam `let` sebelum mengubahnya"
    );
}

#[test]
fn each_write_form_is_rejected_once() {
    for (name, param, body, root) in [
        ("whole", "a: I64", "    a = 9;\n", "a"),
        ("compound", "a: I64", "    a += 1;\n", "a"),
        ("field", "q: P", "    q.x = 9;\n", "q"),
        ("field_compound", "q: P", "    q.x += 1;\n", "q"),
        ("element", "v: [I64; 2]", "    v[0] = 9;\n", "v"),
        ("element_compound", "v: [I64; 2]", "    v[0] += 1;\n", "v"),
        ("whole_struct", "q: P", "    q = P(9);\n", "q"),
    ] {
        rejected(name, &in_function(param, body), &[(KEY, root, "8:5")]);
    }
}

#[test]
fn inout_argument_is_rejected_at_the_argument() {
    rejected(
        "inout_whole",
        &in_function("a: I64", "    bump(a);\n"),
        &[(KEY, "a", "8:10")],
    );
}

#[test]
fn unsupported_inout_argument_keeps_its_one_error() {
    let key = "semantic_gate.inout_argument_not_local";
    for (name, param, body) in [
        ("inout_field", "q: P", "    bump(q.x);\n"),
        ("inout_element", "v: [I64; 2]", "    bump(v[0]);\n"),
    ] {
        rejected(name, &in_function(param, body), &[(key, "", "8:10")]);
    }
}

#[test]
fn nested_writes_are_rejected_once_each() {
    let body = "    if a == 0 begin\n        a = 1;\n    end\n    while a < 0 begin\n        a = 2;\n    end\n    loop begin\n        a = 3;\n        break;\n    end\n    match a begin\n        0 => begin a = 4; end,\n        _ => begin a = 5; end\n    end\n";
    rejected(
        "nested",
        &in_function("a: I64", body),
        &[
            (KEY, "a", "9:9"),
            (KEY, "a", "12:9"),
            (KEY, "a", "15:9"),
            (KEY, "a", "19:20"),
            (KEY, "a", "20:20"),
        ],
    );
}

#[test]
fn generic_function_is_rejected_once_for_all_instances() {
    let source = "function g<T>(a: T) begin\n    a = a;\nend\nfunction main() -> I64 begin\n    let n: I64 = 1;\n    let b: Bool = true;\n    g(n);\n    g(b);\n    return 0;\nend\n";
    rejected("generic", source, &[(KEY, "a", "2:5")]);
}

#[test]
fn actor_parameter_is_read_only() {
    let source = format!("actor W(n: I64) begin\n    n = 9;\nend\n{MAIN}");
    rejected("actor", &source, &[(KEY, "n", "2:5")]);
}

#[test]
fn owned_text_parameters_keep_their_codes() {
    for (name, body, key, at) in [
        (
            "text_whole",
            "    s = \"b\";\n",
            "semantic_gate.borrowed_param_reassigned",
            "8:5",
        ),
        (
            "text_inout",
            "    text_append(s, \"b\");\n",
            "semantic_gate.borrowed_param_mutated",
            "8:17",
        ),
    ] {
        rejected(name, &in_function("s: STR[8]", body), &[(key, "", at)]);
    }
}

fn only_code(name: &str, source: &str, code: &str) {
    for (file, project) in root_and_imported(name, source) {
        let output = project.run(&["check", "main.ldx", "--lang", "en"]);
        let text = String::from_utf8_lossy(&output.stderr);
        let codes: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("code: "))
            .collect();
        assert_eq!(codes, [code], "{file}: {text}");
    }
}

/// No source form writes through a raw pointer today, so these only show that
/// the read-only rule adds nothing to the existing errors.
#[test]
fn raw_pointer_index_is_not_reported_as_a_parameter_write() {
    let source = in_function("p: PTR<I64>", "    p[0] = 9;\n");
    only_code("pointer", &source, "LDX-0073");
}

#[test]
fn raw_pointer_field_is_not_reported_as_a_parameter_write() {
    let source = in_function("p: PTR<P>", "    p.x = 9;\n");
    only_code("pointer_field", &source, "LDX-0066");
}

#[test]
fn reassigning_a_pointer_parameter_is_a_parameter_write() {
    let source = in_function("p: PTR<I64>, q: PTR<I64>", "    p = q;\n");
    rejected("pointer_whole", &source, &[(KEY, "p", "8:5")]);
}

fn accepted(name: &str, source: &str, expected: &str) {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    for (file, project) in projects(name, source) {
        for lang in LANGS {
            let output = project.run(&["check", "main.ldx", "--lang", lang]);
            assert!(
                output.status.success(),
                "{name} {file} {lang}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
    let project = Project::new(&format!("{name}_run"), &[("main.ldx", source)]);
    let built = project.run(&["compile", "--profile", "actor", "-o", "out", "main.ldx"]);
    assert!(
        built.status.success(),
        "{name}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(project.0.join("out"))
        .output()
        .expect("run program");
    let got = String::from_utf8_lossy(&run.stdout);
    assert_eq!(
        got.split_whitespace().collect::<Vec<_>>().join(" "),
        expected,
        "{name}"
    );
}

#[test]
fn inout_sink_and_a_let_copy_stay_writable() {
    let source = format!(
        "{DECLS}function set(INOUT q: P, INOUT v: [I64; 2], INOUT n: I64) begin\n    q.x = 7;\n    v[0] += 7;\n    bump(n);\nend\nfunction own(SINK a: I64, SINK q: P) begin\n    a = 3;\n    q.x = a;\n    bump(a);\n    print q.x;\n    print a;\nend\nfunction copy(a: I64, q: P, v: [I64; 2]) begin\n    let a: I64 = a;\n    a = 9;\n    let c: P = q;\n    c.x = a;\n    let w: [I64; 2] = v;\n    w[0] = c.x;\n    bump(a);\n    print a;\n    print w[0];\nend\nfunction main() -> I64 begin\n    let q: P = P(1);\n    let v: [I64; 2] = [1, 2];\n    let n: I64 = 1;\n    set(q, v, n);\n    print q.x;\n    print v[0];\n    print n;\n    own(n, q);\n    copy(n, q, v);\n    print n;\n    print q.x;\n    return 0;\nend\n"
    );
    accepted("allowed", &source, "7 8 2 3 4 10 9 2 7");
}

#[test]
fn actor_channel_operations_and_a_let_copy_work() {
    let source = "actor W(ch: Channel<Sender, Receiver, I64>, n: I64) begin\n    let m: I64 = n;\n    m += 1;\n    ch.send(m);\nend\nfunction main() -> I64 begin\n    let ch = Channel::baru(1);\n    spawn W(ch, 4);\n    print ch.recv();\n    join W;\n    return 0;\nend\n";
    accepted("actor_channel", source, "5");
}
