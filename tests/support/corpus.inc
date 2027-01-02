//! Stage B PR-25 shared corpus (A25-1 Q25-3, A25-2): the B-Q1 corpus builder, the
//! production-CLI runner and the in-process lowering used to classify units by
//! their lowered content. Used by `b_q1_check_implies_compile` and
//! `no_unknown_after_gate` so both walk the same corpus.

use super::{
    affine_program, bool_program, main_wrap, property_cases, property_seed,
    scalar_boundary_program, text_sequence, Rng,
};
use logicodex::hir::{self, HirItem, LoweredModule};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TARGETS: [&str; 3] = ["native", "freestanding", "wasm"];

/// The 12 C0 corpus programs (Q25-2).
pub const C0_PATHS: [&str; 12] = [
    "examples/00_sanity.ldx",
    "examples/01a_variables.ldx",
    "examples/01b_arithmetic.ldx",
    "examples/01c_boolean.ldx",
    "examples/02a_if_then_else.ldx",
    "examples/02b_while_loop.ldx",
    "examples/02c_loop_break_continue.ldx",
    "examples/03a_functions.ldx",
    "examples/03b_recursion.ldx",
    "examples/04a_struct.ldx",
    "examples/04b_bitwise.ldx",
    "examples/05_comprehensive.ldx",
];

/// Source 7 (A26b4-2 Blocker 5): the accepted inline channel programs of the
/// B-Q1 `channel_operation_programs_hold_b_q1_on_inline_units` test, so
/// `no_unknown_after_gate` walks them too.
pub const INLINE_CHANNEL: [&str; 4] = [
    "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    ch.send(7);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    return 0;\nend\n",
    "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    ch.send(0);\n    ch.send(-5);\n    let a: I64 = ch.recv();\n    let b: I64 = ch.recv();\n    PAPAR a;\n    PAPAR b;\n    return 0;\nend\n",
    "function main() -> I64 begin\n    let ch: Channel<Sender, Receiver, I64> = Channel::baru(2);\n    ch.send(9223372036854775807);\n    ch.send(-9223372036854775807 - 1);\n    let a: I64 = ch.recv();\n    let b: I64 = ch.recv();\n    PAPAR a;\n    PAPAR b;\n    return 0;\nend\n",
    "function main() -> I64 begin\n    let ch = Channel::baru(1);\n    ch.send(3);\n    let got: I64 = ch.recv();\n    PAPAR got;\n    return 0;\nend\n",
];

/// Source 6 (Q25-11): inline Bool-returning and Bool-taking programs.
pub const INLINE_BOOL: [&str; 6] = [
    "function yes() -> Bool begin\n    return true;\nend\nfunction no() -> Bool begin\n    return false;\nend\nfunction gt(a: I64, b: I64) -> Bool begin\n    return a > b;\nend\nfunction main() -> I64 begin\n    let n: I64 = 0;\n    if yes() begin n = n + 1; end\n    if no() begin n = n + 10; end\n    if gt(5, 3) begin n = n + 20; end\n    return n;\nend\n",
    "function pick(b: Bool) -> I64 begin\n    if b begin\n        return 10;\n    end\n    return 3;\nend\nfunction main() -> I64 begin\n    let x: I64 = 4;\n    return pick(true) + pick(false) + pick(x > 2);\nend\n",
    "function flag(a: I64) -> Bool begin\n    return a > 1;\nend\nfunction main() -> I64 begin\n    let t: Bool = flag(5);\n    let f: Bool = flag(0);\n    let n: I64 = 0;\n    if t begin n = n + 5; end\n    if f begin n = n + 100; end\n    return n;\nend\n",
    "struct Flags begin\n    a: Bool;\n    n: U8;\n    b: Bool;\nend\nfunction main() -> I64 begin\n    let s: Flags = Flags(true, 7, false);\n    s.b = true;\n    let xs: [Bool; 2] = [s.a, s.b];\n    if xs[1] begin return 1; end\n    return 0;\nend\n",
    "function mk(n: I64) -> Option<Bool> begin\n    if n > 0 begin\n        return Some(n > 5);\n    end\n    return None;\nend\nfunction main() -> I64 begin\n    let r: I64 = 0;\n    let a: Option<Bool> = mk(9);\n    match a begin\n        Some(v) => begin if v begin r = r + 1; end end,\n        None => begin r = r + 100; end\n    end\n    return r;\nend\n",
    "function flip(INOUT b: Bool) begin\n    b = true;\nend\nfunction mkr(n: I64) -> Result<Bool, I64> begin\n    if n > 0 begin\n        return Ok(n > 5);\n    end\n    return Err(7);\nend\nfunction main() -> I64 begin\n    let t: Bool = false;\n    flip(t);\n    let a: Result<Bool, I64> = mkr(9);\n    match a begin\n        Ok(v) => begin if v begin t = true; end end,\n        Err(e) => begin t = false; end\n    end\n    if t begin return 42; end\n    return 1;\nend\n",
];

