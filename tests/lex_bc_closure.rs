//! LEX-BC closure (RFC section 9): one program with every P0 form has a Malay
//! twin with the same canonical HIR, and generic structs, fill, `replace`,
//! `swap` and views add no undefined symbol to a freestanding or WebAssembly build.

use logicodex::hir::{LoweringContext, SymbolTable};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::types::TypeRegistry;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

const ALL: &str = include_str!("lex_bc_closure/all.ldx");
const FREESTANDING: &str = include_str!("lex_bc_closure/freestanding.ldx");
const WASM: &str = include_str!("lex_bc_closure/wasm.ldx");

/// Every English spelling in the dictionary and its Malay spelling.
fn malay_words() -> HashMap<String, String> {
    let raw = std::fs::read_to_string("dict/core_map.json").expect("read dictionary");
    let dict: serde_json::Value = serde_json::from_str(&raw).expect("parse dictionary");
    let is_word = |text: &str| text.chars().all(|c| c.is_alphanumeric() || c == '_');
    let mut words = HashMap::new();
    for (group, english) in [("tokens", "expert"), ("identifiers", "canonical")] {
        for entry in dict[group].as_object().expect("group").values() {
            let malay = entry["primary_ms"].as_str().expect("primary_ms");
            let mut add = |text: &str| {
                if is_word(text) && is_word(malay) && text != malay {
                    words.insert(text.to_string(), malay.to_string());
                }
            };
            add(entry[english].as_str().expect("English spelling"));
            for alias in entry["aliases"].as_array().expect("aliases") {
                add(alias.as_str().expect("alias"));
            }
        }
    }
    words
}

/// The Malay twin: words outside text literals are translated.
fn malay(source: &str) -> String {
    let words = malay_words();
    let mut out = String::new();
    for (index, part) in source.split('"').enumerate() {
        if index > 0 {
            out.push('"');
        }
        if index % 2 == 1 {
            out.push_str(part);
            continue;
        }
        let mut word = String::new();
        for c in part.chars().chain(std::iter::once('\0')) {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
                continue;
            }
            out.push_str(words.get(&word).unwrap_or(&word));
            word.clear();
            if c != '\0' {
                out.push(c);
            }
        }
    }
    out
}

/// The canonical HIR without source positions, which differ between twins.
fn hir(source: &str) -> String {
    let lexicon = Lexicon::embedded().expect("embedded dictionary");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("lex");
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .expect("parse");
    let mut symbols = SymbolTable::default();
    let mut types = TypeRegistry::new();
    let mut lowering = LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let dump = format!("{:?}", lowering.lower_program(program).expect("lower"));
    let mut parts = dump.split("Span { ");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out.push_str(part.split_once('}').expect("end of a span").1);
    }
    out
}

/// Compiles for `target` and returns the LLVM IR; a native program is also run.
fn compile(name: &str, language: &str, source: &str, target: &str) -> (String, String) {
    let dir = std::env::temp_dir().join(format!(
        "ldx_closure_{name}_{language}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test folder");
    let file: PathBuf = dir.join("main.ldx");
    std::fs::write(&file, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_logicodex"))
        .env("LOGICODEX_LANG", language)
        .current_dir(&dir)
        .args(["compile", "main.ldx", "--target", target])
        .args(["--emit-ir", "-o", "program"])
        .output()
        .expect("run compiler");
    assert!(
        output.status.success(),
        "{name}/{language}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ir = std::fs::read_to_string(dir.join("program.ll")).expect("read IR");
    let mut printed = String::new();
    if target == "native" {
        let ran = Command::new(dir.join("program")).output().expect("run");
        assert_eq!(ran.status.code(), Some(0), "{name}/{language}");
        printed = String::from_utf8(ran.stdout).expect("UTF-8 output");
    }
    let _ = std::fs::remove_dir_all(&dir);
    (ir, printed)
}

/// The functions that the IR only declares, without LLVM intrinsics.
fn undefined(ir: &str) -> Vec<&str> {
    ir.lines()
        .filter(|line| line.starts_with("declare "))
        .filter_map(|line| line.split_once('@')?.1.split_once('('))
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with("llvm."))
        .collect()
}

#[test]
fn malay_twin_has_the_same_canonical_hir() {
    for source in [ALL, FREESTANDING, WASM] {
        let twin = malay(source);
        for word in ["FUNGSI", "MULA", "BENTUK", "ganti", "tukar", "PULANG"] {
            assert!(twin.contains(word), "{word} is missing in:\n{twin}");
        }
        assert!(!twin.contains("function") && !twin.contains("replace"));
        assert_eq!(hir(source), hir(&twin));
    }
}

#[test]
fn malay_twin_has_the_same_ir_and_output() {
    let (ir, printed) = compile("all", "en", ALL, "native");
    assert_eq!(printed, "2\n39\n28\n2\nab!\n42\n7\n400\n4\n");
    assert_eq!((ir, printed), compile("all", "ms", &malay(ALL), "native"));
}

#[test]
fn freestanding_and_wasm_get_no_new_undefined_symbol() {
    for (source, target) in [(FREESTANDING, "freestanding"), (WASM, "wasm")] {
        let (ir, _) = compile(target, "en", source, target);
        assert_eq!(undefined(&ir), ["logicodex_print_i64"], "{target}");
        assert_eq!(ir, compile(target, "ms", &malay(source), target).0);
    }
}
