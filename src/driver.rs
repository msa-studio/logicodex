// =========================================================================
// Project: Logicodex Language Engine (Phase 2 Deployment Integration)
// Version authority: Cargo.toml via CARGO_PKG_VERSION
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
//! Compile driver coordinator: orchestrates parse, lowering, semantic gate, codegen and link for check, build and test commands. Owns profile and diagnostic policy.
use crate as logicodex;
use crate::{
    ast, codegen, ffi, hir, lexer, lod, messages, module_loader, os, parser, semantic_gate, span,
    types,
};

mod render;
mod report;
mod tool;

pub use render::DiagnosticLanguage;
pub use report::Output;
pub use tool::run_tool;

pub fn is_catalog_failure(error: &anyhow::Error) -> bool {
    messages::is_catalog_failure(error)
        || error.downcast_ref::<SourceDiagnostic>().is_some()
        || error.chain().any(|cause| {
            cause.is::<crate::lexer::LexError>() || cause.is::<crate::parser::ParseError>()
        })
}

use render::{format_diagnostic, format_diagnostics};
use report::Steps;

use anyhow::{Context, Result};

use std::cell::RefCell;
use std::collections::HashMap;

use codegen::{CodegenOptions, MemoryIntegrityPlan, PhysicalMemoryAccessPlan};

use lexer::{Lexer, Lexicon};

use os::target::CompilationTarget;

use parser::{CompilerPipeline, Parser};

/// A lexer, parser or loader diagnostic on its way to the front.
#[derive(Debug)]
pub(crate) struct SourceDiagnostic(span::Diagnostic, Vec<String>);

impl std::fmt::Display for SourceDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.template())
    }
}

impl std::error::Error for SourceDiagnostic {}

fn source_failure(diagnostic: span::Diagnostic, files: &[String]) -> anyhow::Error {
    anyhow::Error::new(SourceDiagnostic(diagnostic, files.to_vec()))
}

use crate::span::PartSpans;

fn parse_source(
    source: &str,
    lexicon: &Lexicon,
    file: span::FileId,
) -> std::result::Result<(ast::Program, PartSpans), span::Diagnostic> {
    let tokens = Lexer::new(source, lexicon)
        .tokenize()
        .map_err(|e| e.diagnostic(file))?;
    let mut parser = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .with_file(file);
    let program = parser.parse().map_err(|e| parser.diagnostic(&e))?;
    let mut positions = parser.take_part_spans();
    positions.alias_dotted(crate::module_loader::mangle_symbol);
    Ok((program, positions))
}

fn parse_root(file: &Path, source: &str, lexicon: &Lexicon) -> Result<(ast::Program, PartSpans)> {
    parse_source(source, lexicon, span::FileId(0))
        .map_err(|diagnostic| source_failure(diagnostic, &[root_name(file)]))
}

fn root_name(file: &Path) -> String {
    file.file_name()
        .map(Path::new)
        .map_or_else(String::new, shown)
}

/// How diagnostics name a module file: from the root file's folder, or from
/// the library folder that holds it.
fn source_name(root: &Path, path: &Path) -> String {
    std::iter::once(root.parent().unwrap_or(Path::new("")).to_path_buf())
        .chain(module_loader::library_roots())
        .find_map(|folder| path.strip_prefix(folder).ok())
        .map_or_else(|| root_name(path), shown)
}

// Semantic lifecycle boundary:
// - HIR lowering + semantic_gate own canonical semantic validation.
// - semantic::Analyzer is retained as LegacyReferenceOnly.
// - selected semantic types remain imported by non-canonical subsystems.
use std::fs;

use std::path::{Path, PathBuf};

use std::process::Command;

/// Runtime profile selects which runtime ABI surface a program may use.
///
/// Honest status (Phase D):
///   bare    -> no runtime builtins beyond print (minimal/native identity)
///   std     -> print + sleep + yield (real syscall backends)  [DEFAULT]
///   safe    -> std + capability checks                        [runtime-pending]
///   actor   -> std + spawn/join/channel                       [runtime-pending: Phase B]
///   service -> std + local reactor/health/metrics             [runtime-pending]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Bare,
    Std,
    Safe,
    Actor,
    Service,
}

impl Profile {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "bare" => Ok(Profile::Bare),
            "std" => Ok(Profile::Std),
            "safe" => Ok(Profile::Safe),
            "actor" => Ok(Profile::Actor),
            "service" => Ok(Profile::Service),
            other => Err(catalog_error(
                "cli.unknown_profile",
                &[("profile", other.to_string())],
            )),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Profile::Bare => "bare",
            Profile::Std => "std",
            Profile::Safe => "safe",
            Profile::Actor => "actor",
            Profile::Service => "service",
        }
    }

    /// Refuse a profile whose runtime is not implemented yet, before any file is
    /// read. `compile` and `check --profile` share this and `refuse_by_profile`.
    fn refuse_pending(self) -> Result<()> {
        match self {
            // bare/std: real today. actor: real now too — the pthread runtime
            // (runtime_actor.c) provides spawn/join. safe/service remain pending.
            Profile::Bare | Profile::Std | Profile::Actor => Ok(()),
            Profile::Safe => Err(catalog_error("cli.profile_safe_not_implemented", &[])),
            Profile::Service => Err(catalog_error("cli.profile_service_not_implemented", &[])),
        }
    }
}