#[derive(Clone)]
pub struct Item {
    pub source: &'static str,
    pub label: String,
    pub path: PathBuf,
    pub target: &'static str,
    /// Generated sources are printed in full on a mismatch.
    pub text: Option<String>,
}

pub fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.map(|e| e.expect("entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "ldx") {
            out.push(path);
        }
    }
}

pub fn walked(dir: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(&root().join(dir), &mut out);
    out
}

pub fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Runs the production CLI; returns (success, stdout + stderr).
pub fn cli(args: &[&str], path: &Path, output: Option<&Path>) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logicodex"));
    command.env("LOGICODEX_STD", root().join("lib")).args(args);
    if let Some(output) = output {
        command.arg("-o").arg(output);
    }
    let out = command.arg(path).output().expect("run logicodex");
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("logicodex_pr25_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// Builds the A25-1 corpus (sources 1-6) under `work`, one `Item` per unit and
/// target. Source 5 runs on native plus one seeded other target.
pub fn build_corpus(work: &Path) -> (Vec<Item>, Vec<PathBuf>) {
    let (seed, cases) = (property_seed(), property_cases());
    let mut items: Vec<Item> = Vec::new();
    let mut add_all = |source: &'static str, paths: Vec<PathBuf>| {
        for path in paths {
            for target in TARGETS {
                items.push(Item {
                    source,
                    label: rel(&path),
                    path: path.clone(),
                    target,
                    text: None,
                });
            }
        }
    };

    let examples = walked("examples");
    add_all("1-examples", examples.clone());
    add_all("2-fixtures", walked("tests/fixtures"));
    add_all("3-regressions", walked("fuzz/regressions"));

    // Source 4: stdlib contract programs from the verifier (output only).
    let stdlib_dir = work.join("stdlib");
    let emitted = Command::new("python3")
        .args(["-B", "tools/verify_stdlib_contracts.py", "--emit-programs"])
        .arg(&stdlib_dir)
        .current_dir(root())
        .output()
        .expect("run verify_stdlib_contracts.py");
    assert!(
        emitted.status.success(),
        "verify_stdlib_contracts.py --emit-programs failed\n{}{}",
        String::from_utf8_lossy(&emitted.stdout),
        String::from_utf8_lossy(&emitted.stderr)
    );
    let mut stdlib = Vec::new();
    walk(&stdlib_dir, &mut stdlib);
    stdlib.sort();
    assert!(stdlib.len() >= 100, "stdlib programs: {}", stdlib.len());
    add_all("4-stdlib", stdlib);

    // Source 6: inline Bool set.
    let inline_dir = work.join("inline");
    fs::create_dir_all(&inline_dir).expect("inline dir");
    let mut inline = Vec::new();
    for (i, text) in INLINE_BOOL.iter().enumerate() {
        let path = inline_dir.join(format!("bool_{i:02}.ldx"));
        fs::write(&path, text).expect("write inline");
        inline.push(path);
    }
    add_all("6-inline-bool", inline);

    // Source 7: inline channel programs (A26b4-2 Blocker 5).
    let channel_dir = work.join("inline_channel");
    fs::create_dir_all(&channel_dir).expect("inline channel dir");
    let mut channel = Vec::new();
    for (i, text) in INLINE_CHANNEL.iter().enumerate() {
        let path = channel_dir.join(format!("channel_{i:02}.ldx"));
        fs::write(&path, text).expect("write inline channel");
        channel.push(path);
    }
    add_all("7-inline-channel", channel);

    // Source 5: generated programs.
    let gen_dir = work.join("generated");
    fs::create_dir_all(&gen_dir).expect("generated dir");
    for index in 0..cases {
        let mut rng = Rng::for_case(seed, index);
        let source = match index % 4 {
            0 => affine_program(&mut rng).source,
            1 => {
                let steps = rng.range(2, 6);
                let fail = rng.chance(1, 4);
                main_wrap(&text_sequence(&mut rng, 0, steps, fail).source)
            }
            2 => scalar_boundary_program(&mut rng),
            _ => bool_program(&mut rng),
        };
        let other = ["freestanding", "wasm"][rng.below(2)];
        let path = gen_dir.join(format!("case_{index:05}.ldx"));
        fs::write(&path, &source).expect("write generated");
        for target in ["native", other] {
            items.push(Item {
                source: "5-generated",
                label: format!("generated seed={seed} case={index}"),
                path: path.clone(),
                target,
                text: Some(source.clone()),
            });
        }
    }
    (items, examples)
}

