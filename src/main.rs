// =========================================================================
// Project: Logicodex Language Engine (Phase 2 Deployment Integration)
// Version authority: Cargo.toml via CARGO_PKG_VERSION
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
mod ast;
mod codegen;
mod codegen_contract;
mod contract_metadata;
mod ffi;
mod hir;
mod layout;
mod lexer;
mod lod;
mod messages;
mod module_loader;
mod os;
mod parser;
#[allow(dead_code)]
mod semantic;
mod semantic_gate;
mod span;
mod types;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser as ClapParser, Subcommand};
use codegen::{CodegenOptions, MemoryIntegrityPlan, PhysicalMemoryAccessPlan};

use lexer::{Lexer, Lexicon};
use os::target::CompilationTarget;
use parser::{CompilerPipeline, Parser};
// Semantic lifecycle boundary:
// - HIR lowering + semantic_gate own canonical semantic validation.
// - semantic::Analyzer is retained as LegacyReferenceOnly.
// - selected semantic types remain imported by non-canonical subsystems.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const LOGICODEX_LOGO: &str = concat!(
    r#"=========================================================
  _                 _               _
 | |    ___   __ _ (_)  ___  ___   __| |  ___ __  __
 | |   / _ \ / _` || | / __|/ _ \ / _` | / _ \ \/ /
 | |__| (_) | (_| || || (__| (_) | (_| ||  __/ >  <
 |_____\___/ \__, ||_| \___|\___/ \__,_| \___|/_/\_\
             |___/
             [ LOGICODEX COMPILER v"#,
    env!("CARGO_PKG_VERSION"),
    r#" ]
             [ DETERMINISTIC SYSTEMS PLATFORM   ]
=========================================================
Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)"#,
);

const LOGICODEX_LONG_VERSION: &str = concat!(
    r#"=========================================================
  _                 _               _
 | |    ___   __ _ (_)  ___  ___   __| |  ___ __  __
 | |   / _ \ / _` || | / __|/ _ \ / _` | / _ \ \/ /
 | |__| (_) | (_| || || (__| (_) | (_| ||  __/ >  <
 |_____\___/ \__, ||_| \___|\___/ \__,_| \___|/_/\_\
             |___/
             [ LOGICODEX COMPILER v"#,
    env!("CARGO_PKG_VERSION"),
    r#" ]
             [ DETERMINISTIC SYSTEMS PLATFORM   ]
=========================================================
Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
logicodex "#,
    env!("CARGO_PKG_VERSION"),
    r#"
Security Roadmap: deterministic systems platform with capability fabric"#,
);

#[derive(Debug, ClapParser)]
#[command(
    name = "logicodex",
    version = env!("CARGO_PKG_VERSION"),
    long_version = LOGICODEX_LONG_VERSION,
    about = "Native compiler for the Logicodex programming language by Mohamad Supardi Abdul",
    before_help = LOGICODEX_LOGO
)]
struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "LANG",
        default_value = "both",
        value_parser = ["ms", "en", "both"],
        help = "Language of compiler diagnostics: ms, en or both (default: Malay then English)"
    )]
    lang: String,
    #[command(subcommand)]
    command: Option<Commands>,
}

/// Language selection for rendered diagnostics (DG-3). `both` is the default
/// Malay-then-English output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiagnosticLanguage {
    Ms,
    En,
    Both,
}

impl DiagnosticLanguage {
    fn parse(value: &str) -> Self {
        match value {
            "ms" => Self::Ms,
            "en" => Self::En,
            _ => Self::Both,
        }
    }

    /// Render one catalog message pair in the selected language.
    fn join(self, ms: String, en: String) -> String {
        match self {
            Self::Ms => ms,
            Self::En => en,
            Self::Both => format!("{ms} / {en}"),
        }
    }
}

static DIAGNOSTIC_LANGUAGE: std::sync::OnceLock<DiagnosticLanguage> = std::sync::OnceLock::new();

fn diagnostic_language() -> DiagnosticLanguage {
    DIAGNOSTIC_LANGUAGE
        .get()
        .copied()
        .unwrap_or(DiagnosticLanguage::Both)
}

/// Runtime profile selects which runtime ABI surface a program may use.
///
/// Honest status (Phase D):
///   bare    -> no runtime builtins beyond print (minimal/native identity)
///   std     -> print + sleep + yield (real syscall backends)  [DEFAULT]
///   safe    -> std + capability checks                        [runtime-pending]
///   actor   -> std + spawn/join/channel                       [runtime-pending: Phase B]
///   service -> std + local reactor/health/metrics             [runtime-pending]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    Bare,
    Std,
    Safe,
    Actor,
    Service,
}