/// A status line on stdout; `--quiet` leaves it out.
fn say(output: Output, key: &str, fields: &[(&str, String)]) {
    if !output.quiet {
        println!("{}", output.language.text(key, fields));
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// An error whose bilingual message comes from the NR-3 catalog.
fn catalog_error(id: &str, fields: &[(&str, String)]) -> anyhow::Error {
    anyhow::Error::new(messages::CatalogError::new(id, fields))
}

/// Context for a failed file operation, rendered from the catalog.
fn field_context(id: &str, field: &str, value: &str) -> messages::CatalogError {
    messages::CatalogError::new(id, &[(field, value.to_string())])
}

fn path_error(id: &str, path: &Path) -> anyhow::Error {
    anyhow::Error::new(path_context(id, path))
}

fn path_context(id: &str, path: &Path) -> messages::CatalogError {
    messages::CatalogError::new(id, &[("path", path.display().to_string())])
}

/// Grant names accepted after `--grant` (A17-1 2.3). Unknown names fail closed.
fn parse_grant_flags(grant: &[String]) -> Result<semantic_gate::IoGrants> {
    let mut grants = semantic_gate::IoGrants {
        storage_read: false,
        storage_write: false,
        console: false,
    };
    for name in grant {
        match name.trim() {
            "storage.read" => grants.storage_read = true,
            "storage.write" => grants.storage_write = true,
            "console" => grants.console = true,
            other => {
                return Err(catalog_error(
                    "cli.unknown_grant_capability",
                    &[("capability", other.to_string())],
                ))
            }
        }
    }
    Ok(grants)
}

/// A17-1 2.2: classify the target from an LLVM triple, never from host `cfg!`.
fn target_class_for_triple(
    target: CompilationTarget,
    native_triple: &str,
) -> semantic_gate::TargetClass {
    use semantic_gate::TargetClass;
    match target {
        CompilationTarget::Freestanding { .. } => TargetClass::Freestanding,
        CompilationTarget::Wasm => TargetClass::Wasm,
        CompilationTarget::Native => {
            let mut parts = native_triple.split('-');
            let arch = parts.next().unwrap_or("");
            if arch == "x86_64" && parts.any(|p| p == "linux") {
                TargetClass::HostedLinuxX86_64
            } else {
                TargetClass::HostedOther
            }
        }
    }
}

/// Build the I/O gate for one build: target class from the real LLVM default
/// triple, console granted on hosted Linux x86_64, storage grants from the
/// manifest and `--grant` (additive).
fn io_gate_for(
    file: &Path,
    target: CompilationTarget,
    grant: &[String],
) -> Result<semantic_gate::IoGate> {
    let mut grants = parse_grant_flags(grant)?;
    let (manifest_read, manifest_write) =
        lod::storage_grants_for_source(file).map_err(manifest_error)?;
    grants.storage_read |= manifest_read;
    grants.storage_write |= manifest_write;
    let triple = inkwell::targets::TargetMachine::get_default_triple();
    let triple = triple.as_str().to_string_lossy().into_owned();
    let target = target_class_for_triple(target, &triple);
    grants.console |= target == semantic_gate::TargetClass::HostedLinuxX86_64;
    Ok(semantic_gate::IoGate { target, grants })
}

/// Already-rendered catalog diagnostics, printed unchanged.
fn rendered_diagnostics(rendered: String) -> anyhow::Error {
    anyhow::Error::new(messages::RenderedDiagnostics(rendered))
}

fn manifest_error<E: std::fmt::Display>(error: E) -> anyhow::Error {
    catalog_error("cli.manifest_error", &[("error", error.to_string())])
}

pub fn compile(
    file: &Path,
    output: Option<PathBuf>,
    dict: Option<&Path>,
    emit_ir: bool,
    object_only: bool,
    no_optimize: bool,
    secure: bool,
    target_name: &str,
    profile: Profile,
    grant: &[String],
    test_entry: Option<usize>,
    report: Output,
) -> Result<()> {
    let target = CompilationTarget::parse(target_name)?;
    let mut steps = Steps::new(report.timings);
    let result = compile_steps(
        file,
        output,
        dict,
        emit_ir,
        object_only,
        no_optimize,
        secure,
        target,
        profile,
        grant,
        test_entry,
        report,
        &mut steps,
    );
    steps.print(target, Some(profile), report.language);
    result
}

fn compile_steps(
    file: &Path,
    output: Option<PathBuf>,
    dict: Option<&Path>,
    emit_ir: bool,
    object_only: bool,
    no_optimize: bool,
    secure: bool,
    target: CompilationTarget,
    profile: Profile,
    grant: &[String],
    test_entry: Option<usize>,
    report: Output,
    steps: &mut Steps,
) -> Result<()> {
    steps.start("cli.timing_front");
    ensure_ldx_source(file)?;
    profile.refuse_pending()?;
    let output_path = output.unwrap_or_else(|| default_output(file, object_only));
    let object_path = if object_only {
        output_path.clone()
    } else {
        output_path.with_extension("o")
    };

    refuse_source_output(&output_path)?;

    // Compile through the HIR pipeline (CallableRegistry-backed).
    let artifact = compile_pipeline(
        file,
        dict,
        &object_path,
        emit_ir,
        object_only,
        no_optimize,
        target,
        profile,
        grant,
        test_entry,
        report.language,
        steps,
    )?;
    if let Some(ir_path) = artifact.ir_path.as_ref() {
        say(report, "cli.llvm_ir_written", &[("path", shown(ir_path))]);
    }

    if object_only {
        say(
            report,
            "cli.object_written",
            &[("path", shown(&artifact.object_path))],
        );
        if secure {
            write_security_attestation_plan(&output_path, report)?;
        }
        if target.is_freestanding() {
            write_freestanding_plan(&output_path, report)?;
        }
        if target.is_wasm() {
            say(
                report,
                "cli.wasm_linkable_written",
                &[("path", shown(&artifact.object_path))],
            );
        }
        return Ok(());
    }

    if target.is_freestanding() {
        say(
            report,
            "cli.freestanding_object_written",
            &[("path", shown(&artifact.object_path))],
        );
        write_freestanding_plan(&output_path, report)?;
        if secure {
            write_security_attestation_plan(&output_path, report)?;
        }
        return Ok(());
    }

    // WASM target — emit .wasm via LLVM wasm32-unknown-unknown backend
    if target.is_wasm() {
        let path = [("path", shown(&artifact.object_path))];
        say(report, "cli.wasm_written", &path);
        let triple = [("triple", target.llvm_triple().to_string())]; // wasm32-unknown-unknown
        say(report, "cli.wasm_triple", &triple);
        say(report, "cli.wasm_usage", &path);
        return Ok(());
    }

    steps.start("cli.timing_link");
    // The runtime sources go to a private folder, never beside the user's files.
    let scratch = tool::Scratch::new()?;
    let runtime_asm = scratch.path().join("runtime.s");
    fs::write(&runtime_asm, os::runtime_assembly())
        .with_context(|| path_context("cli.write_runtime_assembly_failed", &runtime_asm))?;
    // Build the link spec from the runtime profile. bare/std need nothing extra.
    // actor needs the audited pthread runtime (runtime_actor.c) + -lpthread,
    // both Logicodex-decided (runtime_libs channel), never user-requested.
    let mut link_spec = LinkSpec::default();
    if profile == Profile::Actor {
        // runtime_actor.c is a fixed, audited artifact embedded in the compiler
        // binary (include_str!), written to the private folder so cc can
        // compile+link it. The user cannot substitute or inject this C.
        let rt_src = scratch.path().join("runtime_actor.c");
        fs::write(&rt_src, include_str!("runtime/runtime_actor.c"))
            .with_context(|| path_context("cli.write_actor_runtime_failed", &rt_src))?;
        link_spec.extra_sources.push(rt_src);
        link_spec.runtime_libs.push("pthread".to_string());
    }
    // lod Stage 0: pull external C libraries to link from logicodex.toml
    // ([dependencies.c.*].link). These go in the user_libs channel (explicit,
    // user-requested) -- never auto-linked. No manifest -> nothing added.
    if let Some((manifest, _)) = lod::Manifest::discover(file).map_err(manifest_error)? {
        link_spec.user_libs.extend(manifest.user_libs());
    }
    link_executable(
        &artifact.object_path,
        &runtime_asm,
        &output_path,
        &link_spec,
        false,
    )?;
    steps.end();
    // `logicodex test` reports per-test PASS/FAIL lines instead (A23-4).
    if test_entry.is_none() {
        say(
            report,
            "cli.executable_written",
            &[("path", shown(&output_path))],
        );
    }
    if secure {
        write_security_attestation_plan(&output_path, report)?;
    }
    Ok(())
}

/// Scan a lowered HIR module for actor/channel operations whose runtime is not
/// yet implemented (Phase B, pthread-based). Returns the first such operation's
/// human label, or None if the program uses no runtime-pending threading ops.
///
/// `yield` and `sleep` are intentionally NOT flagged: they have real syscall
/// backends in os::runtime_assembly() and are part of the std profile today.
fn first_pending_actor_op(module: &hir::HirModule) -> Option<&'static str> {
    fn scan_expr(e: &hir::HirExpr) -> Option<&'static str> {
        use hir::HirExprKind::*;
        match &e.kind {
            Spawn { args, .. } => {
                for a in args {
                    if let Some(op) = scan_expr(a) {
                        return Some(op);
                    }
                }
                Some("spawn")
            }
            Join { .. } => Some("join"),
            ChannelCreate { .. } => Some("channel create"),
            ChannelSend { .. } => Some("channel send"),
            ChannelRecv { .. } => Some("channel recv"),
            ChannelTrySend { .. } => Some("channel try_send"),
            ChannelTryRecv { .. } => Some("channel try_recv"),
            ChannelTimeoutRecv { .. } => Some("channel timeout_recv"),
            Binary { left, right, .. } => scan_expr(left).or_else(|| scan_expr(right)),
            Unary { expr, .. } | Field { base: expr, .. } | Cast { expr, .. } => scan_expr(expr),
            Call { args, .. } => args.iter().find_map(scan_expr),
            Sleep { duration_ms } => scan_expr(duration_ms),
            _ => None,
        }
    }
    fn scan_block(b: &hir::HirBlock) -> Option<&'static str> {
        for s in &b.statements {
            if let Some(op) = scan_stmt(&s.node) {
                return Some(op);
            }
        }
        None
    }
    fn scan_stmt(s: &hir::HirStmt) -> Option<&'static str> {
        use hir::HirStmt::*;
        match s {
            Let { value: Some(v), .. } => scan_expr(v),
            Let { value: None, .. } => None,
            Assign { target, value } => scan_expr(target).or_else(|| scan_expr(value)),
            If {
                condition,
                then_branch,
                else_branch,
                ..
            } => scan_expr(condition)
                .or_else(|| scan_block(then_branch))
                .or_else(|| else_branch.as_ref().and_then(scan_block)),
            While { condition, body } => scan_expr(condition).or_else(|| scan_block(body)),
            Loop { body } | UnsafeBlock(body) | HardwareZone(body) => scan_block(body),
            Expr(e) => scan_expr(e),
            Return(Some(e)) => scan_expr(e),
            Return(None) | Break { .. } | Continue { .. } | HardwareDecl { .. } => None,
            Match { arms, .. } => arms.iter().find_map(|arm| scan_block(&arm.body)),
        }
    }
    for item in &module.items {
        if let hir::HirItem::Function(f) = &item.node {
            if let Some(op) = scan_block(&f.body) {
                return Some(op);
            }
        }
    }
    None
}