// ---- in-process lowering (the CLI's own `lower_with_modules`) ----

pub struct Lowered {
    pub module: LoweredModule,
    pub types: TypeRegistry,
}

impl Lowered {
    /// The CLI's `lowered_defines_main`.
    pub fn defines_main(&self) -> bool {
        self.module
            .module
            .items
            .iter()
            .any(|item| matches!(&item.node, HirItem::Function(f) if f.name == "main"))
    }

    pub fn has_tests(&self) -> bool {
        !self.module.tests.is_empty()
    }
}

/// A25-3 unit class, computed from lowered content only (never path or name).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Program,
    TestFile,
    LibraryUnit,
}

impl Class {
    pub fn of(lowered: &Lowered) -> Class {
        match (lowered.defines_main(), lowered.has_tests()) {
            (true, _) => Class::Program,
            (false, true) => Class::TestFile,
            (false, false) => Class::LibraryUnit,
        }
    }
}

fn parse_source(source: &str) -> Result<logicodex::ast::Program, String> {
    let lexicon = Lexicon::embedded().map_err(|e| format!("{e}"))?;
    let tokens = Lexer::new(source, &lexicon)
        .tokenize()
        .map_err(|e| format!("{e}"))?;
    Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .map_err(|e| format!("{e}"))
}

/// Lex, parse and lower `file` exactly as `check`/`compile` do (single file, or
/// the multi-module path when the root imports).
pub fn lower_file(file: &Path) -> Result<Lowered, String> {
    let source = fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let program = parse_source(&source)?;
    let mut types = TypeRegistry::new();
    let (_ids, _structs) = logicodex::ffi::raylib::register_raylib_types(&mut types);
    let mut symbols = hir::SymbolTable::default();
    let module = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let diag = |d: Vec<_>| format!("lowering failed: {d:?}");
        if logicodex::module_loader::imports_of(&program).is_empty() {
            lowering
                .lower_program_with_tests(program, hir::TestSelection::All)
                .map_err(diag)?
        } else {
            let parse = |text: &str, _path: &Path| -> Result<logicodex::ast::Program, String> {
                parse_source(text)
            };
            let graph = logicodex::module_loader::load_graph(file, &parse)
                .map_err(|e| format!("module loading failed: {e}"))?;
            let mut merged = Vec::new();
            let mut callable_signatures = std::collections::HashMap::new();
            let mut builtin_provenance = std::collections::HashMap::new();
            let mut tests = Vec::new();
            for module in graph.modules {
                let lowered = if module.name.is_empty() {
                    lowering
                        .lower_program_with_tests(module.program, hir::TestSelection::All)
                        .map_err(diag)?
                } else {
                    lowering
                        .lower_module_program_with_metadata(&module.name, module.program)
                        .map_err(diag)?
                };
                merged.extend(lowered.module.items);
                if module.name.is_empty() {
                    tests = lowered.tests;
                }
                callable_signatures.extend(lowered.callable_signatures);
                builtin_provenance.extend(lowered.builtin_provenance);
            }
            LoweredModule {
                module: hir::HirModule { items: merged },
                callable_signatures,
                builtin_provenance,
                tests,
            }
        }
    };
    Ok(Lowered { module, types })
}

