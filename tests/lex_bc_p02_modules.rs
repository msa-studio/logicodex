//! LEX-BC P0-2 PR 2a, slices 1 and 2a (`OD-LEX-BC-P02-01` sections 2, 4 and 6,
//! `OD-LEX-BC-P02-02` sections 2 and 6): direct imports, the
//! `PrivateItemAccess` code, generated-name collisions, and exported structs
//! with qualified types and constructors.
//! Negative cases check code and both message languages through
//! `lower_module_graph`; positive cases compile and run through the binary.

#[path = "support/ldx_categories.inc"]
mod ldx;

use std::path::{Path, PathBuf};
use std::process::Command;

use logicodex::hir::{GraphLoweringError, LoweringContext, SymbolTable, TestSelection};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::module_loader::load_graph;
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::span::{Diagnostic, DiagnosticCode};
use logicodex::types::TypeRegistry;

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ldx_p02_mod_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create project dir");
        Project { dir }
    }

    fn file(&self, rel: &str, src: &str) -> PathBuf {
        let path = self.dir.join(rel);
        std::fs::write(&path, src).expect("write file");
        path
    }

    /// Lower the graph rooted at `root`; return the diagnostics with the
    /// module that produced them, or an empty list on success.
    fn diagnostics(&self, root: &Path) -> Vec<Diagnostic> {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let lexicon = Lexicon::from_path(&manifest.join("dict/core_map.json")).expect("lexicon");
        let parse = |source: &str, _path: &Path| {
            let tokens = Lexer::new(source, &lexicon)
                .tokenize()
                .map_err(|e| e.to_string())?;
            Parser::new(tokens)
                .with_pipeline(CompilerPipeline::Hir)
                .parse()
                .map_err(|e| e.to_string())
        };
        let graph = load_graph(root, &parse).expect("load graph");
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let mut context = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        match context.lower_module_graph(graph, TestSelection::All) {
            Ok(_) => Vec::new(),
            Err(GraphLoweringError::Diagnostics { diagnostics, .. }) => diagnostics,
            Err(other) => panic!("unexpected graph error: {other:?}"),
        }
    }

    fn compile_and_run(&self, root: &Path) -> String {
        let compile = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env("LOGICODEX_LANG", "both")
            .arg("compile")
            .arg(root)
            .output()
            .expect("spawn compile");
        assert!(
            compile.status.success(),
            "compile failed:\n{}",
            ldx::categories(&String::from_utf8_lossy(&compile.stderr))
        );
        let run = Command::new(root.with_extension(""))
            .output()
            .expect("run exe");
        String::from_utf8_lossy(&run.stdout).into_owned()
    }
}

fn expect_one(found: &[Diagnostic], code: DiagnosticCode, en: &str, ms: &str) {
    let ok = matches!(found, [d] if d.code == code && d.message_en() == en && d.message_ms() == ms);
    assert!(
        ok,
        "expected one {code:?} {en:?} / {ms:?}; got {:?}",
        found
            .iter()
            .map(|d| (d.code, d.message_en(), d.message_ms()))
            .collect::<Vec<_>>()
    );
}

const F: &str = "public function f() -> I64 begin\n    return 7;\nend\n";

fn not_imported(p: &Project, root: &Path, module: &str) {
    expect_one(
        &p.diagnostics(root),
        DiagnosticCode::UnknownName,
        &format!("Error: Module `{module}` is not imported in this file; add `import {module};`"),
        &format!(
            "Ralat: Modul `{module}` tidak diimport dalam fail ini; tambah `import {module};`"
        ),
    );
}

#[test]
fn root_calling_transitive_module_is_rejected() {
    let p = Project::new("transitive");
    p.file("b.ldx", F);
    p.file(
        "a.ldx",
        "import b;\npublic function g() -> I64 begin\n    return b.f();\nend\n",
    );
    let root = p.file("main.ldx", "import a;\nPAPAR b.f();\n");
    not_imported(&p, &root, "b");
}

#[test]
fn imported_module_without_its_own_import_is_rejected_in_both_import_orders() {
    for (name, order) in [
        ("early", "import b;\nimport a;\n"),
        ("late", "import a;\nimport b;\n"),
    ] {
        let p = Project::new(name);
        p.file("b.ldx", F);
        p.file(
            "a.ldx",
            "public function g() -> I64 begin\n    return b.f();\nend\n",
        );
        let root = p.file("main.ldx", &format!("{order}PAPAR a.g();\n"));
        not_imported(&p, &root, "b");
    }
}

#[test]
fn direct_imports_run_and_repeated_import_is_accepted() {
    let p = Project::new("direct");
    p.file("b.ldx", F);
    p.file(
        "a.ldx",
        "import b;\npublic function g() -> I64 begin\n    return b.f() + 1;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import a;\nimport b;\nimport a;\nPAPAR a.g();\nPAPAR b.f();\n",
    );
    assert_eq!(
        p.compile_and_run(&root)
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["8", "7"]
    );
}

#[test]
fn missing_function_in_loaded_module_keeps_not_found() {
    let p = Project::new("notfound");
    p.file("a.ldx", F);
    let root = p.file("main.ldx", "import a;\nPAPAR a.nope();\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::UnknownFunction,
        "Error: Function `a.nope` was not found (it may not be declared `public`, or the module is not imported)",
        "Ralat: Fungsi `a.nope` tidak ditemui (mungkin tidak diisytiharkan `public`, atau modul tidak diimport)",
    );
}

#[test]
fn private_function_uses_private_item_access_with_unchanged_text() {
    let p = Project::new("private");
    p.file("a.ldx", "function f() -> I64 begin\n    return 7;\nend\n");
    let root = p.file("main.ldx", "import a;\nPAPAR a.f();\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::PrivateItemAccess,
        "Error: Function `a.f` is private (not declared `public`); it cannot be called from outside module `a`",
        "Ralat: Fungsi `a.f` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh dipanggil dari luar modul `a`",
    );
}

#[test]
fn generated_name_collision_between_functions_is_rejected() {
    let p = Project::new("collide");
    p.file(
        "a.ldx",
        "public function b__f() -> I64 begin\n    return 1;\nend\n",
    );
    p.file("a__b.ldx", F);
    let root = p.file("main.ldx", "import a;\nimport a__b;\nPAPAR a.b__f();\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::DuplicateDefinition,
        "Error: `a.b__f` and `a__b.f` produce the same internal name; rename one of them",
        "Ralat: `a.b__f` dan `a__b.f` menghasilkan nama dalaman yang sama; namakan semula salah satu",
    );
}

#[test]
fn dotted_and_underscored_module_names_still_run() {
    let p = Project::new("dotted");
    std::fs::create_dir_all(p.dir.join("a")).expect("create a/");
    p.file("a/b.ldx", F);
    p.file(
        "a_b.ldx",
        "public function g() -> I64 begin\n    return 2;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import a.b;\nimport a_b;\nPAPAR a.b.f();\nPAPAR a_b.g();\n",
    );
    assert_eq!(
        p.compile_and_run(&root)
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["7", "2"]
    );
}