fn is_unknown_span(span: span::Span) -> bool {
    span.file_id == span::FileId(0)
        && span.start_line == 0
        && span.start_col == 0
        && span.end_line == 0
        && span.end_col == 0
}

/// Source text a recoverable diagnostic names, read from its structured catalog
/// fields (DG-5), never from rendered prose. Absent for every other diagnostic.
fn diagnostic_needle(diagnostic: &span::Diagnostic) -> Option<String> {
    diagnostic.source_needle()
}

fn source_span_for_needle(source: &str, needle: &str) -> Option<span::Span> {
    if needle.is_empty() {
        return None;
    }

    let byte_index = source.find(needle)?;
    let before = &source[..byte_index];
    let line = before.chars().filter(|ch| *ch == '\n').count() as u32 + 1;

    let line_start = before.rfind('\n').map(|idx| idx + 1).unwrap_or(0);
    let col = source[line_start..byte_index].chars().count() as u32 + 1;
    let end_col = col + needle.chars().count() as u32;

    Some(span::Span::new(span::FileId(0), line, col, line, end_col))
}

/// The first place where `needle` stands as a whole word.
fn source_span_for_word(source: &str, needle: &str) -> Option<span::Span> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let (at, _) = source.match_indices(needle).find(|(at, _)| {
        !source[..*at].ends_with(part) && !source[at + needle.len()..].starts_with(part)
    })?;
    let line_start = source[..at].rfind('\n').map_or(0, |index| index + 1);
    let line = source[..at].matches('\n').count() as u32 + 1;
    let col = source[line_start..at].chars().count() as u32 + 1;
    let end = col + needle.chars().count() as u32;
    Some(span::Span::new(span::FileId(0), line, col, line, end))
}

fn recover_hir_lowering_spans(
    source: &str,
    file: span::FileId,
    module: &str,
    names: &hir::SourceNames,
    diagnostics: &mut [span::Diagnostic],
) {
    for diagnostic in diagnostics {
        if !is_unknown_span(diagnostic.primary_span) {
            continue;
        }

        let Some(needle) = diagnostic_needle(diagnostic) else {
            continue;
        };

        let found = source_span_for_needle(source, &needle).or_else(|| {
            // Lowering wrote a generated name: look for what the source says.
            source_span_for_word(source, &names.show(&needle))
                .or_else(|| source_span_for_word(source, &names.local(&needle, module)))
        });
        if let Some(span) = found {
            diagnostic.primary_span = span::Span {
                file_id: file,
                ..span
            };
        }
    }
}

/// Show generated module names as `module.item`. Display only: run it after
/// span recovery, which matches the names as lowering wrote them.
fn use_source_names(diagnostics: &mut [span::Diagnostic], names: &hir::SourceNames) {
    for diagnostic in diagnostics {
        diagnostic.map_fields(|value| names.show(value));
    }
}

fn semantic_diagnostics_error(
    mut diagnostics: Vec<span::Diagnostic>,
    names: &hir::SourceNames,
    files: &[String],
    language: DiagnosticLanguage,
) -> anyhow::Error {
    use_source_names(&mut diagnostics, names);
    rendered_diagnostics(format_diagnostics(&diagnostics, files, language))
}

fn hir_lowering_error(
    source: &str,
    file: span::FileId,
    module: &str,
    mut diagnostics: Vec<span::Diagnostic>,
    names: &hir::SourceNames,
    files: &[String],
    language: DiagnosticLanguage,
) -> anyhow::Error {
    recover_hir_lowering_spans(source, file, module, names, &mut diagnostics);
    use_source_names(&mut diagnostics, names);
    // The English frame text is unchanged; the catalog adds the Malay half
    // (A19-2 1.2, pinned by `tests/nr2_m1_span_recovery_pin.rs`).
    anyhow::Error::new(
        messages::CatalogError::new("cli.hir_lowering_frame", &[]).with_detail(format_diagnostics(
            &diagnostics,
            files,
            language,
        )),
    )
}