// ---- catalogued-key matching (structural, by catalog template) ----

struct Catalogs {
    en: serde_json::Value,
    ms: serde_json::Value,
}

fn catalogs() -> &'static Catalogs {
    static CATALOGS: std::sync::OnceLock<Catalogs> = std::sync::OnceLock::new();
    CATALOGS.get_or_init(|| {
        let read = |path: &str| -> serde_json::Value {
            serde_json::from_str(&fs::read_to_string(root().join(path)).expect("read catalog"))
                .expect("parse catalog")
        };
        Catalogs {
            en: read("dict/messages.json"),
            ms: read("dict/lang/ms.json"),
        }
    })
}

/// Whether `output` renders catalog key `key`: every literal segment of the
/// key's English or Malay template (split on `{param}` holes) appears in order.
/// Keys are matched through the catalog, never through hand-written prose.
pub fn renders_key(output: &str, key: &str) -> bool {
    let catalogs = catalogs();
    let templates = [
        catalogs.en["messages"][key]["en"]
            .as_str()
            .map(str::to_string),
        catalogs.ms["messages"][key].as_str().map(str::to_string),
    ];
    templates.into_iter().flatten().any(|template| {
        let mut at = 0;
        let mut any = false;
        for segment in template.split(['{', '}']).step_by(2) {
            if segment.is_empty() {
                continue;
            }
            match output[at..].find(segment) {
                Some(found) => {
                    at += found + segment.len();
                    any = true;
                }
                None => return false,
            }
        }
        any
    })
}

/// The complete failure classification of `output`: every catalog key it
/// renders plus every structural `code: <Diagnostic>` line, sorted. A failure is
/// "exactly K" only when this is `[K]`.
pub fn failure_classes(output: &str) -> Vec<String> {
    let mut classes: Vec<String> = catalogs().en["messages"]
        .as_object()
        .expect("messages object")
        .keys()
        .filter(|key| !is_short_label(key) && renders_key(output, key))
        .cloned()
        .collect();
    classes.extend(
        output
            .lines()
            .filter_map(|line| line.trim().strip_prefix("code:"))
            .map(|code| format!("code:{}", code.trim())),
    );
    classes.sort();
    classes.dedup();
    classes
}

/// Headings and the words of `--timings`, such as "Error" and "code". They are no
/// failure, and other messages contain them.
fn is_short_label(key: &str) -> bool {
    key.starts_with("cli.label_") || key.starts_with("cli.timing_")
}

/// Every class-U catalog key that is a message of its own.
pub fn class_u_keys() -> Vec<String> {
    catalogs().en["messages"]
        .as_object()
        .expect("messages object")
        .iter()
        .filter(|(key, v)| v["class"] == "U" && !is_short_label(key))
        .map(|(k, _)| k.clone())
        .collect()
}
