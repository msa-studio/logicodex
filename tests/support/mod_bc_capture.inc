//! MOD-01 capture primitives (test-only). Included as a module of
//! `tests/mod_bc_equivalence.rs`; adds no production API.

use super::sha256;
use logicodex::hir::{self, LoweredModule};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::{CompilerPipeline, Parser};
use logicodex::semantic_gate::{self, IoGate, IoGrants, TargetClass};
use logicodex::span::{Diagnostic, FileId};
use logicodex::types::TypeRegistry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const SCHEMA: &str = "mod-bc-record-v1";
pub const NORMALIZATION: &str = "N1";
pub const INLINE_LIMIT: usize = 2048;
pub const NA_CODES: [&str; 5] = [
    "NA-MODULE-LOADER",
    "NA-NO-MAIN",
    "NA-TARGET-UNSUPPORTED",
    "NA-NM-NONFREESTANDING",
    "NA-DIAGNOSTIC_ONLY",
];
pub const LANES: [&str; 9] = [
    "tokens",
    "ast",
    "hir",
    "gate_check",
    "check",
    "ir",
    "run",
    "nm",
    "help",
];
pub const PERF_UNITS: [&str; 11] = [
    "examples/00_sanity.ldx",
    "examples/01b_arithmetic.ldx",
    "examples/02a_if_then_else.ldx",
    "examples/03a_functions.ldx",
    "examples/04a_struct.ldx",
    "examples/05_comprehensive.ldx",
    "examples/freestanding/minimal.ldx",
    "tests/fixtures/stage_b_integration/p02_text_fixed_arrays_struct_copy.ldx",
    "tests/fixtures/stage_b_integration/p10_freestanding_option_numeric.ldx",
    "tests/fixtures/v2/control_flow.ldx",
    "tests/fixtures/v2/functions.ldx",
];