/// HIR compilation pipeline with CallableRegistry + Raylib FFI.
/// Lower a (possibly multi-module) program to a single merged `LoweredModule`
/// on one shared LoweringContext. If the root program has no `import`
/// statements this is exactly `lower_program_with_metadata(root)`. When imports
/// are present, the module loader resolves the graph (filesystem-relative,
/// dot = directory, cycles rejected), each imported module is lowered in
/// topological order (dependencies before dependents, so a module's mangled
/// symbols exist before a later module's qualified call resolves them) under
/// its own module name, the root is lowered last with its `main`-wrap, and all
/// items are concatenated in that order. One shared SymbolTable means
/// cross-module qualified calls resolve against the same id-space -- no
/// duplicate CallableIds. Every frozen callable snapshot is merged by exact
/// `CallableId`; an identity may repeat only with an identical signature.
fn lower_with_modules(
    lowering: &mut hir::LoweringContext,
    file: &Path,
    dict: Option<&Path>,
    root_source: &str,
    root_program: ast::Program,
    selection: hir::TestSelection,
    files: &mut Vec<String>,
    language: DiagnosticLanguage,
) -> Result<hir::LoweredModule> {
    // Fast path: no imports -> the single-file canonical lowering artifact.
    if module_loader::imports_of(&root_program).is_empty() {
        return lowering
            .lower_program_with_tests(root_program, selection)
            .map_err(|diags| {
                let names = lowering.symbols.source_names();
                hir_lowering_error(
                    root_source,
                    span::FileId(0),
                    "",
                    diags,
                    &names,
                    files,
                    language,
                )
            });
    }

    // Multi-module path. Parsing is injected into the loader as a closure so the
    // loader stays a pure graph/ordering unit; here it runs the canonical HIR
    // lexer+parser against the shared dictionary.
    let lexicon = load_lexicon(dict)?;
    // The loader carries only an opaque string; the diagnostic is kept here.
    let failed = RefCell::new(None);
    let names = RefCell::new(std::mem::take(files));
    let parts = RefCell::new(PartSpans::default());
    let ids = RefCell::new(HashMap::new());
    let parse = |source: &str, path: &Path| -> std::result::Result<ast::Program, String> {
        let id = if path == file {
            0
        } else {
            let mut names = names.borrow_mut();
            names.push(source_name(file, path));
            names.len() as u32 - 1
        };
        ids.borrow_mut().insert(path.to_path_buf(), id);
        match parse_source(source, &lexicon, span::FileId(id)) {
            Ok((program, spans)) => {
                parts.borrow_mut().extend(spans);
                Ok(program)
            }
            Err(diagnostic) => {
                let key = diagnostic.template().to_string();
                failed.replace(Some(diagnostic));
                Err(key)
            }
        }
    };

    let graph = module_loader::load_graph(file, &parse);
    *files = names.into_inner();
    let graph = graph.map_err(|error| match failed.take() {
        Some(diagnostic) => source_failure(diagnostic, files),
        None => module_loading_error(file, files, error, language),
    })?;
    lowering.symbols.part_spans.extend(parts.into_inner());
    let ids = ids.into_inner();
    let paths: HashMap<String, PathBuf> = graph
        .modules
        .iter()
        .map(|module| (module.name.clone(), module.path.clone()))
        .collect();

    lowering
        .lower_module_graph(graph, selection)
        .map_err(|error| match error {
            hir::GraphLoweringError::Diagnostics {
                module,
                diagnostics,
            } => {
                let names = lowering.symbols.source_names();
                // Positions are recovered from the text of the module that failed.
                let path = paths.get(&module).map_or(file, PathBuf::as_path);
                let id = ids.get(path).copied().unwrap_or(0);
                let source = if id == 0 {
                    Ok(root_source.to_string())
                } else {
                    fs::read_to_string(path)
                };
                match source {
                    Ok(source) => hir_lowering_error(
                        &source,
                        span::FileId(id),
                        &module,
                        diagnostics,
                        &names,
                        files,
                        language,
                    ),
                    Err(_) => catalog_error("cli.read_source_failed", &[("path", shown(path))]),
                }
            }
            hir::GraphLoweringError::Internal(message) => anyhow::anyhow!(message),
        })
}

fn import_span(import: &ast::Stmt) -> span::Span {
    match import {
        ast::Stmt::Use { span, .. } => *span,
        _ => span::Span::unknown(),
    }
}

fn module_loading_error(
    root: &Path,
    files: &[String],
    error: module_loader::LoadError,
    language: DiagnosticLanguage,
) -> anyhow::Error {
    use module_loader::LoadError;
    let diagnostic = |code, key, fields, span| {
        source_failure(
            span::Diagnostic::from_catalog(code, span::Severity::Error, key, fields, span),
            files,
        )
    };
    // The caller keeps a lexer or parser diagnostic; `Parse` here is any other failure.
    let failed = |key, path: PathBuf, message| {
        let cause = language.text(key, &[("path", shown(&path)), ("error", message)]);
        catalog_error("cli.module_loading_failed", &[("error", cause)])
    };
    match error {
        LoadError::Read(path, source) => failed("cli.module_read_failed", path, source),
        LoadError::Parse(path, message) => failed("cli.module_parse_failed", path, message),
        LoadError::ModuleNotFound {
            module,
            searched,
            import,
        } => diagnostic(
            span::DiagnosticCode::UnknownName,
            "cli.module_not_found",
            vec![("module", module), ("path", shown(&searched))],
            import_span(&import),
        ),
        LoadError::Cycle(chain, import) => {
            // The root module has an empty name; show its file.
            let root = root_name(root);
            let chain: Vec<String> = chain
                .into_iter()
                .map(|name| if name.is_empty() { root.clone() } else { name })
                .collect();
            diagnostic(
                span::DiagnosticCode::UnsupportedConstruct,
                "cli.import_cycle",
                vec![("chain", chain.join(" -> "))],
                import_span(&import),
            )
        }
    }
}

/// Lowering drops `service`, so its name is read before the AST is consumed.
fn service_name(program: &ast::Program) -> Option<String> {
    program.statements.iter().find_map(|stmt| match stmt {
        ast::Stmt::Service { name, .. } => Some(name.clone()),
        _ => None,
    })
}

/// Refuse a valid program that the runtime of `profile` cannot run.
fn refuse_by_profile(
    profile: Profile,
    module: &hir::HirModule,
    service: Option<String>,
) -> Result<()> {
    // The actor runtime is linked only for the profile `actor`. Without it, calls
    // to logicodex_spawn/join/channel_* would fail in the linker with a bare
    // "undefined reference", so stop here and name the profile.
    if profile != Profile::Actor {
        if let Some(op) = first_pending_actor_op(module) {
            return Err(catalog_error(
                "cli.actor_runtime_unavailable",
                &[("op", op.to_string())],
            ));
        }
    }
    // OD-LEX-HF3-FORMS-01 2.1: no service runtime in any output form.
    if let Some(service) = service {
        return Err(catalog_error(
            "cli.service_runtime_unavailable",
            &[("service", service)],
        ));
    }
    Ok(())
}