const POINT: &str = "public struct Point begin\n    x: I64;\n    y: I64;\nend\n\
struct Hidden begin\n    z: I64;\nend\n\
public function mk(n: I64) -> Point begin\n    return Point(n, n + 1);\nend\n\
public function sum(p: Point) -> I64 begin\n    return p.x + p.y;\nend\n";

#[test]
fn exported_struct_runs_with_qualified_names_and_a_root_type_of_the_same_name() {
    let p = Project::new("types_run");
    p.file("a.ldx", POINT);
    let root = p.file(
        "main.ldx",
        "import a;\nstruct Point begin\n    q: I64;\nend\n\
function main() -> I64 begin\n\
    let p: a.Point = a.Point(3, 4);\n    let r: Point = Point(9);\n\
    PAPAR a.sum(p);\n    PAPAR r.q;\n    PAPAR p.y;\n\
    return 0;\nend\n",
    );
    assert_eq!(
        p.compile_and_run(&root)
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["7", "9", "4"]
    );
}

#[test]
fn same_type_name_in_two_modules_stays_two_types() {
    let p = Project::new("types_two");
    p.file(
        "a.ldx",
        "public struct T begin\n    x: I64;\nend\npublic function mk() -> T begin\n    return T(1);\nend\n",
    );
    p.file(
        "b.ldx",
        "public struct T begin\n    x: I64;\n    y: I64;\nend\npublic function mk() -> T begin\n    return T(2, 3);\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import a;\nimport b;\nlet u: a.T = a.mk();\nlet v: b.T = b.mk();\nPAPAR u.x;\nPAPAR v.y;\n",
    );
    assert_eq!(
        p.compile_and_run(&root)
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["1", "3"]
    );
}