impl Profile {
    fn parse(s: &str) -> Result<Self> {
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

    /// Profiles whose runtime is not yet implemented return the catalog key of
    /// their message. bare/std are fully real today; the rest are reserved with
    /// honest status.
    fn pending_message(self) -> Option<&'static str> {
        match self {
            // bare/std: real today. actor: real now too — the pthread runtime
            // (runtime_actor.c) provides spawn/join. safe/service remain pending.
            Profile::Bare | Profile::Std | Profile::Actor => None,
            Profile::Safe => Some("cli.profile_safe_not_implemented"),
            Profile::Service => Some("cli.profile_service_not_implemented"),
        }
    }
}

#[derive(Debug, Subcommand)]
enum Commands {
    #[command(about = "Print the official Logicodex terminal logo")]
    Logo,
    Compile {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(short, long, value_name = "OUTPUT")]
        output: Option<PathBuf>,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(long)]
        emit_ir: bool,
        #[arg(long, help = "Stop after generating the native object file")]
        object_only: bool,
        #[arg(
            short = 's',
            long,
            help = "Emit the planned runtime memory-integrity attestation notes for the current security roadmap"
        )]
        secure: bool,
        #[arg(long, default_value = "native", value_parser = ["native", "host", "freestanding", "wasm"], help = "Select target: native, freestanding, or wasm (WebAssembly)")]
        target: String,
        #[arg(
            long,
            default_value = "v1.30",
            help = "Compatibility selector: v1.30 (canonical name) or v1.21 (deprecated alias); both use the single HIR engine"
        )]
        pipeline: String,
        #[arg(
            long,
            default_value = "std",
            value_parser = ["bare", "std", "safe", "actor", "service"],
            help = "Runtime profile: bare, std (default), safe, actor, service"
        )]
        profile: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    Check {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(
            long,
            default_value = "v1.30",
            help = "Compatibility selector: v1.30 (canonical name) or v1.21 (deprecated alias); both use the single HIR engine"
        )]
        pipeline: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    #[command(about = "Build and run the native `test function` tests of a file (PR-23 TF-1)")]
    Test {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
        #[arg(long, default_value = "native", value_parser = ["native", "host", "freestanding", "wasm"], help = "Target; tests run natively on hosted Linux x86_64 only")]
        target: String,
        #[arg(
            long,
            value_delimiter = ',',
            value_name = "CAPABILITY",
            help = "Grants authorize I/O at compile time. They are not a runtime sandbox: a compiled program performs the I/O its source contains. Capabilities: console, storage.read, storage.write (comma separated)"
        )]
        grant: Vec<String>,
    },
    #[command(
        name = "v130-check",
        hide = true,
        about = "Run the compatibility subsystem self-check (legacy command name: v130-check)"
    )]
    V130Check {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
    },
    Tokens {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(long, help = "Override the embedded default dictionary")]
        dict: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report_failure(&error);
            // Same status the default `Result` return used for a failed compile.
            ExitCode::FAILURE
        }
    }
}