fn compile_pipeline(
    file: &Path,
    dict: Option<&Path>,
    object_path: &Path,
    emit_ir: bool,
    object_only: bool,
    no_optimize: bool,
    target: CompilationTarget,
    profile: Profile,
    grant: &[String],
    test_entry: Option<usize>,
    language: DiagnosticLanguage,
    steps: &mut Steps,
) -> Result<codegen::CodegenArtifact> {
    // Step 1: Parse source to AST
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let (program, part_spans) = parse_root(file, &source, &lexicon)?;
    let mut files = vec![root_name(file)];
    // HIR lowering + semantic_gate perform validation (the legacy Analyzer was retired).
    let service = service_name(&program);

    // Step 2: Set up TypeRegistry with Raylib struct types
    let mut types = types::TypeRegistry::new();
    let (raylib_type_ids, _raylib_struct_ids) = ffi::raylib::register_raylib_types(&mut types);

    // Step 3: Lower AST → HIR
    let mut symbols = hir::SymbolTable::default();
    symbols.part_spans = part_spans;
    let lowered = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let selection = test_entry.map_or(hir::TestSelection::All, hir::TestSelection::Entry);
        lower_with_modules(
            &mut lowering,
            file,
            dict,
            &source,
            program,
            selection,
            &mut files,
            language,
        )?
    };

    // PR-23 TF-1: a file with tests but no `main` is a test file, not a program.
    if test_entry.is_none() && !lowered.tests.is_empty() && !lowered_defines_main(&lowered.module) {
        return Err(catalog_error("cli.compile_test_only_file", &[]));
    }

    refuse_by_profile(profile, &lowered.module, service)?;

    // Step 4: Set up CallableRegistry with Raylib functions
    let mut callables = ffi::CallableRegistry::default();
    ffi::raylib::register_raylib_functions(&mut types, &mut callables, &raylib_type_ids);

    // WASM target — Raylib is native-desktop only, block all Raylib functions
    if target.is_wasm() {
        let raylib_names: Vec<String> = callables
            .signatures
            .iter()
            .filter(|sig| {
                (ffi::raylib::is_struct_constructor(&sig.name) || is_raylib_function(&sig.name))
                    && source_references_word(&source, &sig.name)
            })
            .map(|sig| sig.name.clone())
            .collect();
        if !raylib_names.is_empty() {
            return Err(catalog_error(
                "cli.wasm_raylib_unsupported",
                &[
                    ("count", raylib_names.len().to_string()),
                    ("names", raylib_names.join(", ")),
                ],
            ));
        }
        // Remove all Raylib functions from the callable registry
        callables
            .signatures
            .retain(|sig| !is_raylib_function(&sig.name));
    }

    // Step 5: Semantic check.
    // lod Stage 0: if a logicodex.toml sits next to the source, its [ffi].allow
    // and [dependencies.c.*].allow symbols are added to the capability policy so
    // declared externs can pass the FfiGatekeeper. No manifest -> default-deny
    // stays fully in force (the common case).
    let mut policy = ffi::CapabilityPolicy::with_runtime_builtins();
    if let Some((manifest, _)) = lod::Manifest::discover(file).map_err(manifest_error)? {
        for sym in manifest.allowed_symbols() {
            policy.allow_symbol(sym);
        }
    }
    let io_gate = io_gate_for(file, target, grant)?;
    let names = symbols.source_names();
    let validated = semantic_gate::SemanticContext::new(types, symbols, callables, policy, io_gate)
        .check_lowered_module_for_codegen(lowered)
        .map_err(|diagnostics| semantic_diagnostics_error(diagnostics, &names, &files, language))?;

    // F-ENTRY-001 (A28-2 §5, A25-4 finding): now that the unit is proven
    // otherwise semantically valid, a native build without `--object-only`
    // that would reach `link_executable` on a unit with no `main` and no
    // top-level statements used to fail at the linker with raw `ld` text.
    // `logicodex test` builds its own synthesized entry and is exempt
    // (test_entry.is_some()); `--object-only` and the freestanding/wasm
    // targets never link and are exempt too.
    if test_entry.is_none()
        && matches!(target, CompilationTarget::Native)
        && !object_only
        && !lowered_defines_main(&validated.lowered().module)
    {
        return Err(catalog_error("cli.compile_no_entry_point", &[]));
    }

    // Step 6: validated HIR artifact → LLVM object.
    steps.start("cli.timing_code");
    let artifact = codegen::compile_validated(
        validated,
        object_path,
        &CodegenOptions {
            module_name: module_name(file),
            emit_ir,
            secure: false,
            target,
            linked: matches!(target, CompilationTarget::Native) && !object_only,
            no_optimize,
            timed: steps.timed(),
        },
    )?;
    steps.end_code(artifact.passes);
    Ok(artifact)
}

/// Check if a function name is a Raylib function.
/// Used to filter out Raylib functions when targeting WASM.
/// True if `b` can appear inside an identifier.
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// True if `word` appears in `source` as a whole word (identifier-boundary
/// aware), i.e. the program actually references it. Used to detect real Raylib
/// usage rather than the unconditional extern declarations.
fn source_references_word(source: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let bytes = source.as_bytes();
    let mut search_from = 0usize;
    while let Some(rel) = source[search_from..].find(word) {
        let start = search_from + rel;
        let end = start + word.len();
        let before_ok = start == 0 || !is_ident_byte(bytes[start - 1]);
        let after_ok = end >= bytes.len() || !is_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        search_from = start + 1;
    }
    false
}

fn is_raylib_function(name: &str) -> bool {
    const RAYLIB_FUNCTIONS: &[&str] = &[
        "InitWindow",
        "CloseWindow",
        "WindowShouldClose",
        "SetTargetFPS",
        "GetFPS",
        "GetFrameTime",
        "GetTime",
        "GetScreenWidth",
        "GetScreenHeight",
        "BeginDrawing",
        "EndDrawing",
        "ClearBackground",
        "DrawText",
        "DrawRectangle",
        "DrawCircle",
        "DrawLine",
        "DrawRectangleLines",
        "DrawPixel",
        "LoadTexture",
        "DrawTexture",
        "UnloadTexture",
        "IsKeyDown",
        "IsKeyPressed",
        "GetKeyPressed",
        "IsMouseButtonPressed",
        "GetMouseX",
        "GetMouseY",
        "GetMousePosition",
    ];
    RAYLIB_FUNCTIONS.contains(&name)
}

fn write_security_attestation_plan(output_path: &Path, report: Output) -> Result<()> {
    let mut plan_path = output_path.to_path_buf();
    plan_path.set_extension("security.md");

    let content = format!(
        "# Logicodex Runtime Memory Integrity Plan\n\n\
         No integrity check is done. This file is a plan.\n\n\
         Target artifact: `{}`\n\n\
         Planned design: `{:?}`\n",
        output_path.display(),
        MemoryIntegrityPlan::hardened_default()
    );
    fs::write(&plan_path, content)
        .with_context(|| path_context("cli.write_security_plan_failed", &plan_path))?;
    say(
        report,
        "cli.security_plan_written",
        &[("path", shown(&plan_path))],
    );
    Ok(())
}

