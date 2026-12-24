//! Shared fuzz pipeline: one function per front-end stage, each reusing the
//! previous one. Uses only `logicodex::...` and `std` (no `libfuzzer-sys`) so
//! `tests/fuzz_pipeline_parity.rs` can include this exact file.
//!
//! Mirrors `validate_file` in `src/main.rs`. It intentionally differs from
//! `logicodex check` in four ways (D24-5.3):
//!   1. no module loading (no filesystem access from fuzz input);
//!   2. no `validate_capabilities` (CLI-level, AST-only);
//!   3. no manifest discovery;
//!   4. the default `IoGate` (no `--grant`): hosted Linux x86_64, console only.
//!
//! MOD-BC input: this duplicated composition is to be replaced by the single
//! library entry point (`ValidatedHir`) when MOD-BC lands. Do not fix it here.
//!
//! Errors are not findings; only panics, aborts, stack overflow, timeouts and
//! OOM are. Each stage therefore returns a plain `Result<_, String>`.

use logicodex::ffi::{self, CapabilityPolicy};
use logicodex::hir::{self, LoweredModule, TestSelection};
use logicodex::lexer::{Lexer, Lexicon, Token};
use logicodex::module_loader;
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{IoGate, IoGrants, SemanticContext, TargetClass};
use logicodex::types::TypeRegistry;

/// A lowered module plus the registries `check` needs to continue.
pub struct Lowered {
    lowered: LoweredModule,
    types: TypeRegistry,
    symbols: hir::SymbolTable,
    raylib_type_ids: ffi::raylib::RaylibTypeIds,
}

/// Lex with the embedded default lexicon (same as `load_lexicon(None)`).
pub fn lex(src: &str) -> Result<Vec<Token>, String> {
    let lexicon = Lexicon::embedded().map_err(|e| format!("{e:?}"))?;
    Lexer::new(src, &lexicon)
        .tokenize()
        .map_err(|e| format!("{e:?}"))
}

/// Lex, then parse with the HIR pipeline.
pub fn parse(src: &str) -> Result<logicodex::ast::Program, String> {
    let tokens = lex(src)?;
    Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .map_err(|e| format!("{e:?}"))
}

/// Parse, then lower. Programs with imports return early (`Ok(None)`).
pub fn lower(src: &str) -> Result<Option<Lowered>, String> {
    let program = parse(src)?;
    if !module_loader::imports_of(&program).is_empty() {
        return Ok(None);
    }
    let mut types = TypeRegistry::new();
    let (raylib_type_ids, _raylib_struct_ids) = ffi::raylib::register_raylib_types(&mut types);
    let mut symbols = hir::SymbolTable::default();
    let lowered = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        lowering
            .lower_program_with_tests(program, TestSelection::All)
            .map_err(|d| format!("{d:?}"))?
    };
    Ok(Some(Lowered {
        lowered,
        types,
        symbols,
        raylib_type_ids,
    }))
}

/// Lower, then run the semantic gate with the default native `IoGate`.
pub fn check(src: &str) -> Result<(), String> {
    let Some(Lowered {
        lowered,
        mut types,
        symbols,
        raylib_type_ids,
    }) = lower(src)?
    else {
        return Ok(());
    };
    let mut callables = ffi::CallableRegistry::default();
    ffi::raylib::register_raylib_functions(&mut types, &mut callables, &raylib_type_ids);
    let policy = CapabilityPolicy::with_runtime_builtins();
    let io_gate = IoGate {
        target: TargetClass::HostedLinuxX86_64,
        grants: IoGrants {
            storage_read: false,
            storage_write: false,
            console: true,
        },
    };
    let mut semantic = SemanticContext {
        types,
        symbols,
        callables: callables.clone(),
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: ffi::SafetyContext::Safe,
        current_return_type: None,
        policy,
        extern_symbols: std::collections::HashSet::new(),
        affine_states: Default::default(),
        io_gate,
        constant_values: Default::default(),
        constant_types: Default::default(),
    };
    semantic
        .check_lowered_module(&lowered)
        .map_err(|d| format!("{d:?}"))
}