#[test]
fn private_type_is_denied_with_private_item_access() {
    let p = Project::new("types_private");
    p.file("a.ldx", POINT);
    let root = p.file("main.ldx", "import a;\nlet h: a.Hidden = a.Hidden(1);\n");
    let found = p.diagnostics(&root);
    assert!(
        found.len() == 2
            && found.iter().all(|d| d.code == DiagnosticCode::PrivateItemAccess
                && d.message_en()
                    == "Error: Type `a.Hidden` is private (not declared `public`); it cannot be used from outside module `a`"
                && d.message_ms()
                    == "Ralat: Jenis `a.Hidden` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh digunakan dari luar modul `a`"),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn missing_type_keeps_its_own_code() {
    let p = Project::new("types_missing");
    p.file("a.ldx", POINT);
    let root = p.file("main.ldx", "import a;\nlet h: a.Nope = a.Nope(1);\n");
    let found = p.diagnostics(&root);
    assert!(
        !found.is_empty()
            && found.iter().all(|d| d.code == DiagnosticCode::UnknownType
                && d.message_en() == "Error: Type `a.Nope` was not found"
                && d.message_ms() == "Ralat: Jenis `a.Nope` tidak ditemui"),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn type_of_a_module_that_is_only_reached_transitively_is_not_imported() {
    let p = Project::new("types_transitive");
    p.file("b.ldx", POINT);
    p.file(
        "a.ldx",
        "import b;\npublic function g() -> I64 begin\n    return b.sum(b.mk(1));\nend\n",
    );
    let root = p.file("main.ldx", "import a;\nlet q: b.Point = b.Point(1, 2);\n");
    let found = p.diagnostics(&root);
    assert!(
        !found.is_empty()
            && found.iter().all(|d| d.code == DiagnosticCode::UnknownName
                && d.message_en()
                    == "Error: Module `b` is not imported in this file; add `import b;`"),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn imported_module_must_import_the_module_of_a_type_it_names() {
    let p = Project::new("types_module_import");
    p.file("b.ldx", POINT);
    p.file(
        "a.ldx",
        "public function g() -> I64 begin\n    let q: b.Point = b.Point(1, 2);\n    return 0;\nend\n",
    );
    let root = p.file("main.ldx", "import b;\nimport a;\nPAPAR a.g();\n");
    let found = p.diagnostics(&root);
    assert!(
        !found.is_empty()
            && found.iter().all(|d| d.code == DiagnosticCode::UnknownName
                && d.message_en()
                    == "Error: Module `b` is not imported in this file; add `import b;`"),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn qualified_type_without_any_import_is_not_found() {
    let p = Project::new("types_no_import");
    let root = p.file("main.ldx", "let q: a.Point = a.Point(1, 2);\n");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lexicon = Lexicon::from_path(&manifest.join("dict/core_map.json")).expect("lexicon");
    let source = std::fs::read_to_string(&root).expect("read");
    let tokens = Lexer::new(&source, &lexicon).tokenize().expect("lex");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut context = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let found = context
        .lower_program_with_metadata(program)
        .expect_err("rejected");
    assert!(
        found.iter().any(|d| d.code == DiagnosticCode::UnknownType
            && d.message_en() == "Error: Type `a.Point` was not found"),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn qualified_struct_constructor_argument_error_uses_enclosing_statement_span() {
    let p = Project::new("constructor_span");
    p.file(
        "geo.ldx",
        "public struct Point begin\n    x: I64;\n    y: I64;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import geo;\n\nfunction main() -> I64 begin\n    return geo.Point(true, 2 + 123456789);\nend\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .arg("compile")
        .arg(&root)
        .output()
        .expect("spawn compile");
    assert!(
        !output.status.success(),
        "constructor type mismatch must fail"
    );
    let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
    assert!(
        stderr.contains("argument 1 type mismatch"),
        "expected constructor argument diagnostic, got:\n{stderr}"
    );
    assert!(
        stderr.contains("span: main.ldx:4:5-4:43"),
        "expected enclosing statement span, got:\n{stderr}"
    );
}

#[test]
fn imported_module_test_bodies_are_not_name_checked_but_root_tests_are() {
    let p = Project::new("imported_tests");
    p.file(
        "geo.ldx",
        "public struct Point begin\n    x: I64;\n    y: I64;\nend\n",
    );
    p.file(
        "a.ldx",
        "test function imported_test() -> I64 begin\n    let p: geo.Point = geo.Point(1, 2);\n    return 0;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import geo;\nimport a;\ntest function root_test() -> I64 begin\n    let p: geo.Point = geo.Point(1, 2);\n    return 0;\nend\n",
    );
    assert!(
        p.diagnostics(&root).is_empty(),
        "imported test bodies must be ignored while root test bodies resolve"
    );

    let root_bad = p.file(
        "main_bad.ldx",
        "import geo;\ntest function root_test() -> I64 begin\n    let p: missing.Point = missing.Point(1, 2);\n    return 0;\nend\n",
    );
    assert!(
        p.diagnostics(&root_bad)
            .iter()
            .any(|d| d.code == DiagnosticCode::UnknownType),
        "root test bodies must still resolve qualified types"
    );
}

impl Project {
    /// Compile `root` with the binary and require exactly one diagnostic with
    /// this code, both messages and this source line.
    fn compile_rejects(&self, root: &Path, code: &str, en: &str, ms: &str, line: usize) {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env("LOGICODEX_LANG", "both")
            .arg("compile")
            .arg(root)
            .output()
            .expect("spawn compile");
        let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
        assert!(!output.status.success(), "must be rejected:\n{stderr}");
        let ok = stderr.matches("code: ").count() == 1
            && !stderr.contains("Diagnostic {")
            && stderr.contains(&format!("code: {code}\n"))
            && stderr.contains(&format!("\n{ms} / {en}\n"))
            && stderr.contains(&format!(".ldx:{line}:"))
            && !stderr.contains("__ldx")
            && !stderr.contains("panicked");
        assert!(ok, "expected {code} {en:?} at line {line}; got:\n{stderr}");
    }
}

/// Modules `a` and `a__b` declaring `b__K` and `K`, which share one generated
/// name. Each order of the two imports must name the first one first.
fn collides(name: &str, in_a: &str, in_a_b: &str) {
    for (order, imports, first, second) in [
        ("ab", "import a;\nimport a__b;\n", "a.b__K", "a__b.K"),
        ("ba", "import a__b;\nimport a;\n", "a__b.K", "a.b__K"),
    ] {
        let p = Project::new(&format!("{name}_{order}"));
        p.file("a.ldx", in_a);
        p.file("a__b.ldx", in_a_b);
        let root = p.file("main.ldx", &format!("{imports}PAPAR 1;\n"));
        p.compile_rejects(
            &root,
            "DuplicateDefinition",
            &format!(
                "Error: `{first}` and `{second}` produce the same internal name; rename one of them"
            ),
            &format!(
                "Ralat: `{first}` dan `{second}` menghasilkan nama dalaman yang sama; namakan semula salah satu"
            ),
            1,
        );
    }
}

const BK_ONE: &str = "public struct b__K begin\n    x: I64;\nend\n";
const K_ONE: &str = "public struct K begin\n    x: I64;\nend\n";
const K_TWO: &str = "public struct K begin\n    y: I64;\n    z: I64;\nend\n";
const BK_FN: &str = "public function b__K(x: I64) -> I64 begin\n    return x;\nend\n";
const K_FN: &str = "public function K(x: I64) -> I64 begin\n    return x;\nend\n";

#[test]
fn generated_name_collision_between_structs_with_equal_fields_is_rejected() {
    collides("ss_same", BK_ONE, K_ONE);
}

#[test]
fn generated_name_collision_between_structs_with_different_fields_is_rejected() {
    collides("ss_diff", BK_ONE, K_TWO);
}

#[test]
fn generated_name_collision_between_struct_and_function_is_rejected() {
    collides("sf_same", BK_ONE, K_FN);
    collides(
        "sf_diff",
        "public struct b__K begin\n    x: Bool;\n    y: I64;\nend\n",
        K_FN,
    );
}

#[test]
fn generated_name_collision_between_function_and_struct_is_rejected() {
    collides("fs_same", BK_FN, K_ONE);
    collides("fs_diff", BK_FN, K_TWO);
}

/// `item` is declared on line 4 of module `a`, after a private `Hidden`.
fn exposes(name: &str, item: &str, declaration: &str) {
    let p = Project::new(name);
    p.file(
        "a.ldx",
        &format!("struct Hidden begin\n    z: I64;\nend\n{declaration}"),
    );
    // The importer never uses the item.
    let root = p.file("main.ldx", "import a;\nPAPAR 1;\n");
    p.compile_rejects(
        &root,
        "PrivateItemAccess",
        &format!(
            "Error: Public item `a.{item}` exposes private type `Hidden`; declare `Hidden` as `public`"
        ),
        &format!(
            "Ralat: Item awam `a.{item}` mendedahkan jenis persendirian `Hidden`; isytiharkan `Hidden` sebagai `public`"
        ),
        4,
    );
}

#[test]
fn private_type_in_public_function_parameter_or_return_is_rejected() {
    let body = "begin\n    return 0;\nend\n";
    for (name, params, ret) in [
        ("sig_param", "h: Hidden", "I64"),
        ("sig_return", "n: I64", "Hidden"),
        ("sig_twice", "h: Hidden, i: Hidden", "Hidden"),
        ("sig_pointer", "h: PTR<Hidden>", "I64"),
        ("sig_array", "h: [Hidden; 2]", "I64"),
        ("sig_slice", "h: []Hidden", "I64"),
        ("sig_buffer", "h: Buffer<Hidden>", "I64"),
        ("sig_option", "n: I64", "Option<Hidden>"),
        ("sig_ok", "n: I64", "Result<Hidden, I64>"),
        ("sig_err", "n: I64", "Result<I64, Hidden>"),
        ("sig_nested", "n: I64", "Option<[Hidden; 2]>"),
        ("sig_generic", "h: Box<Hidden>", "I64"),
    ] {
        exposes(
            name,
            "f",
            &format!("public function f({params}) -> {ret} {body}"),
        );
    }
}

#[test]
fn private_type_in_public_struct_field_is_rejected() {
    for (name, ty) in [
        ("field_plain", "Hidden"),
        ("field_nested", "Option<PTR<Hidden> >"),
    ] {
        exposes(
            name,
            "Wrap",
            &format!("public struct Wrap begin\n    h: {ty};\nend\n"),
        );
    }
}

#[test]
fn private_type_in_private_items_of_an_imported_module_runs() {
    let p = Project::new("sig_private");
    p.file(
        "a.ldx",
        "struct Hidden begin\n    z: I64;\nend\n\
struct Wrap begin\n    h: Hidden;\nend\n\
function mk(n: I64) -> Hidden begin\n    return Hidden(n);\nend\n\
function get(w: Wrap) -> I64 begin\n    let h: Hidden = w.h;\n    return h.z;\nend\n\
public function f() -> I64 begin\n    return get(Wrap(mk(6)));\nend\n",
    );
    let root = p.file("main.ldx", "import a;\nPAPAR a.f();\n");
    assert_eq!(p.compile_and_run(&root).trim(), "6");
}

#[test]
fn root_public_signature_with_a_private_type_still_runs() {
    let p = Project::new("sig_root");
    let root = p.file(
        "main.ldx",
        "struct Kx begin a: I64; end\n\
public function mk() -> Kx begin return Kx(5); end\n\
function main() -> I64 begin\n    let k: Kx = mk();\n    PAPAR k.a;\n    return 0;\nend\n",
    );
    assert_eq!(p.compile_and_run(&root).trim(), "5");
}

impl Project {
    fn runs(&self, root: &Path, expected: &[&str]) {
        let out = self.compile_and_run(root);
        assert_eq!(out.split_whitespace().collect::<Vec<_>>(), expected);
    }

    /// The driver's text form: code, both messages and the exact span.
    fn fails_at(&self, root: &Path, code: &str, en: &str, ms: &str, span: &str) {
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env("LOGICODEX_LANG", "both")
            .arg("compile")
            .arg(root)
            .output()
            .expect("spawn compile");
        let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
        assert!(!output.status.success(), "must be rejected:\n{stderr}");
        let file = root.file_name().expect("root file").to_string_lossy();
        let text = format!("code: {code}\nspan: {file}:{span}\n{ms} / {en}\n");
        assert!(stderr.contains(&text), "expected {text}; got:\n{stderr}");
        assert_eq!(stderr.matches("code: ").count(), 1, "{stderr}");
    }

    /// Exactly one lowering diagnostic, at this source position.
    fn rejects_at(&self, root: &Path, code: DiagnosticCode, en: &str, ms: &str, at: (u32, u32)) {
        let found = self.diagnostics(root);
        expect_one(&found, code, en, ms);
        assert_eq!(
            (
                found[0].primary_span.start_line,
                found[0].primary_span.start_col
            ),
            at
        );
    }
}

#[test]
fn imported_enums_never_match_by_short_name() {
    let p = Project::new("enum_identity");
    let code = |base: u8, order: &str| {
        format!(
            "public enum Color begin\n{order}end\n\
public function code(col: Color) -> I64 begin\n    match col begin\n\
        Color::Red => begin return {base}0; end,\n\
        Color::Green => begin return {base}1; end,\n\
        Color::Blue => begin return {base}2; end\n    end\n    return 0;\nend\n"
        )
    };
    let a = code(1, "    Red;\n    Green;\n    Blue;\n");
    p.file(
        "a.ldx",
        &format!(
            "{a}public function pick() -> Color begin\n    return Color::Blue;\nend\n\
public struct Tag begin\n    col: Color;\nend\n"
        ),
    );
    p.file("b.ldx", &code(2, "    Blue;\n    Green;\n    Red;\n"));
    let root = p.file(
        "main.ldx",
        "import a;\nimport b;\nenum Color begin\n    Green;\n    Red;\n    Blue;\nend\n\
function main() -> I64 begin\n\
    PAPAR a.code(a.Color::Green);\n    PAPAR b.code(b.Color::Red);\n\
    let x: a.Color = a.pick();\n\
    match x begin\n        a.Color::Red => begin PAPAR 40; end,\n\
        a.Color::Green => begin PAPAR 41; end,\n\
        a.Color::Blue => begin PAPAR 42; end\n    end\n\
    let r: Color = Color::Red;\n\
    match r begin\n        Color::Green => begin PAPAR 30; end,\n\
        Color::Red => begin PAPAR 31; end,\n\
        Color::Blue => begin PAPAR 32; end\n    end\n\
    let t: a.Tag = a.Tag(a.Color::Green);\n    PAPAR a.code(t.col);\n\
    PAPAR a.Color::Blue;\n    PAPAR b.Color::Blue;\n    PAPAR Color::Red;\n\
    return 0;\nend\n",
    );
    p.runs(&root, &["11", "20", "42", "31", "11", "2", "0", "1"]);
}

#[test]
fn imported_enum_runs_with_malay_keywords() {
    let p = Project::new("enum_malay");
    p.file(
        "a.ldx",
        "public PILIHAN Warna MULA\n    Merah;\n    Biru;\nTAMAT\n\
public FUNGSI kod(w: Warna) -> I64 MULA\n    match w MULA\n\
        Warna::Biru => MULA PULANG 7; TAMAT,\n        _ => MULA PULANG 8; TAMAT\n\
    TAMAT\n    PULANG 0;\nTAMAT\n",
    );
    let root = p.file(
        "main.ldx",
        "import a;\nBINA w: a.Warna = a.Warna::Biru;\nPAPAR a.kod(w);\nPAPAR a.kod(a.Warna::Merah);\n",
    );
    p.runs(&root, &["7", "8"]);
}

const COLOR: &str = "public enum Color begin\n    Red;\n    Green;\nend\n\
enum Secret begin\n    X;\nend\n";

fn enum_rejects(name: &str, main: &str, code: DiagnosticCode, en: &str, ms: &str, at: (u32, u32)) {
    let p = Project::new(name);
    p.file("a.ldx", COLOR);
    let root = p.file("main.ldx", &format!("import a;\n{main}"));
    p.rejects_at(&root, code, en, ms, at);
}

#[test]
fn private_and_missing_enums_keep_their_codes_at_the_source_position() {
    enum_rejects(
        "enum_private",
        "PAPAR 1;\nPAPAR a.Secret::X;\n",
        DiagnosticCode::PrivateItemAccess,
        "Error: Type `a.Secret` is private (not declared `public`); it cannot be used from outside module `a`",
        "Ralat: Jenis `a.Secret` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh digunakan dari luar modul `a`",
        (3, 7),
    );
    enum_rejects(
        "enum_missing",
        "PAPAR a.Nope::X;\n",
        DiagnosticCode::UnknownType,
        "Error: Type `a.Nope` was not found",
        "Ralat: Jenis `a.Nope` tidak ditemui",
        (2, 7),
    );
}

#[test]
fn qualified_variant_errors_have_the_construct_or_arm_position() {
    enum_rejects(
        "enum_variant",
        "let col: a.Color = a.Color::Pink;\n",
        DiagnosticCode::UnknownEnumVariant,
        "Error: Enum variant `a.Color::Pink` was not found",
        "Ralat: Varian enum `a.Color::Pink` tidak ditemui",
        (2, 20),
    );
    enum_rejects(
        "enum_arity",
        "let col: a.Color = a.Color::Red(1);\n",
        DiagnosticCode::TypeMismatch,
        "Error: Variant `a.Color::Red` takes 0 values but 1 were given",
        "Ralat: Varian `a.Color::Red` menerima 0 nilai tetapi 1 diberikan",
        (2, 20),
    );
}

/// The compiler's rendered diagnostics for `main`, in both languages.
fn rendered(root: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", "both")
        .arg("check")
        .arg(root)
        .output()
        .expect("spawn check");
    assert!(!output.status.success(), "must be rejected");
    ldx::categories(&String::from_utf8_lossy(&output.stderr))
}

/// The values of an arm are judged by `semantic_gate` (card 13), at the arm: a
/// lowering that sees only the file would report it there, but not the missing
/// variant, so the gate's two diagnostics are both asserted, exactly.
#[test]
fn qualified_arm_arity_is_judged_by_the_gate_at_the_arm() {
    let p = Project::new("enum_arm");
    p.file("a.ldx", COLOR);
    let root = p.file(
        "main.ldx",
        "import a;\nlet col: a.Color = a.Color::Red;\nmatch col begin\n    a.Color::Red(v) => begin PAPAR 1; end\nend\n",
    );
    assert!(p.diagnostics(&root).is_empty(), "lowering judges no arm");
    let text = rendered(&root);
    let arm = ldx::categories(
        "code: LDX-0014\nspan: main.ldx:4:5-4:42\n\
Ralat: Varian `a.Color::Red` menerima 0 nilai tetapi 1 diberikan / \
Error: Variant `a.Color::Red` takes 0 values but 1 were given\n",
    );
    let missing = ldx::categories(
        "code: LDX-0202\nspan: main.ldx:3:7-3:10\n\
Ralat: `match` tidak meliputi `a.Color::Green`; tambah cabang untuknya atau cabang `_` / \
Error: `match` does not cover `a.Color::Green`; add an arm for it or a `_` arm\n",
    );
    assert!(text.contains(&arm), "{text}");
    assert!(text.contains(&missing), "{text}");
    assert!(text.find(&arm) < text.find(&missing), "{text}");
}

#[test]
fn imported_module_reports_its_own_variant_errors_with_source_names() {
    let p = Project::new("enum_local_variant");
    p.file(
        "a.ldx",
        &format!("{COLOR}public function f() -> I64 begin\n    let col: Color = Color::Pink;\n    return 0;\nend\n"),
    );
    let root = p.file("main.ldx", "import a;\nPAPAR 1;\n");
    p.rejects_at(
        &root,
        DiagnosticCode::UnknownEnumVariant,
        "Error: Enum variant `a.Color::Pink` was not found",
        "Ralat: Varian enum `a.Color::Pink` tidak ditemui",
        (9, 5),
    );
}

#[test]
fn imported_variant_does_not_match_a_root_enum_annotation() {
    let p = Project::new("enum_annotation");
    p.file("a.ldx", COLOR);
    let root = p.file(
        "main.ldx",
        "import a;\nenum Color begin\n    Red;\nend\nlet col: Color = a.Color::Red;\n",
    );
    p.fails_at(
        &root,
        "EnumTypeMismatch",
        "Error: Enum variant `a.Color::Red` does not match expected enum `Color` in binding",
        "Ralat: Varian enum `a.Color::Red` tidak sepadan dengan enum dijangka `Color` dalam binding",
        "5:1-5:31",
    );
}

#[test]
fn qualified_variant_of_a_transitive_or_unimported_module_is_rejected() {
    let p = Project::new("enum_transitive");
    p.file("b.ldx", COLOR);
    p.file("a.ldx", "import b;\n");
    let root = p.file("main.ldx", "import a;\nPAPAR b.Color::Red;\n");
    not_imported(&p, &root, "b");
    let alone = p.file("alone.ldx", "PAPAR a.Color::Red;\n");
    p.fails_at(
        &alone,
        "UnknownType",
        "Error: Type `a.Color` was not found",
        "Ralat: Jenis `a.Color` tidak ditemui",
        "1:7-1:19",
    );
}

#[test]
fn struct_constructor_error_in_a_condition_has_the_condition_position() {
    let p = Project::new("cond_span");
    p.file("a.ldx", "public struct P begin\n    x: I64;\nend\n");
    let root = p.file(
        "main.ldx",
        "import a;\nPAPAR 1;\nif a.P(true).x == 1 begin\n    PAPAR 2;\nend\n",
    );
    p.fails_at(
        &root,
        "TypeMismatch",
        "Error: Function `a.P` argument 1 type mismatch: expected I64, got Bool",
        "Ralat: Jenis argumen fungsi `a.P` tidak sepadan pada argumen 1: dijangka I64, diterima Bool",
        "3:4-3:20",
    );
}

const BK_ENUM: &str = "public enum b__K begin\n    X;\nend\n";
const K_ENUM: &str = "public enum K begin\n    Y;\n    Z;\nend\n";

#[test]
fn generated_name_collision_with_enums_is_rejected() {
    collides("ee", BK_ENUM, K_ENUM);
    collides("es", BK_ENUM, K_ONE);
    collides("se", BK_ONE, K_ENUM);
    collides("ef", BK_ENUM, K_FN);
    collides("fe", BK_FN, K_ENUM);
}

#[test]
fn same_module_type_clash_in_an_imported_module_names_the_source_item() {
    for (name, module) in [
        ("dup_sf", format!("{K_ONE}{K_FN}")),
        ("dup_se", format!("{K_ONE}{K_ENUM}")),
    ] {
        let p = Project::new(name);
        p.file("a.ldx", &module);
        let root = p.file("main.ldx", "import a;\nPAPAR 1;\n");
        p.compile_rejects(
            &root,
            "DuplicateDefinition",
            "Error: Name 'K' is defined more than once",
            "Ralat: Nama 'K' ditakrif lebih daripada sekali",
            4,
        );
    }
}

#[test]
fn private_enum_in_a_public_item_is_rejected() {
    for (name, item, decl) in [
        (
            "enum_sig_param",
            "f",
            "public function f(h: Hidden) -> I64 begin\n    return 0;\nend\n",
        ),
        (
            "enum_sig_return",
            "f",
            "public function f() -> Option<Hidden> begin\n    return 0;\nend\n",
        ),
        (
            "enum_sig_field",
            "Wrap",
            "public struct Wrap begin\n    h: Hidden;\nend\n",
        ),
    ] {
        let p = Project::new(name);
        p.file("a.ldx", &format!("enum Hidden begin\n    Z;\nend\n{decl}"));
        let root = p.file("main.ldx", "import a;\nPAPAR 1;\n");
        p.compile_rejects(
            &root,
            "PrivateItemAccess",
            &format!("Error: Public item `a.{item}` exposes private type `Hidden`; declare `Hidden` as `public`"),
            &format!("Ralat: Item awam `a.{item}` mendedahkan jenis persendirian `Hidden`; isytiharkan `Hidden` sebagai `public`"),
            4,
        );
    }
}

#[test]
fn dotted_module_enum_and_generic_use_in_the_root_run() {
    let p = Project::new("enum_generic");
    std::fs::create_dir_all(p.dir.join("a")).expect("create a/");
    p.file("a/b.ldx", COLOR);
    let root = p.file(
        "main.ldx",
        "import a.b;\nenum Color begin\n    Green;\n    Red;\nend\n\
function id<T>(x: T) -> T begin\n    return x;\nend\n\
function main() -> I64 begin\n\
    PAPAR id(a.b.Color::Green);\n    PAPAR id(Color::Green);\n\
    let o: Option<a.b.Color> = Some(a.b.Color::Green);\n\
    match o begin\n        Some(v) => begin PAPAR v; end,\n        None => begin PAPAR 9; end\n    end\n\
    return 0;\nend\n",
    );
    p.runs(&root, &["1", "0", "1"]);
}

// PR 2b-i: one monomorphization over the graph.

/// The graph program must print what its single-file form prints.
fn matches_single_file(name: &str, module: &str, root: &str, single: &str, expected: &[&str]) {
    let p = Project::new(name);
    p.file("a.ldx", module);
    let graph = p.file("main.ldx", root);
    let single = p.file("single.ldx", single);
    p.runs(&graph, expected);
    p.runs(&single, expected);
}

const OPTIONS: &str = "public function g(x: Bool) -> Option<Bool> begin
    if x == true begin
        return Some(true);
    end
    return None;
end
public function h() -> Option<U8> begin
    return Some(7 as U8);
end
public function take(o: Option<Bool>) -> I64 begin
    match o begin
        Some(v) => begin PAPAR v; end,
        None => begin PAPAR 8; end
    end
    return 0;
end
";

const USE_OPTIONS: &str = "function main() -> I64 begin
    let x: Option<Bool> = @g(true);
    match x begin
        Some(v) => begin PAPAR v; end,
        None => begin PAPAR 9; end
    end
    match @g(false) begin
        Some(v) => begin PAPAR v; end,
        None => begin PAPAR 9; end
    end
    match @h() begin
        Some(v) => begin PAPAR v; end,
        None => begin PAPAR 9; end
    end
    let a: I64 = @take(None);
    let b: I64 = @take(Some(false));
    return 0;
end
";

#[test]
fn imported_option_bool_and_u8_returns_run_like_one_file() {
    matches_single_file(
        "b1_option",
        OPTIONS,
        &format!("import a;\n{}", USE_OPTIONS.replace('@', "a.")),
        &format!(
            "{}{}",
            OPTIONS.replace("public ", ""),
            USE_OPTIONS.replace('@', "")
        ),
        &["1", "9", "7", "8", "0"],
    );
}

#[test]
fn root_generic_call_infers_from_a_qualified_call() {
    let module = "public function f() -> I64 begin
    return 7;
end
public function t() -> Bool begin
    return true;
end
";
    let main = "function id<T>(x: T) -> T begin
    return x;
end
function main() -> I64 begin
    PAPAR id(@f());
    PAPAR id(@t());
    return 0;
end
";
    matches_single_file(
        "b1_id",
        module,
        &format!("import a;\n{}", main.replace('@', "a.")),
        &format!("{}{}", module.replace("public ", ""), main.replace('@', "")),
        &["7", "1"],
    );
}

const PICK: &str = "public enum Col begin
    Red;
    Green;
end
public function code(col: Col) -> I64 begin
    match col begin
        Col::Red => begin return 10; end,
        Col::Green => begin return 11; end
    end
end
public function pick() -> Col begin
    return Col::Green;
end
";

#[test]
fn exhaustive_enum_matches_that_return_from_every_arm_run_like_one_file() {
    let main = "function name(col: @Col) -> I64 begin
    match col begin
        @Col::Red => begin return 20; end,
        @Col::Green => begin return 21; end
    end
end
function direct() -> I64 begin
    match @pick() begin
        @Col::Red => begin return 30; end,
        @Col::Green => begin return 31; end
    end
end
function main() -> I64 begin
    PAPAR @code(@Col::Red);
    PAPAR name(@pick());
    PAPAR direct();
    return 0;
end
";
    matches_single_file(
        "b1_exhaustive",
        PICK,
        &format!("import a;\n{}", main.replace('@', "a.")),
        &format!("{}{}", PICK.replace("public ", ""), main.replace('@', "")),
        &["10", "21", "31"],
    );
}

#[test]
fn non_exhaustive_enum_return_stays_rejected_in_module_and_root() {
    let partial = "function g(col: @Col) -> I64 begin
    match col begin
        @Col::Red => begin return 1; end
    end
end
";
    let en = "Error: `match` does not cover `a.Col::Green`; add an arm for it or a `_` arm";
    let ms = "Ralat: `match` tidak meliputi `a.Col::Green`; tambah cabang untuknya atau cabang `_`";
    let color = "public enum Col begin
    Red;
    Green;
end
";
    for (name, module, main, span) in [
        (
            "b1_partial_module",
            format!("{color}{}", partial.replace('@', "")),
            "import a;\nPAPAR 1;\n".to_string(),
            "a.ldx:6:11-6:14",
        ),
        (
            "b1_partial_root",
            color.to_string(),
            format!("import a;\n{}PAPAR 1;\n", partial.replace('@', "a.")),
            "main.ldx:3:11-3:14",
        ),
    ] {
        let p = Project::new(name);
        p.file("a.ldx", &module);
        let root = p.file("main.ldx", &main);
        let found = p.diagnostics(&root);
        // semantic_gate owns this rule, so lowering succeeds and compile fails.
        assert!(found.is_empty(), "{found:?}");
        let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
            .env("LOGICODEX_LANG", "both")
            .arg("compile")
            .arg(&root)
            .output()
            .expect("spawn compile");
        let stderr = ldx::categories(&String::from_utf8_lossy(&output.stderr));
        assert!(!output.status.success(), "must be rejected:\n{stderr}");
        let block = ldx::categories(&format!("code: LDX-0202\nspan: {span}\n{ms} / {en}\n"));
        assert!(stderr.contains(&block), "{stderr}");
    }
}

#[test]
fn generic_instance_limit_counts_the_whole_graph() {
    let options = |range: std::ops::Range<usize>| -> String {
        range
            .map(|n| format!("function g{n}(o: Option<STR[{n}]>) -> I64 begin return 0; end\n"))
            .collect()
    };
    let p = Project::new("b1_limit");
    p.file("a.ldx", &options(1..201));
    let alone = p.file("alone.ldx", &format!("{}PAPAR 1;\n", options(201..301)));
    assert!(p.diagnostics(&alone).is_empty());
    let root = p.file(
        "main.ldx",
        &format!("import a;\n{}PAPAR 1;\n", options(201..301)),
    );
    let found = p.diagnostics(&root);
    assert!(
        matches!(found.as_slice(), [d] if d.code == DiagnosticCode::GenericInstanceLimit
            && d.message_en().contains("Option<STR[257]>")),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn imported_modules_keep_the_constructor_and_local_name_forms_they_accept_today() {
    let p = Project::new("b1_keep");
    p.file(
        "a.ldx",
        "struct T begin
    x: I64;
end
struct W begin
    o: Option<T>;
end
enum Col begin
    A;
    B;
end
function IoError() -> I64 begin
    return 1;
end
function has(o: Option<T>) -> I64 begin
    return 2;
end
public function f() -> I64 begin
    let a = None;
    let b = Some(true);
    let cc = Ok(true);
    let d = Err(true);
    let __ldx_x = 3;
    let w: W = W(Some(T(4)));
    let col: Option<Col> = Some(Col::B);
    match col begin
        Some(v) => begin PAPAR v; end,
        None => begin PAPAR 9; end
    end
    PAPAR IoError();
    PAPAR has(w.o);
    return __ldx_x;
end
",
    );
    let root = p.file("main.ldx", "import a;\nPAPAR a.f();\n");
    p.runs(&root, &["1", "1", "2", "3"]);
}

#[test]
fn imported_module_without_io_still_rejects_a_bare_io_error_variant() {
    let p = Project::new("b1_io");
    p.file(
        "a.ldx",
        "public function f() -> I64 begin\n    let e = IoError::NotFound;\n    return 0;\nend\n",
    );
    let root = p.file("main.ldx", "import a;\nPAPAR 1;\n");
    let found = p.diagnostics(&root);
    assert!(
        found
            .iter()
            .any(|d| d.code == DiagnosticCode::UnknownEnumVariant),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

// PR 2b-ii: generics, built-in forms and I/O matches in imported modules.

const GENERICS: &str = "public enum Maybe<T> begin
    Just(T);
    Nothing;
end
public function pick<T>(x: T, y: T, first: Bool) -> T begin
    if first == true begin
        return x;
    end
    return y;
end
public function get(m: Maybe<I64>) -> I64 begin
    match m begin
        Maybe::Just(v) => begin return v; end,
        Maybe::Nothing => begin return 0; end
    end
end
public function own() -> I64 begin
    return get(Maybe::Just(pick(3, 4, false)));
end
";

#[test]
fn imported_generic_function_and_enum_run_like_one_file() {
    let main = "function main() -> I64 begin
    let m: @Maybe<I64> = @Maybe::Just(@pick(5, 6, true));
    match m begin
        @Maybe::Just(v) => begin PAPAR v; end,
        @Maybe::Nothing => begin PAPAR 0; end
    end
    let n: @Maybe<I64> = @Maybe::Nothing;
    PAPAR @get(n);
    PAPAR @own();
    return 0;
end
";
    matches_single_file(
        "b2_generic",
        GENERICS,
        &format!("import a;\n{}", main.replace('@', "a.")),
        &format!(
            "{}{}",
            GENERICS.replace("public ", ""),
            main.replace('@', "")
        ),
        &["5", "0", "4"],
    );
}

#[test]
fn generic_body_resolves_names_in_its_defining_module() {
    let module = "struct S begin
    v: I64;
end
function helper(x: I64) -> I64 begin
    return x + 100;
end
public function f<T>(x: T) -> I64 begin
    let s: S = S(helper(1));
    return s.v;
end
";
    let root = "import a;
struct S begin
    w: I64;
    u: I64;
end
function helper(x: I64) -> I64 begin
    return x + 200;
end
PAPAR a.f(true);
let s: S = S(helper(1), 2);
PAPAR s.w;
";
    let single = "struct ModS begin
    v: I64;
end
function ahelper(x: I64) -> I64 begin
    return x + 100;
end
function f<T>(x: T) -> I64 begin
    let s: ModS = ModS(ahelper(1));
    return s.v;
end
struct S begin
    w: I64;
    u: I64;
end
function helper(x: I64) -> I64 begin
    return x + 200;
end
PAPAR f(true);
let s: S = S(helper(1), 2);
PAPAR s.w;
";
    matches_single_file("b2_defining", module, root, single, &["101", "201"]);
}

#[test]
fn generic_body_cannot_reach_a_name_of_the_caller() {
    for (name, body) in [
        ("b2_leak_fn", "    return rootfn();\n"),
        ("b2_leak_type", "    let p: P = P(1);\n    return p.x;\n"),
    ] {
        let p = Project::new(name);
        p.file(
            "a.ldx",
            &format!("public function f<T>(x: T) -> I64 begin\n{body}end\n"),
        );
        let root = p.file(
            "main.ldx",
            "import a;\nstruct P begin\n    x: I64;\nend\n\
function rootfn() -> I64 begin\n    return 1;\nend\nPAPAR a.f(1);\n",
        );
        let found = p.diagnostics(&root);
        assert!(
            found
                .iter()
                .all(|d| d.code != DiagnosticCode::ParserUnsupportedFeature)
                && !found.is_empty(),
            "{name}: {:?}",
            found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn generic_instances_of_same_named_types_and_generics_stay_distinct() {
    let p = Project::new("b2_distinct");
    p.file(
        "a.ldx",
        "public struct Point begin\n    x: I64;\nend\n\
public enum Box<T> begin\n    Full(T);\n    Empty;\nend\n\
public function tag<T>(x: T) -> I64 begin\n    return 1;\nend\n",
    );
    p.file(
        "b.ldx",
        "public struct Point begin\n    x: I64;\n    y: I64;\nend\n\
public enum Box<T> begin\n    Empty;\n    Full(T);\nend\n\
public function tag<T>(x: T) -> I64 begin\n    return 2;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import a;\nimport b;\nfunction main() -> I64 begin\n\
    let x: a.Box<a.Point> = a.Box::Full(a.Point(3));\n\
    let y: a.Box<b.Point> = a.Box::Full(b.Point(4, 5));\n\
    let z: b.Box<a.Point> = b.Box::Full(a.Point(6));\n\
    match x begin\n        a.Box::Full(v) => begin PAPAR v.x; end,\n        a.Box::Empty => begin PAPAR 0; end\n    end\n\
    match y begin\n        a.Box::Full(v) => begin PAPAR v.y; end,\n        a.Box::Empty => begin PAPAR 0; end\n    end\n\
    match z begin\n        b.Box::Full(v) => begin PAPAR v.x; end,\n        b.Box::Empty => begin PAPAR 0; end\n    end\n\
    PAPAR a.tag(1);\n    PAPAR b.tag(1);\n    return 0;\nend\n",
    );
    p.runs(&root, &["3", "5", "6", "1", "2"]);
}

#[test]
fn private_generics_are_denied_with_private_item_access() {
    let p = Project::new("b2_private");
    p.file(
        "a.ldx",
        "enum H<T> begin\n    V(T);\nend\nfunction h<T>(x: T) -> T begin\n    return x;\nend\n",
    );
    let root = p.file("main.ldx", "import a;\nPAPAR a.h(1);\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::PrivateItemAccess,
        "Error: Function `a.h` is private (not declared `public`); it cannot be called from outside module `a`",
        "Ralat: Fungsi `a.h` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh dipanggil dari luar modul `a`",
    );
    let root = p.file("main.ldx", "import a;\nlet v: a.H<I64> = 1;\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::PrivateItemAccess,
        "Error: Type `a.H` is private (not declared `public`); it cannot be used from outside module `a`",
        "Ralat: Jenis `a.H` adalah persendirian (tidak diisytiharkan `public`); ia tidak boleh digunakan dari luar modul `a`",
    );
}

#[test]
fn private_type_in_public_generic_signature_is_rejected() {
    exposes(
        "b2_sig_fn",
        "g",
        "public function g<T>(h: Hidden, x: T) -> T begin\n    return x;\nend\n",
    );
    exposes(
        "b2_sig_enum",
        "E",
        "public enum E<T> begin\n    V(Hidden);\n    W(T);\nend\n",
    );
}

#[test]
fn generated_name_collision_between_generics_is_rejected() {
    let p = Project::new("b2_collide");
    std::fs::create_dir_all(p.dir.join("a")).expect("create a/");
    let generic = "public function f<T>(x: T) -> T begin\n    return x;\nend\n";
    p.file("a/b.ldx", generic);
    p.file("a_b.ldx", generic);
    let root = p.file("main.ldx", "import a.b;\nimport a_b;\nPAPAR 1;\n");
    expect_one(
        &p.diagnostics(&root),
        DiagnosticCode::DuplicateDefinition,
        "Error: `a.b.f` and `a_b.f` produce the same internal name; rename one of them",
        "Ralat: `a.b.f` dan `a_b.f` menghasilkan nama dalaman yang sama; namakan semula salah satu",
    );
}

const BUILTINS: &str = "public function show() -> I64 begin
    let s = Option::Some(5);
    match s begin
        Option::Some(v) => begin PAPAR v; end,
        Option::None => begin PAPAR 0; end
    end
    let n: Option<Bool> = Option::None;
    match n begin
        Option::Some(v) => begin PAPAR v; end,
        Option::None => begin PAPAR 9; end
    end
    match Option::Some(6) begin
        Option::Some(v) => begin PAPAR v; end,
        Option::None => begin PAPAR 0; end
    end
    let good: Result<I64, Bool> = Ok(7);
    match good begin
        Ok(v) => begin PAPAR v; end,
        Err(e) => begin PAPAR e; end
    end
    let bad: Result<I64, I64> = Err(8);
    match bad begin
        Ok(v) => begin PAPAR v; end,
        Err(e) => begin PAPAR e; end
    end
    return 0;
end
";

#[test]
fn builtin_forms_in_an_imported_module_run_like_one_file() {
    let call = "let z: I64 = @show();\n";
    matches_single_file(
        "b2_builtin",
        BUILTINS,
        &format!("import a;\n{}", call.replace('@', "a.")),
        &format!(
            "{}{}",
            BUILTINS.replace("public ", ""),
            call.replace('@', "")
        ),
        &["5", "9", "6", "7", "8"],
    );
}

const RESULTS: &str = "public function make(flag: Bool) -> Result<I64, I64> begin
    if flag == true begin
        return Result::Ok(5);
    end
    return Result::Err(3);
end
public function show(r: Result<I64, I64>) -> I64 begin
    match r begin
        Result::Ok(v) => begin PAPAR v; end,
        Result::Err(e) => begin PAPAR e; end
    end
    let u = Result::Ok(4);
    match u begin
        Result::Ok(v) => begin PAPAR v; end,
        Result::Err(e) => begin PAPAR e; end
    end
    match stdout_write(\"hey\") begin
        Result::Ok(v) => begin PAPAR v; end,
        Result::Err(e) => begin PAPAR 0; end
    end
    return 0;
end
";

#[test]
fn result_path_forms_run_in_module_and_root() {
    let main = "function main() -> I64 begin
    let a: I64 = @show(@make(true));
    let b: I64 = @show(Result::Err(6));
    match @make(false) begin
        Result::Ok(v) => begin PAPAR v; end,
        Result::Err(e) => begin PAPAR e; end
    end
    return 0;
end
";
    matches_single_file(
        "b2_result_path",
        RESULTS,
        &format!("import a;\n{}", main.replace('@', "a.")),
        &format!(
            "{}{}",
            RESULTS.replace("public ", ""),
            main.replace('@', "")
        ),
        &["5", "4", "hey3", "6", "4", "hey3", "3"],
    );
}

const WRITE: &str = "public function w() -> I64 begin
    match stdout_write(\"hey\") begin
        Ok(v) => begin PAPAR v; end,
        Err(e) => begin
            match e begin
                IoError::NotFound => begin PAPAR 1; end,
                _ => begin PAPAR 2; end
            end
        end
    end
    return 0;
end
";

#[test]
fn imported_io_intrinsic_match_runs_like_one_file() {
    let root_io = "match stdout_write(\"yo\") begin
    Ok(v) => begin PAPAR v; end,
    Err(e) => begin PAPAR 0; end
end
";
    let call = "let z: I64 = @w();\n";
    let quiet = "public function w() -> I64 begin\n    return 0;\nend\n";
    for (name, module, root_body, expected) in [
        ("b2_io_root", quiet, root_io, &["yo2"][..]),
        ("b2_io_both", WRITE, root_io, &["hey3", "yo2"][..]),
        ("b2_io_module", WRITE, "", &["hey3"][..]),
    ] {
        matches_single_file(
            name,
            module,
            &format!("import a;\n{}{root_body}", call.replace('@', "a.")),
            &format!(
                "{}{}{root_body}",
                module.replace("public ", ""),
                call.replace('@', "")
            ),
            expected,
        );
    }
}

#[test]
fn one_instance_is_shared_and_generic_bodies_keep_their_own_imports() {
    let p = Project::new("b2_chain");
    p.file("b.ldx", F);
    p.file(
        "a.ldx",
        "import b;\npublic function f<T>(x: T) -> T begin\n    PAPAR b.f();\n    return x;\nend\n",
    );
    p.file(
        "mid.ldx",
        "import a;\npublic function g() -> I64 begin\n    return a.f(1);\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import a;\nimport mid;\nPAPAR mid.g();\nPAPAR a.f(2);\n",
    );
    p.runs(&root, &["7", "1", "7", "2"]);
}

#[test]
fn imported_public_constants_are_module_qualified_and_same_named_root_constant_is_distinct() {
    let p = Project::new("consts");
    p.file(
        "geo.ldx",
        "public const N: I64 = 4;\npublic function get_n() -> I64 begin\n    return N;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import geo;\nconst N: I64 = 50;\nPAPAR geo.N;\nPAPAR N;\nPAPAR geo.get_n();\n",
    );
    assert_eq!(
        p.compile_and_run(&root)
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["4", "50", "4"]
    );
}

#[test]
fn imported_private_constant_is_not_accessible() {
    let p = Project::new("const_private");
    p.file("geo.ldx", "const N: I64 = 4;\n");
    let root = p.file("main.ldx", "import geo;\nPAPAR geo.N;\n");
    let found = p.diagnostics(&root);
    assert!(
        found
            .iter()
            .any(|d| d.code == DiagnosticCode::PrivateItemAccess),
        "{:?}",
        found.iter().map(|d| d.message_en()).collect::<Vec<_>>()
    );
}

#[test]
fn generic_module_body_uses_its_own_constant() {
    let p = Project::new("const_generic_body");
    p.file(
        "geo.ldx",
        "const N: I64 = 4;\npublic function f<T>(x: T) -> I64 begin\n    return N;\nend\n",
    );
    let root = p.file(
        "main.ldx",
        "import geo;\nconst N: I64 = 50;\nPAPAR geo.f(true);\n",
    );
    p.runs(&root, &["4"]);
}

#[test]
fn private_constant_is_usable_inside_its_defining_module() {
    let p = Project::new("const_private_body");
    p.file(
        "geo.ldx",
        "const N: I64 = 4;\npublic function f() -> I64 begin\n    return N;\nend\n",
    );
    let root = p.file("main.ldx", "import geo;\nPAPAR geo.f();\n");
    p.runs(&root, &["4"]);
}

#[test]
fn local_bindings_named_like_a_module_shadow_qualified_constants() {
    let p = Project::new("const_module_shadow");
    p.file("geo.ldx", "public const N: I64 = 4;\n");
    let root = p.file(
        "main.ldx",
        "import geo;\nstruct S1 begin\n    N: I64;\nend\nfunction take(geo: S1) -> I64 begin\n    return geo.N;\nend\nfunction matched() -> I64 begin\n    match Some(88) begin\n        Some(geo) => begin return geo; end,\n        None => begin return 0; end\n    end\nend\nfunction main() -> I64 begin\n    let geo: S1 = S1(88);\n    PAPAR geo.N;\n    PAPAR take(geo);\n    PAPAR matched();\n    return 0;\nend\n",
    );
    p.runs(&root, &["88", "88", "88"]);
}

#[test]
fn same_named_constants_in_root_and_two_modules_remain_distinct() {
    let p = Project::new("const_three_scopes");
    p.file("alpha.ldx", "public const N: I64 = 11;\n");
    p.file("beta.ldx", "public const N: I64 = 22;\n");
    let root = p.file(
        "main.ldx",
        "import alpha;\nimport beta;\nconst N: I64 = 33;\nPAPAR alpha.N;\nPAPAR beta.N;\nPAPAR N;\n",
    );
    p.runs(&root, &["11", "22", "33"]);
}