fn write_freestanding_plan(output_path: &Path, report: Output) -> Result<()> {
    let mut plan_path = output_path.to_path_buf();
    plan_path.set_extension("freestanding.md");
    let access_plan = PhysicalMemoryAccessPlan::freestanding_default();

    // Auto-detect host architecture for freestanding target
    let arch = detect_host_arch();
    let target_triple = arch.llvm_triple();
    let features = arch.llvm_features();
    let code_model = format!("{:?}", arch.code_model());

    let content = format!(
        "# Logicodex Freestanding Target Plan\n\n\
         Target artifact: `{}`\n\
         LLVM target triple: `{}`\n\
         Architecture: `{:?}`\n\
         LLVM features: `{}`\n\
         Code model: `{}`\n\n\
         The `--target freestanding` path emits a raw object for bootloader, \
         kernel, hypervisor, or firmware integration. The backend selects:\n\
         - Target triple: `{}`\n\
         - Relocation: static\n\
         - Code model: `{}`\n\
         - Entry symbol: `_start`\n\
         - Features: `{}`\n\
         - Startup: `_start` (stack init, BSS zero, data copy)\n\
         - Allocator: bump allocator\n\
         - Output: UART 0x3F8 + VGA 0xB8000\n\n\
         Physical memory access plan: `{:?}`\n\n\
         Raw pointer representation (`*int`) is reserved for memory-mapped I/O \
         (VGA `0xB8000`, UART `0x3F8`) under explicit backend safety gates.\n",
        output_path.display(),
        target_triple,
        arch,
        features,
        code_model,
        target_triple,
        code_model,
        features,
        access_plan
    );
    fs::write(&plan_path, content)
        .with_context(|| path_context("cli.write_freestanding_plan_failed", &plan_path))?;
    say(
        report,
        "cli.freestanding_plan_written",
        &[
            ("path", shown(&plan_path)),
            ("arch", format!("{arch:?}")),
            ("triple", target_triple.to_string()),
        ],
    );
    Ok(())
}

/// Auto-detect the host CPU architecture for freestanding target.
fn detect_host_arch() -> crate::os::target::TargetArch {
    use crate::os::target::TargetArch;
    if cfg!(target_arch = "x86_64") {
        TargetArch::X86_64
    } else if cfg!(target_arch = "aarch64") {
        TargetArch::Aarch64
    } else if cfg!(target_arch = "riscv64") {
        TargetArch::Riscv64
    } else {
        TargetArch::X86_64 // Default fallback
    }
}

fn parse_and_analyze(file: &Path, dict: Option<&Path>) -> Result<ast::Program> {
    parse_and_analyze_for_target(file, dict, "native", false)
}

