//! LEX-BC P0-2 PR 2a, slice 1 (`OD-LEX-BC-P02-01` sections 4 and 6,
//! `OD-LEX-BC-P02-02` section 6): direct imports for functions, the
//! `PrivateItemAccess` code, and generated-name collisions for functions.
//! Negative cases check code and both message languages through
//! `lower_module_graph`; positive cases compile and run through the binary.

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
            .arg("compile")
            .arg(root)
            .output()
            .expect("spawn compile");
        assert!(
            compile.status.success(),
            "compile failed:\n{}",
            String::from_utf8_lossy(&compile.stderr)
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