/// Catalog failures print as before (`Error: <chain>`); anything else is an
/// internal compiler error under the bilingual catalog header (A19-1 2.3).
fn report_failure(error: &anyhow::Error) {
    if messages::is_catalog_failure(error) {
        eprintln!("Error: {error:?}");
    } else {
        eprintln!("{}", messages::render_internal_error(error));
    }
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

fn run() -> Result<()> {
    let cli = Cli::parse();
    let _ = DIAGNOSTIC_LANGUAGE.set(DiagnosticLanguage::parse(&cli.lang));
    match cli.command {
        Some(Commands::Logo) => {
            println!("{LOGICODEX_LOGO}");
            Ok(())
        }
        Some(Commands::Compile {
            file,
            output,
            dict,
            emit_ir,
            object_only,
            secure,
            target,
            pipeline,
            profile,
            grant,
        }) => {
            let pipeline = pipeline
                .parse::<CompilerPipeline>()
                .map_err(|rendered| anyhow::Error::new(messages::RenderedDiagnostics(rendered)))?;
            let profile = Profile::parse(&profile)?;
            compile(
                &file,
                output,
                dict.as_deref(),
                emit_ir,
                object_only,
                secure,
                &target,
                pipeline,
                profile,
                &grant,
                None,
            )
        }
        Some(Commands::Check {
            file,
            dict,
            pipeline,
            grant,
        }) => {
            {
                let _ = pipeline;
                let _ = v130_validate_file(&file, dict.as_deref(), &grant)?;
            }
            println!("{}: semantic validation succeeded", file.display());
            Ok(())
        }
        Some(Commands::Test {
            file,
            dict,
            target,
            grant,
        }) => run_native_tests(&file, dict.as_deref(), &target, &grant),
        Some(Commands::V130Check { file, dict }) => v130_check(&file, dict.as_deref()),
        Some(Commands::Tokens { file, dict }) => print_tokens(&file, dict.as_deref()),
        None => {
            println!("{LOGICODEX_LOGO}\n");
            Cli::command().print_help()?;
            println!();
            Ok(())
        }
    }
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

fn compile(
    file: &Path,
    output: Option<PathBuf>,
    dict: Option<&Path>,
    emit_ir: bool,
    object_only: bool,
    secure: bool,
    target_name: &str,
    pipeline: CompilerPipeline,
    profile: Profile,
    grant: &[String],
    test_entry: Option<usize>,
) -> Result<()> {
    ensure_ldx_source(file)?;
    // Profiles whose runtime is not implemented yet fail early with an honest,
    // actionable message (consistent with the actor/channel compile guard).
    // bare/std proceed normally.
    if let Some(message) = profile.pending_message() {
        return Err(catalog_error(message, &[]));
    }
    let target = CompilationTarget::parse(target_name)?;
    let output_path = output.unwrap_or_else(|| default_output(file, object_only));
    let object_path = if object_only {
        output_path.clone()
    } else {
        output_path.with_extension("o")
    };

    // Compile through the HIR pipeline (CallableRegistry-backed).
    let artifact = match pipeline {
        CompilerPipeline::V130 => compile_v130_pipeline(
            file,
            dict,
            &object_path,
            emit_ir,
            target,
            profile,
            grant,
            test_entry,
        )?,
    };
    if let Some(ir_path) = artifact.ir_path.as_ref() {
        println!("LLVM IR written to {}", ir_path.display());
    }

    if object_only {
        println!("Object file written to {}", artifact.object_path.display());
        if secure {
            write_security_attestation_plan(&output_path)?;
        }
        if target.is_freestanding() {
            write_freestanding_plan(&output_path)?;
        }
        if target.is_wasm() {
            println!(
                "WASM module written to {} (use wasm-ld to link with WASI libc)",
                artifact.object_path.display()
            );
        }
        return Ok(());
    }

    if target.is_freestanding() {
        println!(
            "Freestanding object written to {}",
            artifact.object_path.display()
        );
        write_freestanding_plan(&output_path)?;
        if secure {
            write_security_attestation_plan(&output_path)?;
        }
        return Ok(());
    }

    // WASM target — emit .wasm via LLVM wasm32-unknown-unknown backend
    if target.is_wasm() {
        println!("WASM module written to {}", artifact.object_path.display());
        println!("  Triple: {}", target.llvm_triple()); // wasm32-unknown-unknown
        println!(
            "  Use: wasm-ld --no-entry -o output.wasm {} --export-all",
            artifact.object_path.display()
        );
        return Ok(());
    }

    let runtime_asm = output_path.with_extension("runtime.s");
    fs::write(&runtime_asm, os::runtime_assembly())
        .with_context(|| path_context("cli.write_runtime_assembly_failed", &runtime_asm))?;
    // Build the link spec from the runtime profile. bare/std need nothing extra.
    // actor needs the audited pthread runtime (runtime_actor.c) + -lpthread,
    // both Logicodex-decided (runtime_libs channel), never user-requested.
    let mut link_spec = LinkSpec::default();
    let mut _actor_rt_tmp: Option<PathBuf> = None;
    if profile == Profile::Actor {
        // runtime_actor.c is a fixed, audited artifact embedded in the compiler
        // binary (include_str!), written to a temp file next to the output so cc
        // can compile+link it. The user cannot substitute or inject this C.
        let rt_src = output_path.with_extension("runtime_actor.c");
        fs::write(&rt_src, include_str!("runtime/runtime_actor.c"))
            .with_context(|| path_context("cli.write_actor_runtime_failed", &rt_src))?;
        link_spec.extra_sources.push(rt_src.clone());
        link_spec.runtime_libs.push("pthread".to_string());
        _actor_rt_tmp = Some(rt_src);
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
    )?;
    // `logicodex test` reports per-test PASS/FAIL lines instead (A23-4).
    if test_entry.is_none() {
        println!("Native executable written to {}", output_path.display());
    }
    if secure {
        write_security_attestation_plan(&output_path)?;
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

fn recover_hir_lowering_spans(source: &str, diagnostics: &mut [span::Diagnostic]) {
    for diagnostic in diagnostics {
        if !is_unknown_span(diagnostic.primary_span) {
            continue;
        }

        let Some(needle) = diagnostic_needle(diagnostic) else {
            continue;
        };

        if let Some(span) = source_span_for_needle(source, &needle) {
            diagnostic.primary_span = span;
        }
    }
}

fn source_span_for_first_line_keyword(source: &str, keyword: &str) -> Option<span::Span> {
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with(keyword) {
            return source_span_for_needle(source, trimmed);
        }
    }
    None
}

fn semantic_type_mismatch_span(source: &str, diagnostic: &span::Diagnostic) -> Option<span::Span> {
    let msg = format!("{} {}", diagnostic.message_ms(), diagnostic.message_en()).to_lowercase();

    if msg.contains("return") {
        return source_span_for_first_line_keyword(source, "return")
            .or_else(|| source_span_for_first_line_keyword(source, "function"))
            .or_else(|| source_span_for_first_line_keyword(source, "let"));
    }

    if msg.contains("condition") || msg.contains("if condition") {
        return source_span_for_first_line_keyword(source, "if");
    }

    if msg.contains("index") {
        if let Some(start) = source.find('[') {
            if let Some(end_rel) = source[start..].find(']') {
                let needle = &source[start..start + end_rel + 1];
                return source_span_for_needle(source, needle);
            }
        }
    }

    if msg.contains("argument") || msg.contains("parameter") {
        if let Some(call_start) = source.rfind('(') {
            if let Some(call_end_rel) = source[call_start..].find(')') {
                let needle = &source[call_start..call_start + call_end_rel + 1];
                return source_span_for_needle(source, needle);
            }
        }
    }

    if msg.contains("assignment") || msg.contains("binding") || msg.contains("let") {
        if let Some(span) = source_span_for_first_line_keyword(source, "let") {
            return Some(span);
        }
        if let Some(eq) = source.find('=') {
            let after = source[eq + 1..]
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(';')
                .trim();
            if !after.is_empty() {
                return source_span_for_needle(source, after);
            }
        }
    }

    source_span_for_first_line_keyword(source, "return")
        .or_else(|| source_span_for_first_line_keyword(source, "let"))
        .or_else(|| source_span_for_first_line_keyword(source, "if"))
}

fn semantic_division_by_zero_span(source: &str) -> Option<span::Span> {
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.contains('/') && trimmed.contains('0') {
            return source_span_for_needle(source, trimmed);
        }
    }
    None
}

fn recover_semantic_diagnostic_spans(source: &str, diagnostics: &mut [span::Diagnostic]) {
    for diagnostic in diagnostics {
        if !is_unknown_span(diagnostic.primary_span) {
            continue;
        }

        if diagnostic.code == span::DiagnosticCode::TypeMismatch {
            if let Some(span) = semantic_type_mismatch_span(source, diagnostic) {
                diagnostic.primary_span = span;
            }
            continue;
        }

        if diagnostic.code == span::DiagnosticCode::DivisionByZero {
            if let Some(span) = semantic_division_by_zero_span(source) {
                diagnostic.primary_span = span;
            }
        }
    }
}

fn semantic_diagnostics_error(
    source: &str,
    mut diagnostics: Vec<span::Diagnostic>,
) -> anyhow::Error {
    recover_semantic_diagnostic_spans(source, &mut diagnostics);
    rendered_diagnostics(format_v130_diagnostics(&diagnostics))
}

fn hir_lowering_error(source: &str, mut diagnostics: Vec<span::Diagnostic>) -> anyhow::Error {
    recover_hir_lowering_spans(source, &mut diagnostics);
    // The English frame text is unchanged; the catalog adds the Malay half
    // (A19-2 1.2, pinned by `tests/nr2_m1_span_recovery_pin.rs`).
    anyhow::Error::new(
        messages::CatalogError::new("cli.hir_lowering_frame", &[])
            .with_detail(format_v130_diagnostics(&diagnostics)),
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
) -> Result<hir::LoweredModule> {
    // Fast path: no imports -> the single-file canonical lowering artifact.
    if module_loader::imports_of(&root_program).is_empty() {
        return lowering
            .lower_program_with_tests(root_program, selection)
            .map_err(|diags| hir_lowering_error(root_source, diags));
    }

    // Multi-module path. Parsing is injected into the loader as a closure so the
    // loader stays a pure graph/ordering unit; here it runs the canonical HIR
    // lexer+parser against the shared dictionary.
    let dict_owned = dict.map(Path::to_path_buf);
    let parse = move |source: &str, _path: &Path| -> std::result::Result<ast::Program, String> {
        let lexicon = load_lexicon(dict_owned.as_deref()).map_err(|e| format!("{e:#}"))?;
        let tokens = Lexer::new(source, &lexicon)
            .tokenize()
            .map_err(|e| format!("{e}"))?;
        let mut parser = Parser::new(tokens).with_pipeline(CompilerPipeline::V130);
        parser.parse().map_err(|e| format!("{e}"))
    };

    let graph = module_loader::load_graph(file, &parse)
        .map_err(|e| catalog_error("cli.module_loading_failed", &[("error", e.to_string())]))?;

    // The loader emits dependencies first and the root ("") last, which is the
    // exact lowering order we want.
    let mut merged: Vec<span::Spanned<hir::HirItem>> = Vec::new();
    let mut callable_signatures = std::collections::HashMap::new();
    let mut builtin_provenance = std::collections::HashMap::new();
    let mut tests = Vec::new();
    for module in graph.modules {
        let lowered = if module.name.is_empty() {
            // Root: keep the main-wrap so top-level statements run.
            lowering
                .lower_program_with_tests(module.program, selection)
                .map_err(|diags| hir_lowering_error(root_source, diags))?
        } else {
            // Imported module: function-only, mangled, no main-wrap.
            lowering
                .lower_module_program_with_metadata(&module.name, module.program)
                .map_err(|diags| {
                    catalog_error(
                        "cli.hir_lowering_failed",
                        &[("details", format!("{diags:?}"))],
                    )
                })?
        };
        merged.extend(lowered.module.items);
        // Only the root module's tests are executable (A23-2); the loader marks
        // the root with the empty module name.
        if module.name.is_empty() {
            tests = lowered.tests;
        }
        for (callable, signature) in lowered.callable_signatures {
            if let Some(previous) = callable_signatures.insert(callable, signature.clone()) {
                if previous != signature {
                    return Err(anyhow::anyhow!(
                        "HIR lowering failed: conflicting frozen callable metadata for {callable:?}"
                    ));
                }
            }
        }
        for (name, callable) in lowered.builtin_provenance {
            if let Some(previous) = builtin_provenance.insert(name.clone(), callable) {
                if previous != callable {
                    return Err(anyhow::anyhow!(
                        "HIR lowering failed: conflicting builtin provenance for `{name}`"
                    ));
                }
            }
        }
    }
    Ok(hir::LoweredModule {
        module: hir::HirModule { items: merged },
        callable_signatures,
        builtin_provenance,
        tests,
    })
}

fn compile_v130_pipeline(
    file: &Path,
    dict: Option<&Path>,
    object_path: &Path,
    emit_ir: bool,
    target: CompilationTarget,
    profile: Profile,
    grant: &[String],
    test_entry: Option<usize>,
) -> Result<codegen::CodegenArtifact> {
    // Step 1: Parse source to AST
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let tokens = Lexer::new(&source, &lexicon).tokenize()?;
    let mut parser = Parser::new(tokens).with_pipeline(CompilerPipeline::V130);
    let program = parser.parse()?;
    // HIR lowering + semantic_gate perform validation (the legacy Analyzer was retired).

    // Step 2: Set up TypeRegistry with Raylib struct types
    let mut types = types::TypeRegistry::new();
    let (raylib_type_ids, _raylib_struct_ids) = ffi::raylib::register_raylib_types(&mut types);

    // Step 3: Lower AST → HIR
    let mut symbols = hir::SymbolTable::default();
    let lowered = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let selection = test_entry.map_or(hir::TestSelection::All, hir::TestSelection::Entry);
        lower_with_modules(&mut lowering, file, dict, &source, program, selection)?
    };

    // PR-23 TF-1: a file with tests but no `main` is a test file, not a program.
    if test_entry.is_none() && !lowered.tests.is_empty() && !lowered_defines_main(&lowered.module) {
        return Err(catalog_error("cli.compile_test_only_file", &[]));
    }

    // Actor/channel runtime is reserved for Phase B (pthread-based). The HIR is
    // lowered and codegen can emit calls to logicodex_spawn/join/channel_*, but
    // those symbols have no runtime definition yet, so linking would fail with a
    // bare "undefined reference". Detect this here and stop with an honest,
    // actionable message instead. `check` does NOT run this — the program is
    // syntactically and semantically valid; only its runtime is missing.
    if profile != Profile::Actor {
        if let Some(op) = first_pending_actor_op(&lowered.module) {
            return Err(catalog_error(
                "cli.actor_runtime_unavailable",
                &[("op", op.to_string())],
            ));
        }
    }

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
    let mut semantic = semantic_gate::SemanticContext {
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
    };
    semantic
        .check_lowered_module(&lowered)
        .map_err(|diagnostics| semantic_diagnostics_error(&source, diagnostics))?;
    let codegen_policy = semantic.policy.clone();

    // Step 6: frozen HIR artifact → LLVM object with defensive revalidation
    codegen::compile_v130_lowered_with_gate(
        &lowered,
        object_path,
        &CodegenOptions {
            module_name: module_name(file),
            emit_ir,
            secure: false,
            target,
        },
        callables,
        semantic.types,
        codegen_policy,
        io_gate,
    )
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

fn write_security_attestation_plan(output_path: &Path) -> Result<()> {
    let mut plan_path = output_path.to_path_buf();
    plan_path.set_extension("security.md");

    // Compute a simple module integrity hash (placeholder for SHA-256)
    // In production, this would compute a cryptographic hash of the .text section
    let module_hash = compute_module_hash(output_path);

    let content = format!(
        "# Logicodex Runtime Memory Integrity Verification Plan\n\nTarget artifact: `{}`\nModule hash (placeholder): `{:x}`\n\nSecurity roadmap: current Cargo release authority and practical severity model.\n\nThe `--secure` compilation path computes a module integrity hash and records the security roadmap. Historical implementation note: basic hash folding remains a placeholder for SHA-256.\n\nMemory integrity plan: `{:?}`\n\n## Verification Steps\n1. Recompile with `--secure` flag\n2. Compare module hash against known-good value\n3. Hash mismatch → fail-stop (hosted: process termination, freestanding: halt)\n",
        output_path.display(),
        module_hash,
        MemoryIntegrityPlan::hardened_default()
    );
    fs::write(&plan_path, content)
        .with_context(|| path_context("cli.write_security_plan_failed", &plan_path))?;
    println!(
        "Security attestation plan written to {} (module hash: {:x})",
        plan_path.display(),
        module_hash
    );
    Ok(())
}

/// Compute a simple module integrity hash.
/// Placeholder — production would use SHA-256 over the .text section.
fn compute_module_hash(path: &Path) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    // In production: read the compiled binary and hash its contents
    hasher.finish()
}

fn write_freestanding_plan(output_path: &Path) -> Result<()> {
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
    println!(
        "Freestanding target plan written to {} (arch: {:?}, triple: {})",
        plan_path.display(),
        arch,
        target_triple
    );
    Ok(())
}

/// Auto-detect the host CPU architecture for freestanding target.
fn detect_host_arch() -> logicodex::os::target::TargetArch {
    use logicodex::os::target::TargetArch;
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

fn parse_and_analyze(
    file: &Path,
    dict: Option<&Path>,
    pipeline: CompilerPipeline,
) -> Result<ast::Program> {
    parse_and_analyze_for_target(file, dict, "native", false, pipeline)
}

/// Compile-time capability check using the tier2 Capability Fabric vocabulary.
/// Each `Service` `requires` clause must name a gate. A clearly malformed gate
/// (not `Domain.Operation`) is a hard error; a well-formed gate outside the
/// standard vocabulary is a warning (the vocabulary may not list it yet). This
/// keeps with the fabric's "zero runtime mediation" design: capabilities are
/// verified purely at compile time, with no runtime overhead.
fn validate_capabilities(program: &ast::Program) -> Result<()> {
    let known: std::collections::HashSet<(String, String)> =
        logicodex::tier2::gate::all_standard_domains()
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
                            messages::render_pair(
                                "cli.capability_not_standard",
                                &[
                                    ("service", name.to_string()),
                                    ("capability", req.to_string())
                                ]
                            )
                        );
                    }
                }
                Err(_) => errors.push(messages::render_pair(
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

/// Returns the lowered artifact so `logicodex test` can read its test metadata;
/// `check` ignores it.
fn v130_validate_file(
    file: &Path,
    dict: Option<&Path>,
    grant: &[String],
) -> Result<hir::LoweredModule> {
    // Full validation: parse -> lower (AST->HIR) -> semantic_gate.
    // This is `check`'s validation pass (the legacy Analyzer was retired).
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let tokens = Lexer::new(&source, &lexicon).tokenize()?;
    let mut parser = Parser::new(tokens).with_pipeline(CompilerPipeline::V130);
    let program = parser.parse()?;

    // Compile-time capability check (tier2 Capability Fabric vocabulary).
    validate_capabilities(&program)?;

    let mut types = types::TypeRegistry::new();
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
        lower_with_modules(
            &mut lowering,
            file,
            dict,
            &source,
            program,
            hir::TestSelection::All,
        )?
    };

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
    let io_gate = io_gate_for(file, CompilationTarget::Native, grant)?;
    let mut semantic = semantic_gate::SemanticContext {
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
    };
    semantic
        .check_lowered_module(&lowered)
        .map_err(|diagnostics| semantic_diagnostics_error(&source, diagnostics))?;
    Ok(lowered)
}

/// `logicodex test` (PR-23 TF-1, A23-1/A23-2): validate the file, then build and
/// run each root-module test as its own artifact and report PASS/FAIL per test.
/// Exits success only if every test passes. There is no `run` subcommand.
fn run_native_tests(
    file: &Path,
    dict: Option<&Path>,
    target_name: &str,
    grant: &[String],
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
    let tokens = Lexer::new(&source, &lexicon).tokenize()?;
    let program = Parser::new(tokens)
        .with_pipeline(CompilerPipeline::V130)
        .parse()?;
    for stmt in &program.statements {
        match stmt {
            ast::Stmt::Function { name, .. } if name == "main" => {
                return Err(catalog_error("cli.test_root_defines_main", &[]));
            }
            ast::Stmt::Function { .. }
            | ast::Stmt::GenericFunction { .. }
            | ast::Stmt::TestFunction { .. }
            | ast::Stmt::Use { .. }
            | ast::Stmt::StructDecl { .. }
            | ast::Stmt::EnumDecl { .. }
            | ast::Stmt::GenericEnumDecl { .. }
            | ast::Stmt::ExternBlock { .. } => {}
            _ => return Err(catalog_error("cli.test_top_level_statement", &[])),
        }
    }

    // Type-check every test (and everything they use) before running any.
    let lowered = v130_validate_file(file, dict, grant)?;
    let names: Vec<String> = lowered
        .tests
        .iter()
        .map(|record| record.source_name.clone())
        .collect();

    let scratch = std::env::temp_dir().join(format!("logicodex_test_{}", std::process::id()));
    fs::create_dir_all(&scratch)
        .with_context(|| path_context("cli.test_scratch_failed", &scratch))?;
    let outcome = run_test_entries(file, dict, grant, &names, &scratch);
    let _ = fs::remove_dir_all(&scratch);
    let failed = outcome?;
    println!(
        "{} tests: {} passed, {} failed",
        names.len(),
        names.len() - failed,
        failed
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
            "native",
            CompilerPipeline::V130,
            Profile::Std,
            grant,
            Some(index),
        )?;
        let status = std::process::Command::new(&exe)
            .status()
            .with_context(|| path_context("cli.test_run_failed", &exe))?;
        // Only failing to start the executable is an error. Any started
        // process that does not exit 0 (including a runtime failure such as 70
        // or a signal) is a failed test; the run continues with the next one.
        if status.code() == Some(0) {
            println!("PASS {name}");
        } else {
            failed += 1;
            println!("FAIL {name}");
            // Shell convention: a signal is reported as 128 plus its number.
            let reported = status
                .code()
                .or_else(|| {
                    std::os::unix::process::ExitStatusExt::signal(&status)
                        .map(|signal| 128 + signal)
                })
                .unwrap_or(-1);
            eprintln!(
                "{}",
                messages::render_pair(
                    "cli.test_unexpected_exit",
                    &[("name", name.clone()), ("status", reported.to_string())],
                )
            );
        }
    }
    Ok(failed)
}

fn v130_check(file: &Path, dict: Option<&Path>) -> Result<()> {
    parse_and_analyze(file, dict, CompilerPipeline::V130)?;
    run_v130_subsystem_self_check()?;
    println!(
        "{}: single-engine semantic validation and compatibility subsystem check succeeded",
        file.display()
    );
    Ok(())
}

fn run_v130_subsystem_self_check() -> Result<()> {
    let mut types = types::TypeRegistry::new();
    let ids = types.primitive_ids();
    let pointer_to_i64 = types.intern(types::TypeKind::Pointer {
        pointee: ids.i64_,
        mutability: types::Mutability::Immutable,
    });

    {
        let layout_engine = layout::LayoutEngine {
            types: &types,
            target: layout::TargetLayout::default(),
        };
        layout_engine
            .compute_struct_layout(layout::LayoutRequest {
                name: "V130Probe".to_string(),
                fields: vec![
                    layout::LayoutFieldRequest {
                        name: "tag".to_string(),
                        ty: ids.u8_,
                        span: span::Span::unknown(),
                    },
                    layout::LayoutFieldRequest {
                        name: "payload".to_string(),
                        ty: pointer_to_i64,
                        span: span::Span::unknown(),
                    },
                ],
                attributes: Vec::new(),
                span: span::Span::unknown(),
            })
            .map_err(|diagnostic| rendered_diagnostics(format_v130_diagnostic(&diagnostic)))?;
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
        .map_err(|diagnostics| rendered_diagnostics(format_v130_diagnostics(&diagnostics)))?;

    let mut semantic = semantic_gate::SemanticContext {
        types,
        symbols: hir::SymbolTable::default(),
        callables: ffi::CallableRegistry::default(),
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: ffi::SafetyContext::Safe,
        current_return_type: None,
        policy: ffi::CapabilityPolicy::with_runtime_builtins(),
        extern_symbols: std::collections::HashSet::new(),
        affine_states: Default::default(),
        io_gate: semantic_gate::IoGate::deny_all(),
    };
    semantic
        .check_lowered_module(&lowered)
        .map_err(|diagnostics| rendered_diagnostics(format_v130_diagnostics(&diagnostics)))?;

    Ok(())
}

fn format_v130_diagnostics(diagnostics: &[span::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(format_v130_diagnostic)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_v130_span(span: span::Span) -> String {
    format!(
        "file {}:{}:{}-{}:{}",
        span.file_id.0, span.start_line, span.start_col, span.end_line, span.end_col
    )
}

fn format_v130_diagnostic(diagnostic: &span::Diagnostic) -> String {
    let language = diagnostic_language();
    let mut rendered = format!(
        "code: {:?}\nspan: {}\n{}",
        diagnostic.code,
        format_v130_span(diagnostic.primary_span),
        language.join(diagnostic.message_ms(), diagnostic.message_en())
    );

    for note in &diagnostic.notes {
        let message = language.join(note.message_ms(), note.message_en());
        match note.span {
            Some(span) => {
                rendered.push_str(&format!("\nnote: {message} [{}]", format_v130_span(span)));
            }
            None => {
                rendered.push_str(&format!("\nnote: {message}"));
            }
        }
    }

    rendered
}

fn parse_and_analyze_for_target(
    file: &Path,
    dict: Option<&Path>,
    target_name: &str,
    secure: bool,
    pipeline: CompilerPipeline,
) -> Result<ast::Program> {
    ensure_ldx_source(file)?;
    let source =
        fs::read_to_string(file).with_context(|| path_context("cli.read_source_failed", file))?;
    let lexicon = load_lexicon(dict)?;
    let tokens = Lexer::new(&source, &lexicon).tokenize()?;
    let mut parser = Parser::new(tokens).with_pipeline(pipeline);
    let program = parser.parse()?;
    // HIR lowering + semantic_gate perform validation (legacy Analyzer retired).
    let _ = (target_name, secure);
    Ok(program)
}

fn print_tokens(file: &Path, dict: Option<&Path>) -> Result<()> {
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
    let status = cmd
        .status()
        .with_context(|| field_context("cli.linker_invoke_failed", "linker", &linker))?;
    if status.success() {
        Ok(())
    } else {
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