/// Compile-time capability check using the tier2 Capability Fabric vocabulary.
/// Each `Service` `requires` clause must name a gate. A clearly malformed gate
/// (not `Domain.Operation`) is a hard error; a well-formed gate outside the
/// standard vocabulary is a warning (the vocabulary may not list it yet). This
/// keeps with the fabric's "zero runtime mediation" design: capabilities are
/// verified purely at compile time, with no runtime overhead.
fn validate_capabilities(program: &ast::Program, language: DiagnosticLanguage) -> Result<()> {
    let known: std::collections::HashSet<(String, String)> =
        crate::tier2::gate::all_standard_domains()
            .into_iter()
            .flat_map(|(_d, gates)| gates.into_iter().map(|g| (g.domain, g.operation)))
            .collect();
    let mut errors: Vec<String> = Vec::new();
    for stmt in &program.statements {
        if let ast::Stmt::Service {
            name,
            requires: Some(req),
            ..
        } = stmt
        {
            match logicodex::tier2::gate::GateRef::parse(req) {
                Ok(g) => {
                    if !known.contains(&(g.domain.clone(), g.operation.clone())) {
                        eprintln!(
                            "{}",
                            language.text(
                                "cli.capability_not_standard",
                                &[
                                    ("service", name.to_string()),
                                    ("capability", req.to_string())
                                ]
                            )
                        );
                    }
                }
                Err(_) => errors.push(language.text(
                    "cli.capability_malformed",
                    &[
                        ("service", name.to_string()),
                        ("capability", req.to_string()),
                    ],
                )),
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(catalog_error(
            "cli.capability_check_failed",
            &[(
                "errors",
                errors.join(
                    "
  ",
                ),
            )],
        ))
    }
}

fn lowered_defines_main(module: &hir::HirModule) -> bool {
    module
        .items
        .iter()
        .any(|item| matches!(&item.node, hir::HirItem::Function(f) if f.name == "main"))
}

/// Report one run of `validate_file` for `logicodex check`.
pub fn report_check(
    file: &Path,
    target: CompilationTarget,
    profile: Option<Profile>,
    report: Output,
    validate: impl FnOnce() -> Result<hir::LoweredModule>,
) -> Result<()> {
    let mut steps = Steps::new(report.timings);
    steps.start("cli.timing_front");
    let result = validate();
    if result.is_ok() {
        steps.end();
        say(report, "cli.check_succeeded", &[("path", shown(file))]);
    }
    steps.print(target, profile, report.language);
    result.map(|_| ())
}

/// Returns the lowered artifact so `logicodex test` can read its test metadata;
/// `check` ignores it.
/// With a profile it also refuses what `compile` refuses because of that profile.
pub fn validate_file(
    file: &Path,
    dict: Option<&Path>,
    target: CompilationTarget,
    grant: &[String],
    profile: Option<Profile>,
    language: DiagnosticLanguage,
) -> Result<hir::LoweredModule> {
    if let Some(profile) = profile {
        profile.refuse_pending()?;
    }
    // Full validation: parse -> lower (AST->HIR) -> semantic_gate.
    // This is `check`'s validation pass (the legacy Analyzer was retired).
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let (program, part_spans) = parse_root(file, &source, &lexicon)?;
    let mut files = vec![root_name(file)];

    // Compile-time capability check (tier2 Capability Fabric vocabulary).
    validate_capabilities(&program, language)?;
    let service = service_name(&program);

    let mut types = types::TypeRegistry::new();
    let (raylib_type_ids, _raylib_struct_ids) = ffi::raylib::register_raylib_types(&mut types);

    let mut symbols = hir::SymbolTable::default();
    symbols.part_spans = part_spans;
    let lowered = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        lower_with_modules(
            &mut lowering,
            file,
            dict,
            &source,
            program,
            hir::TestSelection::All,
            &mut files,
            language,
        )?
    };

    if let Some(profile) = profile {
        refuse_by_profile(profile, &lowered.module, service)?;
    }

    let mut callables = ffi::CallableRegistry::default();
    ffi::raylib::register_raylib_functions(&mut types, &mut callables, &raylib_type_ids);

    // lod Stage 0: `check` honours the same logicodex.toml allow-list as compile,
    // so a denied/allowed extern reports identically in both paths.
    let mut policy = ffi::CapabilityPolicy::with_runtime_builtins();
    if let Some((manifest, _)) = lod::Manifest::discover(file).map_err(manifest_error)? {
        for sym in manifest.allowed_symbols() {
            policy.allow_symbol(sym);
        }
    }
    let io_gate = io_gate_for(file, target, grant)?;
    let names = symbols.source_names();
    let mut semantic =
        semantic_gate::SemanticContext::new(types, symbols, callables.clone(), policy, io_gate);
    semantic
        .check_lowered_module(&lowered)
        .map_err(|diagnostics| semantic_diagnostics_error(diagnostics, &names, &files, language))?;
    Ok(lowered)
}

/// `logicodex test` (PR-23 TF-1, A23-1/A23-2): validate the file, then build and
/// run each root-module test as its own artifact and report PASS/FAIL per test.
/// Exits success only if every test passes. There is no `run` subcommand.
pub fn run_native_tests(
    file: &Path,
    dict: Option<&Path>,
    target_name: &str,
    grant: &[String],
    language: DiagnosticLanguage,
) -> Result<()> {
    ensure_ldx_source(file)?;
    let target = CompilationTarget::parse(target_name)?;
    let gate = io_gate_for(file, target, grant)?;
    if gate.target != semantic_gate::TargetClass::HostedLinuxX86_64 {
        return Err(catalog_error("cli.test_requires_hosted_linux", &[]));
    }

    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let (program, _) = parse_root(file, &source, &lexicon)?;
    for stmt in &program.statements {
        match stmt {
            ast::Stmt::Function { name, .. } if name == "main" => {
                return Err(catalog_error("cli.test_root_defines_main", &[]));
            }
            ast::Stmt::Function { .. }
            | ast::Stmt::GenericFunction { .. }
            | ast::Stmt::Const { .. }
            | ast::Stmt::TestFunction { .. }
            | ast::Stmt::Use { .. }
            | ast::Stmt::StructDecl { .. }
            | ast::Stmt::GenericStructDecl { .. }
            | ast::Stmt::EnumDecl { .. }
            | ast::Stmt::GenericEnumDecl { .. }
            | ast::Stmt::ExternBlock { .. } => {}
            _ => return Err(catalog_error("cli.test_top_level_statement", &[])),
        }
    }

    // Type-check every test (and everything they use) before running any.
    let lowered = validate_file(file, dict, target, grant, None, language)?;
    let names: Vec<String> = lowered
        .tests
        .iter()
        .map(|record| record.source_name.clone())
        .collect();

    let scratch = std::env::temp_dir().join(format!("logicodex_test_{}", std::process::id()));
    fs::create_dir_all(&scratch)
        .with_context(|| path_context("cli.test_scratch_failed", &scratch))?;
    let outcome = run_test_entries(file, dict, grant, &names, &scratch, language);
    let _ = fs::remove_dir_all(&scratch);
    let failed = outcome?;
    say(
        language.into(),
        "cli.test_summary",
        &[
            ("total", names.len().to_string()),
            ("passed", (names.len() - failed).to_string()),
            ("failed", failed.to_string()),
        ],
    );
    if failed == 0 {
        Ok(())
    } else {
        Err(catalog_error(
            "cli.test_failures",
            &[("failed", failed.to_string())],
        ))
    }
}

/// Build and run each test entry; returns the number of failed tests.
fn run_test_entries(
    file: &Path,
    dict: Option<&Path>,
    grant: &[String],
    names: &[String],
    scratch: &Path,
    language: DiagnosticLanguage,
) -> Result<usize> {
    let mut failed = 0;
    for (index, name) in names.iter().enumerate() {
        let exe = scratch.join(format!("test_{index}"));
        compile(
            file,
            Some(exe.clone()),
            dict,
            false,
            false,
            false,
            false,
            "native",
            Profile::Std,
            grant,
            Some(index),
            language.into(),
        )?;
        let status = std::process::Command::new(&exe)
            .status()
            .with_context(|| path_context("cli.test_run_failed", &exe))?;
        // Only failing to start the executable is an error. Any started
        // process that does not exit 0 (including a runtime failure such as 70
        // or a signal) is a failed test; the run continues with the next one.
        if status.code() == Some(0) {
            say(
                language.into(),
                "cli.test_passed",
                &[("name", name.clone())],
            );
        } else {
            failed += 1;
            say(
                language.into(),
                "cli.test_failed",
                &[("name", name.clone())],
            );
            let reported = exit_code(status).unwrap_or(-1);
            eprintln!(
                "{}",
                language.text(
                    "cli.test_unexpected_exit",
                    &[("name", name.clone()), ("status", reported.to_string())],
                )
            );
        }
    }
    Ok(failed)
}

/// The exit code of a program; a signal is 128 plus its number (shell convention).
fn exit_code(status: std::process::ExitStatus) -> Option<i32> {
    status.code().or_else(|| {
        std::os::unix::process::ExitStatusExt::signal(&status).map(|signal| 128 + signal)
    })
}

pub fn self_check(file: &Path, dict: Option<&Path>, language: DiagnosticLanguage) -> Result<()> {
    parse_and_analyze(file, dict)?;
    run_subsystem_self_check(language)?;
    say(
        language.into(),
        "cli.self_check_succeeded",
        &[("path", shown(file))],
    );
    Ok(())
}

fn run_subsystem_self_check(language: DiagnosticLanguage) -> Result<()> {
    let mut types = types::TypeRegistry::new();
    let ids = types.primitive_ids();
    let pointer_to_i64 = types.intern(types::TypeKind::Pointer {
        pointee: ids.i64_,
        mutability: types::Mutability::Immutable,
    });

    {
        let layout_engine = types::layout::LayoutEngine {
            types: &types,
            target: types::layout::TargetLayout::default(),
        };
        layout_engine
            .compute_struct_layout(types::layout::LayoutRequest {
                name: "SelfCheckProbe".to_string(),
                fields: vec![
                    types::layout::LayoutFieldRequest {
                        name: "tag".to_string(),
                        ty: ids.u8_,
                        span: span::Span::unknown(),
                    },
                    types::layout::LayoutFieldRequest {
                        name: "payload".to_string(),
                        ty: pointer_to_i64,
                        span: span::Span::unknown(),
                    },
                ],
                attributes: Vec::new(),
                span: span::Span::unknown(),
            })
            .map_err(|diagnostic| {
                rendered_diagnostics(format_diagnostic(&diagnostic, &[], language))
            })?;
    }

    let mut symbols = hir::SymbolTable::default();
    let module_ast = hir::ModuleAst {
        items: vec![span::Spanned {
            node: hir::ItemAst::Function(hir::FunctionAst {
                name: "main".to_string(),
                params: Vec::new(),
                return_type: Some(hir::TypeAst::Unit),
                body: hir::BlockAst {
                    statements: vec![span::Spanned {
                        node: hir::StmtAst::Loop {
                            body: hir::BlockAst {
                                statements: vec![span::Spanned {
                                    node: hir::StmtAst::Break,
                                    span: span::Span::unknown(),
                                }],
                            },
                        },
                        span: span::Span::unknown(),
                    }],
                },
                is_unsafe: false,
                is_public: false,
            }),
            span: span::Span::unknown(),
        }],
    };
    let mut types = types::TypeRegistry::new();
    let mut lowering = hir::LoweringContext {
        symbols: &mut symbols,
        types: &mut types,
        diagnostics: Vec::new(),
        current_module: String::new(),
        current_return_enum: None,
    };
    let lowered = lowering
        .lower_module_with_metadata(module_ast)
        .map_err(|diagnostics| {
            rendered_diagnostics(format_diagnostics(&diagnostics, &[], language))
        })?;

    let mut semantic = semantic_gate::SemanticContext::new(
        types,
        hir::SymbolTable::default(),
        ffi::CallableRegistry::default(),
        ffi::CapabilityPolicy::with_runtime_builtins(),
        semantic_gate::IoGate::deny_all(),
    );
    semantic
        .check_lowered_module(&lowered)
        .map_err(|diagnostics| {
            rendered_diagnostics(format_diagnostics(&diagnostics, &[], language))
        })?;

    Ok(())
}

fn parse_and_analyze_for_target(
    file: &Path,
    dict: Option<&Path>,
    target_name: &str,
    secure: bool,
) -> Result<ast::Program> {
    ensure_ldx_source(file)?;
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let (program, _) = parse_root(file, &source, &lexicon)?;
    // HIR lowering + semantic_gate perform validation (legacy Analyzer retired).
    let _ = (target_name, secure);
    Ok(program)
}

pub fn print_tokens(file: &Path, dict: Option<&Path>) -> Result<()> {
    ensure_ldx_source(file)?;
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    for token in Lexer::new(&source, &lexicon).tokenize()? {
        println!(
            "{:?}\t{}\t{}:{}",
            token.kind, token.lexeme, token.line, token.column
        );
    }
    Ok(())
}

/// Loads the `--dict` override when given, otherwise the embedded default.
fn load_lexicon(dict: Option<&Path>) -> Result<Lexicon> {
    match dict {
        Some(path) => Lexicon::from_path(path)
            .with_context(|| path_context("cli.load_dictionary_failed", path)),
        None => Ok(Lexicon::embedded()?),
    }
}

fn ensure_ldx_source(file: &Path) -> Result<()> {
    if file.extension().and_then(|e| e.to_str()) == Some("ldx") {
        Ok(())
    } else {
        Err(path_error("cli.source_extension_required", file))
    }
}

/// An output named `*.ldx`, also through a link, would replace a source file.
fn refuse_source_output(output: &Path) -> Result<()> {
    let target = output
        .canonicalize()
        .unwrap_or_else(|_| output.to_path_buf());
    if [output, &target]
        .iter()
        .any(|path| path.extension().is_some_and(|ext| ext == "ldx"))
    {
        return Err(path_error("cli.output_is_source", output));
    }
    Ok(())
}

fn default_output(file: &Path, object_only: bool) -> PathBuf {
    let mut path = file.with_extension(if object_only {
        "o"
    } else if cfg!(target_os = "windows") {
        "exe"
    } else {
        ""
    });
    if !object_only && !cfg!(target_os = "windows") {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("a.out");
        path.set_file_name(stem);
    }
    path
}

fn module_name(file: &Path) -> String {
    file.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("logicodex_module")
        .replace('-', "_")
}

/// Libraries to link into the final executable, kept in two deliberately
/// separate channels so the architecture stays honest about *who* requires a
/// library (see docs/runtime/LINKING.md):
///
///   * `runtime_libs` — libraries the runtime/profile itself requires. These are
///     Logicodex-decided, not user-requested: today only OS primitives such as
///     `pthread` (needed by the actor profile). A future Logicodex *core
///     library* would also be auto-added here. Auto-linking these never means
///     "Logicodex depends on a third-party C lib" — they are platform/core
///     building blocks, like the sleep/yield syscalls.
///
///   * `user_libs` — external C libraries the *user* explicitly opted into
///     (e.g. `sqlite3`, `ssl`, `raylib`). Never automatic, never mandatory.
///
/// `lib_paths` are extra `-L` search directories (applies to both channels).
#[derive(Debug, Default, Clone)]
struct LinkSpec {
    runtime_libs: Vec<String>,
    user_libs: Vec<String>,
    lib_paths: Vec<PathBuf>,
    /// Extra source/object files cc should compile+link alongside the program
    /// object and runtime assembly — e.g. the audited runtime_actor.c for the
    /// actor profile. These are Logicodex-owned artifacts, never user input.
    extra_sources: Vec<PathBuf>,
}

impl LinkSpec {
    /// True when no external libraries are requested at all — the common case
    /// today (bare/std programs link only object + runtime assembly).
    fn is_empty(&self) -> bool {
        self.runtime_libs.is_empty() && self.user_libs.is_empty()
    }
}

fn link_executable(
    object_path: &Path,
    runtime_asm: &Path,
    output_path: &Path,
    spec: &LinkSpec,
    quiet: bool,
) -> Result<()> {
    let linker = std::env::var("LOGICODEX_LINKER").unwrap_or_else(|_| "cc".to_string());
    let mut cmd = Command::new(&linker);
    cmd.arg(object_path)
        .arg(runtime_asm)
        .arg("-o")
        .arg(output_path);

    // Extra Logicodex-owned sources (e.g. runtime_actor.c) compiled+linked here.
    for src in &spec.extra_sources {
        cmd.arg(src);
    }
    // -L search paths first, then -l libraries. Both channels are linked the
    // same way at the cc level; the distinction is about provenance/intent, and
    // is preserved in the struct and surfaced in diagnostics/docs.
    for dir in &spec.lib_paths {
        cmd.arg("-L").arg(dir);
    }
    for lib in spec.runtime_libs.iter().chain(spec.user_libs.iter()) {
        cmd.arg(format!("-l{lib}"));
    }

    if std::env::var("LOGICODEX_VERBOSE_LINK").is_ok() {
        eprintln!(
            "[lx-link] {linker} {:?}",
            cmd.get_args().collect::<Vec<_>>()
        );
    }
    // `quiet` holds back the linker's own output unless the link fails.
    let run = if quiet {
        cmd.output()
            .map(|out| (out.status, [out.stdout, out.stderr].concat()))
    } else {
        cmd.status().map(|status| (status, Vec::new()))
    };
    let (status, held) =
        run.with_context(|| field_context("cli.linker_invoke_failed", "linker", &linker))?;
    if status.success() {
        Ok(())
    } else {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), &held);
        Err(catalog_error(
            "cli.linker_failed",
            &[
                ("linker", linker.to_string()),
                ("status", status.to_string()),
            ],
        ))
    }
}