// ------------------------------------------------------------------ types
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Payload {
    pub len: usize,
    pub sha256: String,
    pub inline: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DiagRec {
    pub result_class: String,
    pub code: String,
    pub severity: Option<String>,
    pub occurrence: u32,
    pub path: String,
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub message_ms: Option<String>,
    pub message_en: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Record {
    pub schema: String,
    pub lane: String,
    pub path: String,
    pub command_variant: String,
    pub language: String,
    pub target: String,
    pub grants: Vec<String>,
    pub stdin_sha256: String,
    pub expected_class: String,
    pub result_class: String,
    pub phase: String,
    pub status: String,
    pub na_code: Option<String>,
    pub exit_code: Option<i32>,
    pub stdout: Option<Payload>,
    pub stderr: Option<Payload>,
    pub diagnostics: Vec<DiagRec>,
    pub gate_proof: Option<String>,
    pub normalization: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub path: String,
    pub lane: String,
    pub command_variant: String,
    pub language: String,
    pub target: String,
    pub grants: Vec<String>,
    pub stdin_sha256: String,
    pub stdin_text: String,
    pub category: String,
    pub expected_class: String,
    pub phase: String,
    pub oracle: serde_json::Value,
    pub na_code: Option<String>,
    pub na_reason: Option<String>,
    pub command: String,
    pub performance: bool,
    pub run_status: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FileRow {
    pub path: String,
    pub category: String,
    pub kind: String,
    pub expected_phase: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SupportRow {
    pub path: String,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Spec {
    pub schema: String,
    pub roots: Vec<String>,
    pub performance_units: Vec<String>,
    pub files: Vec<FileRow>,
    pub support: Vec<SupportRow>,
    pub invocations: Vec<Row>,
}

#[derive(Serialize)]
pub struct ManifestFile {
    pub path: String,
    pub category: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Serialize)]
pub struct Corpus<'a> {
    pub schema: &'static str,
    pub files: Vec<ManifestFile>,
    pub invocations: &'a [Row],
}

#[derive(Serialize)]
pub struct Env {
    pub schema: &'static str,
    pub source_revision: String,
    pub harness_revision: String,
    pub corpus_manifest_sha256: String,
    pub toolchain_identity: String,
    pub target_triple: String,
    pub normalization_version: &'static str,
}

pub fn row_key(r: &Row) -> (String, String, String, String, String, String, String) {
    (
        r.path.clone(),
        r.lane.clone(),
        r.command_variant.clone(),
        r.language.clone(),
        r.target.clone(),
        r.grants.join(","),
        r.stdin_sha256.clone(),
    )
}

pub fn record_key(r: &Record) -> (String, String, String, String, String, String, String) {
    (
        r.path.clone(),
        r.lane.clone(),
        r.command_variant.clone(),
        r.language.clone(),
        r.target.clone(),
        r.grants.join(","),
        r.stdin_sha256.clone(),
    )
}

/// Canonical JSONL: typed structs in fixed field order, LF terminated.
pub fn canonical_jsonl(records: &[Record]) -> Result<String, String> {
    validate_records(records)?;
    let mut out = String::new();
    for r in records {
        out.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
        out.push('\n');
    }
    Ok(out)
}

pub fn validate_records(records: &[Record]) -> Result<(), String> {
    let mut last = None;
    for r in records {
        if r.schema != SCHEMA || r.normalization != NORMALIZATION {
            return Err(format!(
                "SCHEMA: bad schema/normalization in {:?}",
                record_key(r)
            ));
        }
        if !LANES.contains(&r.lane.as_str()) {
            return Err(format!("SCHEMA: unknown lane {}", r.lane));
        }
        let na = r.status == "NOT_APPLICABLE";
        match (&r.na_code, na) {
            (Some(c), true) if NA_CODES.contains(&c.as_str()) => {}
            _ if !na && r.na_code.is_none() => {}
            _ => {
                return Err(format!(
                    "SCHEMA: NOT_APPLICABLE without stable code at {:?}",
                    record_key(r)
                ))
            }
        }
        let key = record_key(r);
        if let Some(prev) = &last {
            if prev >= &key {
                return Err(format!("ORDER: duplicate or unordered logical key {key:?}"));
            }
        }
        last = Some(key);
    }
    Ok(())
}

// ------------------------------------------------------------ normalization
pub struct Norm {
    pub root: String,
    pub scratch: String,
}

impl Norm {
    /// N1: UTF-8, LF, `<ROOT>`/`<SCRATCH>`, `file N:` anchors, trailing
    /// horizontal whitespace. Unknown volatile paths fail closed.
    pub fn n1(&self, bytes: &[u8], rel: &str) -> Result<String, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("N1: malformed UTF-8: {e}"))?;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = text
            .replace(&self.scratch, "<SCRATCH>")
            .replace(&self.root, "<ROOT>");
        let mut out = Vec::new();
        for line in text.split('\n') {
            let line = anchor(line, rel);
            let line = ir_header(&line, rel);
            out.push(line.trim_end_matches([' ', '\t']).to_string());
        }
        let out = out.join("\n");
        for volatile in ["/tmp/", "/home/", "/var/folders/"] {
            if out.contains(volatile) {
                return Err(format!(
                    "N1: unrecognized volatile path token `{volatile}` in output"
                ));
            }
        }
        Ok(out)
    }

    pub fn payload(&self, bytes: &[u8], rel: &str) -> Result<Payload, String> {
        Ok(payload_of(&self.n1(bytes, rel)?))
    }
}

pub fn payload_of(text: &str) -> Payload {
    Payload {
        len: text.len(),
        sha256: sha256::hex(text.as_bytes()),
        inline: (text.len() <= INLINE_LIMIT).then(|| text.to_string()),
    }
}

/// `span: file N:L:C-L:C` / `[file N:...]` -> manifest-relative path.
fn anchor(line: &str, rel: &str) -> String {
    let mut line = line.to_string();
    for marker in ["span: file ", "[file "] {
        if let Some(at) = line.find(marker) {
            let digits_at = at + marker.len();
            let digits: String = line[digits_at..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let after = digits_at + digits.len();
            if !digits.is_empty() && line[after..].starts_with(':') {
                line = format!(
                    "{}{}{}{}",
                    &line[..at],
                    &marker[..marker.len() - 5],
                    rel,
                    &line[after..]
                );
            }
        }
    }
    line
}

/// IR may normalize only `source_filename` and module-id path prefixes.
fn ir_header(line: &str, rel: &str) -> String {
    for (open, close) in [("; ModuleID = '", "'"), ("source_filename = \"", "\"")] {
        if let Some(rest) = line.strip_prefix(open) {
            if let Some(end) = rest.find(close) {
                let value = &rest[..end];
                let base = rel.rsplit('/').next().unwrap_or(rel);
                if value.ends_with(rel)
                    || value.ends_with(base)
                    || value.starts_with("<ROOT>")
                    || value.starts_with("<SCRATCH>")
                {
                    return format!("{open}{rel}{}", &rest[end..]);
                }
            }
        }
    }
    line.to_string()
}

// ------------------------------------------------------------ CLI parsing
/// Parse `code:` / `span:` / message blocks of `format_diagnostic`.
pub fn parse_cli_diags(text: &str, rel: &str, class: &str) -> Result<Vec<DiagRec>, String> {
    let mut out: Vec<DiagRec> = Vec::new();
    let mut message: Vec<String> = Vec::new();
    let mut have_span = true;
    let mut in_note = false;
    let flush = |out: &mut Vec<DiagRec>, message: &mut Vec<String>| {
        if let Some(last) = out.last_mut() {
            if last.message_ms.is_none() {
                last.message_ms = Some(message.join("\n"));
            }
        }
        message.clear();
    };
    for raw in text.lines() {
        let line = raw
            .strip_prefix("Error: ")
            .filter(|r| r.starts_with("code:"))
            .unwrap_or(raw);
        if let Some(code) = line.strip_prefix("code: ") {
            if !have_span {
                return Err("MALFORMED: diagnostic code without span".into());
            }
            flush(&mut out, &mut message);
            out.push(DiagRec {
                result_class: class.into(),
                code: code.trim().to_string(),
                severity: None,
                occurrence: out.len() as u32,
                path: rel.into(),
                start_line: 0,
                start_col: 0,
                end_line: 0,
                end_col: 0,
                message_ms: None,
                message_en: None,
            });
            have_span = false;
            in_note = false;
        } else if let Some(span) = line.strip_prefix("span: ") {
            // The CLI names a file from the root file's folder.
            let name = rel.rsplit('/').next().unwrap_or(rel);
            let rest = span
                .strip_prefix(rel)
                .or_else(|| span.strip_prefix(name))
                .and_then(|r| r.strip_prefix(':'))
                .ok_or_else(|| format!("MALFORMED: span anchor `{span}`"))?;
            let nums: Vec<u32> = rest
                .split(|c| c == ':' || c == '-')
                .map(|n| {
                    n.parse::<u32>()
                        .map_err(|_| format!("MALFORMED: span `{span}`"))
                })
                .collect::<Result<_, _>>()?;
            let [a, b, c, d] = nums[..] else {
                return Err(format!("MALFORMED: span `{span}`"));
            };
            let last = out.last_mut().ok_or("MALFORMED: span before code")?;
            (last.start_line, last.start_col, last.end_line, last.end_col) = (a, b, c, d);
            have_span = true;
        } else if line.starts_with("note: ") {
            in_note = true;
        } else if !out.is_empty() && have_span && !in_note {
            message.push(line.to_string());
        }
    }
    if !have_span {
        return Err("MALFORMED: trailing diagnostic code without span".into());
    }
    flush(&mut out, &mut message);
    for d in &mut out {
        d.message_ms = d
            .message_ms
            .take()
            .map(|m| m.trim_end_matches('\n').to_string());
    }
    Ok(out)
}

pub fn gate_diag_rec(d: &Diagnostic, occurrence: u32, rel: &str, class: &str) -> DiagRec {
    let s = d.primary_span;
    DiagRec {
        result_class: class.into(),
        code: logicodex::messages::catalog()
            .code(d.template())
            .map_or_else(|| format!("{:?}", d.code), str::to_string),
        severity: Some(format!("{:?}", d.severity)),
        occurrence,
        path: rel.into(),
        start_line: s.start_line,
        start_col: s.start_col,
        end_line: s.end_line,
        end_col: s.end_col,
        message_ms: Some(shown_message(d, "ms", d.message_ms())),
        message_en: Some(shown_message(d, "en", d.message_en())),
    }
}

/// The CLI front's rule: a field holding a raw line break is shown by name.
fn shown_message(d: &Diagnostic, language: &str, plain: String) -> String {
    if !d.fields().iter().any(|(_, value)| value == "\n") {
        return plain;
    }
    let fields: Vec<(&str, String)> = d
        .fields()
        .iter()
        .map(|(name, value)| {
            let label = logicodex::messages::catalog()
                .label(logicodex::messages::label::END_OF_LINE, language);
            match label {
                Some(label) if value == "\n" => (*name, label.to_string()),
                _ => (*name, value.clone()),
            }
        })
        .collect();
    logicodex::messages::render_language(d.template(), language, &fields)
}

/// Cross-interface projection: (a) class, (b) status, (c) code sequence and
/// order, (d) path and spans. Severity is compared only when the CLI emits it.
/// Messages are compared per language row, never used as identity.
pub fn compare_cli_gate(cli: &Record, gate: &Record) -> Vec<String> {
    let mut bad = Vec::new();
    let tag = format!("{} [{}/{}]", cli.path, cli.language, cli.target);
    let norm_class = |c: &str| {
        if c == "lexical_rejection" || c == "parse_rejection" {
            "text_rejection"
        } else {
            c
        }
        .to_string()
    };
    if norm_class(&cli.result_class) != norm_class(&gate.result_class) {
        bad.push(format!(
            "{tag}: result class {} != {}",
            cli.result_class, gate.result_class
        ));
    }
    if (cli.exit_code == Some(0)) != (gate.status == "OK") {
        bad.push(format!("{tag}: success/rejection status differs"));
    }
    let codes = |r: &Record| {
        r.diagnostics
            .iter()
            .map(|d| d.code.clone())
            .collect::<Vec<_>>()
    };
    if codes(cli) != codes(gate) {
        bad.push(format!(
            "{tag}: diagnostic code sequence {:?} != {:?}",
            codes(cli),
            codes(gate)
        ));
    }
    let span_phase = gate.phase != "hir_lowering"; // CLI span recovery is binary-only
    for (c, g) in cli.diagnostics.iter().zip(&gate.diagnostics) {
        if c.occurrence != g.occurrence || c.path != g.path {
            bad.push(format!(
                "{tag}: occurrence/path differs at {}",
                c.occurrence
            ));
        }
        if span_phase
            && (c.start_line, c.start_col, c.end_line, c.end_col)
                != (g.start_line, g.start_col, g.end_line, g.end_col)
        {
            bad.push(format!("{tag}: span differs at {}", c.occurrence));
        }
        if let (Some(cs), Some(gs)) = (&c.severity, &g.severity) {
            if cs != gs {
                bad.push(format!(
                    "{tag}: CLI severity {cs} != direct-gate severity {gs}"
                ));
            }
        }
        let (ms, en) = (
            g.message_ms.clone().unwrap_or_default(),
            g.message_en.clone().unwrap_or_default(),
        );
        let want = match cli.language.as_str() {
            "ms" => ms.clone(),
            "en" => en.clone(),
            _ => format!("{ms} / {en}"),
        };
        let got = c.message_ms.clone().unwrap_or_default();
        let got = got.trim_end().to_string();
        if got != want.trim_end()
            && !got.ends_with(want.trim_end())
            && !want.trim_end().ends_with(&got)
        {
            bad.push(format!(
                "{tag}: {} message text differs at {}",
                cli.language, c.occurrence
            ));
        }
    }
    bad
}

// ------------------------------------------------------------ process I/O
pub struct Ctx {
    pub root: PathBuf,
    pub bin: PathBuf,
    pub scratch: PathBuf,
    pub keep: Option<PathBuf>,
    pub norm: Norm,
}

pub struct Out {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Ctx {
    pub fn exec(
        &self,
        program: &Path,
        args: &[String],
        stdin: &[u8],
        limit: u32,
    ) -> Result<Out, String> {
        let mut cmd = Command::new("timeout");
        cmd.arg("--kill-after=5s")
            .arg(format!("{limit}s"))
            .arg(program)
            .args(args);
        cmd.current_dir(&self.root)
            .env("LC_ALL", "C")
            .env("LANG", "C")
            .env("TZ", "UTC")
            .env("NO_COLOR", "1")
            .env("LOGICODEX_STD", self.root.join("lib"))
            .env_remove("LOGICODEX_LANG")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("spawn failure {}: {e}", program.display()))?;
        child.stdin.take().unwrap().write_all(stdin).ok();
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let code = out.status.code().unwrap_or(-1);
        if code == 124 || code == 137 {
            return Err(format!("TIMEOUT: {} {args:?}", program.display()));
        }
        Ok(Out {
            code,
            stdout: out.stdout,
            stderr: out.stderr,
        })
    }

    pub fn cli(&self, args: &[&str], stdin: &[u8], limit: u32) -> Result<Out, String> {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        self.exec(&self.bin, &args, stdin, limit)
    }

    pub fn keep(&self, row: &Row, name: &str, text: &str) {
        if let Some(dir) = &self.keep {
            let safe: String = format!(
                "{}__{}__{}__{}__{}",
                row.lane, row.path, row.language, row.target, name
            )
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(dir.join(safe), text);
        }
    }
}

// ------------------------------------------------------- in-process lanes
pub enum Gate {
    Success,
    Lexical(Vec<Diagnostic>),
    Parse(Vec<Diagnostic>),
    Hir(Vec<Diagnostic>),
    Semantic(Vec<Diagnostic>),
    Other(String),
}

pub fn lex_parse(source: &str) -> Result<logicodex::ast::Program, Gate> {
    let lexicon = Lexicon::embedded().map_err(|e| Gate::Other(e.to_string()))?;
    let tokens = Lexer::new(source, &lexicon)
        .tokenize()
        .map_err(|e| Gate::Lexical(vec![e.diagnostic(FileId(0))]))?;
    // `at` only places `NestingTooDeep`; the CLI comparison catches a wrong position.
    let at = tokens.last().cloned();
    Parser::new(tokens)
        .with_pipeline(CompilerPipeline::Hir)
        .parse()
        .map_err(|e| match &at {
            Some(at) => Gate::Parse(vec![e.diagnostic(FileId(0), at)]),
            None => Gate::Other(e.to_string()),
        })
}

pub struct Lowered {
    pub module: LoweredModule,
    pub types: TypeRegistry,
    pub symbols: hir::SymbolTable,
    pub raylib_ids: logicodex::ffi::raylib::RaylibTypeIds,
}

/// Mirror of the CLI's `lower_with_modules` over the public module loader.
pub fn lower(file: &Path, source: &str) -> Result<Lowered, Gate> {
    let program = lex_parse(source)?;
    if program
        .statements
        .iter()
        .any(|s| matches!(s, logicodex::ast::Stmt::Service { .. }))
    {
        return Err(Gate::Other(
            "service statements need the binary-only capability validator".into(),
        ));
    }
    let mut types = TypeRegistry::new();
    let (raylib_ids, _structs) = logicodex::ffi::raylib::register_raylib_types(&mut types);
    let mut symbols = hir::SymbolTable::default();
    let module = {
        let mut lowering = hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        if logicodex::module_loader::imports_of(&program).is_empty() {
            lowering
                .lower_program_with_tests(program, hir::TestSelection::All)
                .map_err(Gate::Hir)?
        } else {
            let parse = |text: &str, _p: &Path| -> Result<logicodex::ast::Program, String> {
                lex_parse(text).map_err(|g| match g {
                    Gate::Other(m) => m,
                    Gate::Lexical(d) | Gate::Parse(d) => format!("{d:?}"),
                    _ => "parse failure".into(),
                })
            };
            let graph = logicodex::module_loader::load_graph(file, &parse)
                .map_err(|e| Gate::Other(format!("module loading failed: {e}")))?;
            lowering
                .lower_module_graph(graph, hir::TestSelection::All)
                .map_err(|e| match e {
                    hir::GraphLoweringError::Diagnostics { diagnostics, .. } => {
                        Gate::Hir(diagnostics)
                    }
                    other => Gate::Other(format!("{other:?}")),
                })?
        }
    };
    Ok(Lowered {
        module,
        types,
        symbols,
        raylib_ids,
    })
}

fn target_class(target: &str, triple: &str) -> Result<TargetClass, String> {
    Ok(match target {
        "freestanding" => TargetClass::Freestanding,
        "wasm" => TargetClass::Wasm,
        "native" | "host" => {
            let mut parts = triple.split('-');
            let arch = parts.next().unwrap_or("");
            if arch == "x86_64" && parts.any(|p| p == "linux") {
                TargetClass::HostedLinuxX86_64
            } else {
                TargetClass::HostedOther
            }
        }
        other => return Err(format!("unknown target {other}")),
    })
}

/// Same sequence and inputs as `driver::validate_file` (see `cli_wiring_proof`).
pub fn gate_check(file: &Path, target: &str, grant: &[String]) -> Gate {
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => return Gate::Other(e.to_string()),
    };
    let lowered = match lower(file, &source) {
        Ok(l) => l,
        Err(g) => return g,
    };
    let Lowered {
        module,
        mut types,
        symbols,
        raylib_ids,
    } = lowered;
    let mut callables = logicodex::ffi::CallableRegistry::default();
    logicodex::ffi::raylib::register_raylib_functions(&mut types, &mut callables, &raylib_ids);
    let mut policy = logicodex::ffi::CapabilityPolicy::with_runtime_builtins();
    match logicodex::lod::Manifest::discover(file) {
        Ok(Some((manifest, _))) => manifest
            .allowed_symbols()
            .into_iter()
            .for_each(|s| policy.allow_symbol(s)),
        Ok(None) => {}
        Err(e) => return Gate::Other(format!("manifest: {e}")),
    }
    let mut grants = IoGrants {
        storage_read: false,
        storage_write: false,
        console: false,
    };
    for name in grant {
        match name.trim() {
            "storage.read" => grants.storage_read = true,
            "storage.write" => grants.storage_write = true,
            "console" => grants.console = true,
            other => return Gate::Other(format!("unknown grant {other}")),
        }
    }
    match logicodex::lod::storage_grants_for_source(file) {
        Ok((r, w)) => {
            grants.storage_read |= r;
            grants.storage_write |= w;
        }
        Err(e) => return Gate::Other(format!("manifest: {e}")),
    }
    let triple = inkwell::targets::TargetMachine::get_default_triple();
    let triple = triple.as_str().to_string_lossy().into_owned();
    let class = match target_class(target, &triple) {
        Ok(c) => c,
        Err(e) => return Gate::Other(e),
    };
    grants.console |= class == TargetClass::HostedLinuxX86_64;
    let io_gate = IoGate {
        target: class,
        grants,
    };
    let mut semantic = semantic_gate::SemanticContext {
        types,
        symbols,
        callables: callables.clone(),
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: logicodex::ffi::SafetyContext::Safe,
        current_return_type: None,
        policy,
        extern_symbols: std::collections::HashSet::new(),
        affine_states: Default::default(),
        io_gate,
    };
    match semantic.check_lowered_module(&module) {
        Ok(_) => Gate::Success,
        Err(d) => Gate::Semantic(d),
    }
}

/// Static proof that CLI `check` reaches the canonical semantic gate; any
/// missing or changed marker fails the harness.
pub fn cli_wiring_proof(cli_rs: &str, driver_rs: &str) -> Result<&'static str, String> {
    let arm = cli_rs
        .split("Some(Commands::Check {")
        .nth(1)
        .and_then(|a| a.split("Some(Commands::Test").next())
        .ok_or("PROOF: Check arm not found")?;
    // `validate_file` must be a complete identifier, not a suffix of one.
    let calls_validate_file = arm.match_indices("validate_file(").any(|(i, _)| {
        !arm[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    });
    if !calls_validate_file {
        return Err("PROOF: Check arm no longer calls validate_file".into());
    }
    let body = driver_rs
        .split("fn validate_file(")
        .nth(1)
        .and_then(|b| b.split("\npub fn ").next())
        .ok_or("PROOF: validate_file not found")?;
    let ctx = body
        .find("semantic_gate::SemanticContext")
        .ok_or("PROOF: SemanticContext construction missing")?;
    let call = body
        .find(".check_lowered_module(&lowered)")
        .ok_or("PROOF: check_lowered_module call missing")?;
    if ctx >= call {
        return Err("PROOF: gate call precedes context construction".into());
    }
    if body.contains("semantic::Analyzer") {
        return Err("PROOF: legacy Analyzer referenced".into());
    }
    Ok("check-arm>validate_file>SemanticContext.check_lowered_module")
}

// ------------------------------------------------------------ spec / drift
pub fn validate_spec(spec: &Spec, tree: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let drift = |m: String| Err(format!("MANIFEST-DRIFT: {m}"));
    if spec.schema != "mod-bc-corpus-spec-v1" {
        return drift("spec schema".into());
    }
    let mut listed = BTreeMap::new();
    for f in &spec.files {
        if !f.path.ends_with(".ldx") || listed.insert(f.path.clone(), "unit").is_some() {
            return drift(format!("bad or duplicate unit row {}", f.path));
        }
    }
    for s in &spec.support {
        if s.path.ends_with(".ldx")
            || s.reason.is_empty()
            || listed.insert(s.path.clone(), "support").is_some()
        {
            return drift(format!("bad or duplicate support row {}", s.path));
        }
    }
    for p in tree.keys() {
        if !listed.contains_key(p) {
            return drift(format!("unlisted file {p}"));
        }
    }
    for p in listed.keys() {
        if !tree.contains_key(p) {
            return drift(format!("missing file {p}"));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut covered = std::collections::BTreeSet::new();
    let mut last = None;
    for r in &spec.invocations {
        let key = row_key(r);
        if !seen.insert(key.clone()) {
            return Err(format!("SPEC: duplicate logical key {key:?}"));
        }
        if last.as_ref().is_some_and(|l| l >= &key) {
            return Err(format!("SPEC: rows not in canonical order at {key:?}"));
        }
        last = Some(key);
        if !LANES.contains(&r.lane.as_str()) {
            return Err(format!("SPEC: unknown lane {}", r.lane));
        }
        if r.lane != "help" && listed.get(&r.path) != Some(&"unit") {
            return drift(format!("invocation for non-unit {}", r.path));
        }
        if sha256::hex(r.stdin_text.as_bytes()) != r.stdin_sha256 {
            return Err(format!("SPEC: stdin digest mismatch for {}", r.path));
        }
        let na = r.expected_class == "not_applicable";
        let code_ok = r.na_code.as_deref().is_some_and(|c| NA_CODES.contains(&c));
        if na != code_ok
            || (na && r.na_reason.as_deref().unwrap_or("").is_empty())
            || (!na && r.na_code.is_some())
        {
            return Err(format!(
                "SPEC: NOT_APPLICABLE row without stable code/reason: {}",
                r.path
            ));
        }
        if ![
            "success",
            "lexical_rejection",
            "parse_rejection",
            "semantic_rejection",
            "not_applicable",
        ]
        .contains(&r.expected_class.as_str())
        {
            return Err(format!("SPEC: bad expected class {}", r.expected_class));
        }
        covered.insert(r.path.clone());
    }
    for f in &spec.files {
        if !covered.contains(&f.path) {
            return drift(format!("no explicit applicable row for {}", f.path));
        }
    }
    let perf: Vec<&Row> = spec.invocations.iter().filter(|r| r.performance).collect();
    let mut order: Vec<&str> = PERF_UNITS.to_vec();
    if spec
        .performance_units
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        != order
    {
        return Err("SPEC: performance_units differ from the approved list".into());
    }
    order.sort();
    let mut have: Vec<&str> = perf.iter().map(|r| r.path.as_str()).collect();
    have.sort();
    if have != order
        || perf.iter().any(|r| {
            r.lane != "run"
                || r.target != "native"
                || r.expected_class != "success"
                || !r.stdin_text.is_empty()
        })
    {
        return Err("SPEC: performance rows must be exactly the approved run/native/success/empty-stdin units".into());
    }
    Ok(())
}

pub fn manifest(spec: &Spec, tree: &BTreeMap<String, Vec<u8>>) -> Result<String, String> {
    let cat: BTreeMap<&str, &str> = spec
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.category.as_str()))
        .collect();
    let files = tree
        .iter()
        .map(|(p, b)| ManifestFile {
            path: p.clone(),
            category: cat
                .get(p.as_str())
                .copied()
                .unwrap_or("support")
                .to_string(),
            bytes: b.len(),
            sha256: sha256::hex(b),
        })
        .collect();
    let c = Corpus {
        schema: "mod-bc-corpus-v1",
        files,
        invocations: &spec.invocations,
    };
    Ok(serde_json::to_string_pretty(&c).map_err(|e| e.to_string())? + "\n")
}

pub fn read_tree(root: &Path, roots: &[String]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.is_dir() {
                walk(&p, root, out)?;
            } else {
                let rel = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read(&p).map_err(|e| e.to_string())?);
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    for r in roots {
        walk(&root.join(r), root, &mut out)?;
    }
    Ok(out)
}