#[cfg(test)]
mod io_gate_tests {
    use super::*;
    use semantic_gate::TargetClass;

    #[test]
    fn target_class_maps_real_triples() {
        let native = CompilationTarget::Native;
        for (triple, class) in [
            ("x86_64-unknown-linux-gnu", TargetClass::HostedLinuxX86_64),
            ("x86_64-pc-linux-musl", TargetClass::HostedLinuxX86_64),
            ("aarch64-unknown-linux-gnu", TargetClass::HostedOther),
            ("x86_64-apple-darwin", TargetClass::HostedOther),
            ("x86_64-pc-windows-msvc", TargetClass::HostedOther),
        ] {
            assert_eq!(target_class_for_triple(native, triple), class, "{triple}");
        }
    }

    #[test]
    fn target_class_for_non_native_targets_ignores_the_triple() {
        assert_eq!(
            target_class_for_triple(CompilationTarget::Wasm, "x86_64-unknown-linux-gnu"),
            TargetClass::Wasm
        );
        let freestanding = CompilationTarget::parse("freestanding").expect("freestanding");
        assert_eq!(
            target_class_for_triple(freestanding, "x86_64-unknown-linux-gnu"),
            TargetClass::Freestanding
        );
    }

    #[test]
    fn grant_flags_accept_known_names_and_reject_unknown() {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let g = parse_grant_flags(&names(&["storage.read", "storage.write"])).unwrap();
        assert!(g.storage_read && g.storage_write && !g.console);
        assert!(parse_grant_flags(&names(&["console"])).unwrap().console);
        assert!(parse_grant_flags(&[]).unwrap() == parse_grant_flags(&[]).unwrap());
        let err = parse_grant_flags(&names(&["unknown.cap"])).unwrap_err();
        assert!(err.to_string().contains("unknown.cap"));
    }
}
