//! SemanticContext: gate state and module check entry points dispatching to concern children. Public only through the coordinator re-export; add new checks by wiring a child here.
use super::io::IoGate;
use super::metadata::CallableSignatures;
use super::ownership::AffineState;
use super::ValidatedHir;
use crate::ffi::{CallableRegistry, SafetyContext};
use crate::hir::{HirItem, HirModule, LoweredModule, SymbolTable};
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{layout::LayoutEngine, TypeRegistry};
use std::collections::HashMap;

pub struct SemanticContext {
    pub types: TypeRegistry,
    pub symbols: SymbolTable,
    pub callables: CallableRegistry,
    pub diagnostics: Vec<Diagnostic>,
    pub loop_depth: u32,
    pub safety_context: SafetyContext,
    /// Expected return type for the function currently being checked.
    pub current_return_type: Option<crate::types::TypeId>,
    /// FFI capability policy (zero-trust, default deny). Seeded with the runtime
    /// builtins; lod (or manual ffi.allow) adds external symbols. The semantic
    /// gate passes this to the FfiGatekeeper so denied externs fail at check.
    pub policy: crate::ffi::CapabilityPolicy,
    /// Names of user-declared `extern "C"` functions (collected from the HIR
    /// module's ExternFunction items at check start). Their language identity
    /// comes from frozen callable metadata, not the FFI CallableRegistry, so the
    /// capability gate checks them here directly — a Call to one of these names
    /// is a foreign call and must satisfy the CapabilityPolicy.
    pub extern_symbols: std::collections::HashSet<String>,
    /// Affine ownership state of aggregate locals, keyed by `LocalId`.
    /// Cleared per function and per run.
    pub affine_states: HashMap<crate::hir::LocalId, AffineState>,
    /// Target class and I/O grants (A17-1). Supplied by the caller; the gate
    /// never computes the target. `IoGate::deny_all()` is the plain-HIR default.
    pub io_gate: IoGate,
}

impl SemanticContext {
    /// Context for one validation run: no diagnostics, loop depth 0, safe
    /// context, no current return type, no extern symbols, empty affine state.
    pub fn new(
        types: TypeRegistry,
        symbols: SymbolTable,
        callables: CallableRegistry,
        policy: crate::ffi::CapabilityPolicy,
        io_gate: IoGate,
    ) -> Self {
        Self {
            types,
            symbols,
            callables,
            diagnostics: Vec::new(),
            loop_depth: 0,
            safety_context: SafetyContext::Safe,
            current_return_type: None,
            policy,
            extern_symbols: std::collections::HashSet::new(),
            affine_states: Default::default(),
            io_gate,
        }
    }

    /// Plain-HIR validation. A bare `HirModule` carries no frozen callable
    /// metadata, so every call or spawn in it fails closed with
    /// `CallableMetadataIntegrity`. Callable-bearing HIR must be validated
    /// through `check_lowered_module`.
    pub fn check_module(&mut self, module: &HirModule) -> Result<(), Vec<Diagnostic>> {
        self.reset_run_state();
        self.check_module_with_signatures(module, &HashMap::new())
            .map(drop)
    }

    /// Validate the canonical lowering artifact. Callable semantics are read
    /// only from the frozen table carried by `LoweredModule`; the lowering-time
    /// `SymbolTable` and the FFI `CallableRegistry` never substitute for it.
    pub fn check_lowered_module(&mut self, lowered: &LoweredModule) -> Result<(), Vec<Diagnostic>> {
        self.check_and_fold(lowered).map(drop)
    }

    fn check_and_fold(
        &mut self,
        lowered: &LoweredModule,
    ) -> Result<Option<HirModule>, Vec<Diagnostic>> {
        self.reset_run_state();
        self.check_callable_metadata_integrity(lowered);
        if !self.diagnostics.is_empty() {
            return Err(self.diagnostics.clone());
        }
        self.check_module_with_signatures(&lowered.module, &lowered.callable_signatures)
    }

    /// Validate once and consume this context into the codegen boundary.
    pub fn check_lowered_module_for_codegen(
        mut self,
        lowered: LoweredModule,
    ) -> Result<ValidatedHir, Vec<Diagnostic>> {
        let mut lowered = lowered;
        if let Some(folded) = self.check_and_fold(&lowered)? {
            lowered.module = folded;
        }
        Ok(ValidatedHir::new(
            lowered,
            self.types,
            self.callables,
            self.policy,
        ))
    }

    /// Clear all per-run state so a context reused after a failed (or
    /// successful) run starts clean. Configuration (types, callables, policy)
    /// is preserved.
    fn reset_run_state(&mut self) {
        self.diagnostics.clear();
        self.extern_symbols.clear();
        self.loop_depth = 0;
        self.safety_context = SafetyContext::Safe;
        self.current_return_type = None;
        self.affine_states.clear();
        self.symbols.read_only_locals.clear();
        self.symbols.read_only_params.clear();
    }

    fn check_module_with_signatures(
        &mut self,
        module: &HirModule,
        signatures: &CallableSignatures,
    ) -> Result<Option<HirModule>, Vec<Diagnostic>> {
        // Each `match` is judged whole, where it is written. Its branches are
        // built only after the module has been accepted, below.
        let has_match = self.check_matches(module);
        let folded = self.fold_constants(module)?;
        let module = folded.as_ref().unwrap_or(module);
        // Duplicate function definitions (ported from the legacy analyzer).
        let mut seen_fns = std::collections::HashSet::new();
        for item in &module.items {
            if let HirItem::Function(f) = &item.node {
                if !seen_fns.insert(f.name.clone()) {
                    let actor = self.symbols.actor_spans.get(&f.name).copied();
                    self.push_error(
                        DiagnosticCode::DuplicateDefinition,
                        actor.unwrap_or(item.span),
                        "semantic_gate.duplicate_function_definition",
                        &[("name", f.name.to_string())],
                    );
                }
            }
        }
        // Collect user-declared extern symbol names so the capability gate can
        // recognise foreign calls. The name travels with the HIR node; it is
        // never recovered from the lowering-time SymbolTable.
        for item in &module.items {
            if let HirItem::ExternFunction(ext) = &item.node {
                self.extern_symbols.insert(ext.name.clone());
            }
        }
        self.check_owned_text_declarations(module);
        self.check_struct_sizes(module);
        for item in &module.items {
            self.check_item(item, signatures);
        }
        self.check_hardware(module, signatures);
        self.check_text_array_backstop();
        self.resolve_declaration_value_names(module);

        // A misplaced part is the cause of the other errors of its expression
        // or one-line statement. Errors beside it, or in another file, stay.
        const PART: &str = "semantic_gate.view_part_position";
        let parts: Vec<Span> = self
            .diagnostics
            .iter()
            .filter(|d| d.template() == PART)
            .map(|d| d.primary_span)
            .collect();
        self.diagnostics.retain(|d| {
            d.template() == PART || !parts.iter().any(|part| same_cause(*part, d.primary_span))
        });
        // A rejected `match` is read again by each of its tests, and a compound
        // assignment reads the part that it writes.
        if has_match || !parts.is_empty() {
            let mut seen: Vec<Diagnostic> = Vec::new();
            self.diagnostics.retain(|d| {
                let new = !seen.contains(d);
                if new {
                    seen.push(d.clone());
                }
                new
            });
        }
        if self.diagnostics.is_empty() {
            if has_match {
                return Ok(Some(self.desugar_matches(module)));
            }
            Ok(folded)
        } else {
            Err(self.diagnostics.clone())
        }
    }

    /// Structs that hold two of the one before outgrow an address after a few
    /// dozen declarations.
    fn check_struct_sizes(&mut self, module: &HirModule) {
        let layouts = module.items.iter().filter_map(|item| match &item.node {
            HirItem::Struct(decl) => {
                let (_, layout) = self.types.find_struct_by_name(&decl.name)?;
                Some((item.span, layout))
            }
            _ => None,
        });
        let oversized = LayoutEngine::native(&self.types).oversized(layouts);
        self.diagnostics.extend(oversized);
    }

    /// LG-002 names travel as `#<symbol id>` placeholders (the gate never sees
    /// the lowering-time symbol table); resolve them from the module's items.
    fn resolve_declaration_value_names(&mut self, module: &HirModule) {
        const KEY: &str = "semantic_gate.declaration_used_as_value";
        if !self.diagnostics.iter().any(|d| d.template() == KEY) {
            return;
        }
        let mut names: HashMap<u32, String> = HashMap::new();
        for item in &module.items {
            match &item.node {
                HirItem::Function(function) => {
                    names.insert(function.symbol.0, function.name.clone());
                }
                HirItem::Struct(decl) => {
                    names.insert(decl.symbol.0, decl.name.clone());
                }
                HirItem::Const(decl) => {
                    names.insert(decl.symbol.0, decl.name.clone());
                }
                HirItem::Enum(_) | HirItem::ExternFunction(_) => {}
            }
        }
        for diagnostic in &mut self.diagnostics {
            if diagnostic.template() != KEY {
                continue;
            }
            let resolved = diagnostic
                .field("name")
                .and_then(|raw| raw.strip_prefix('#'))
                .and_then(|id| id.parse::<u32>().ok())
                .map(|id| {
                    names
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| "<enum>".to_string())
                });
            if let Some(name) = resolved {
                let mut rebuilt = Diagnostic::from_catalog(
                    diagnostic.code,
                    diagnostic.severity,
                    KEY,
                    vec![("name", name)],
                    diagnostic.primary_span,
                );
                rebuilt.notes = diagnostic.notes.clone();
                *diagnostic = rebuilt;
            }
        }
    }

    fn check_item(&mut self, item: &Spanned<HirItem>, signatures: &CallableSignatures) {
        match &item.node {
            HirItem::Function(function) => {
                let previous_safety = self.safety_context;
                let previous_return_type = self.current_return_type;
                self.safety_context = function.safety;
                self.current_return_type = Some(function.return_type.id);
                let previous_top_level = std::mem::replace(
                    &mut self.symbols.in_top_level,
                    function.name == "main" && item.span == Span::unknown(),
                );
                self.affine_states.clear();
                for param in &function.params {
                    self.check_text_array_site(param.ty.id, item.span);
                    if param.mode != crate::ast::ParamMode::Inout {
                        self.check_affine_array_by_value(param.ty.id, item.span);
                    }
                }
                self.check_text_array_site(function.return_type.id, item.span);
                self.check_affine_array_by_value(function.return_type.id, item.span);
                for param in &function.params {
                    if param.mode == crate::ast::ParamMode::Let {
                        self.symbols.read_only_params.insert(param.local);
                    }
                    if self.is_affine_type(param.ty.id) {
                        let state = match param.mode {
                            crate::ast::ParamMode::Let => AffineState::Borrowed,
                            crate::ast::ParamMode::Inout => AffineState::BorrowedMut,
                            crate::ast::ParamMode::Sink => AffineState::Owned,
                        };
                        self.affine_states.insert(param.local, state);
                    }
                }
                let first_diagnostic = self.diagnostics.len();
                self.check_block(&function.body, signatures);
                self.check_generic_affine_copy(function, first_diagnostic);
                self.check_missing_return(function.return_type.id, &function.body, item.span);
                self.affine_states.clear();
                self.current_return_type = previous_return_type;
                self.symbols.in_top_level = previous_top_level;
                self.safety_context = previous_safety;
            }
            HirItem::Struct(struct_decl) => {
                self.check_struct_declaration(struct_decl, item.span);
            }
            HirItem::Const(decl) => {
                self.check_expression(&decl.value, signatures);
                self.value_type_against(decl.ty.id, &decl.value);
            }
            HirItem::Enum(_) | HirItem::ExternFunction(_) => {}
        }
    }

    pub(super) fn push_error(
        &mut self,
        code: DiagnosticCode,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.diagnostics.push(Diagnostic::from_catalog(
            code,
            Severity::Error,
            id,
            fields.to_vec(),
            span,
        ));
    }
}

/// One of two known spans of the same line lies inside the other one.
fn same_cause(part: Span, other: Span) -> bool {
    let one_line =
        |span: Span| (span.start_line, span.end_line) == (part.start_line, part.start_line);
    let inside = |inner: Span, outer: Span| {
        outer.start_col <= inner.start_col && inner.end_col <= outer.end_col
    };
    part != Span::unknown()
        && part.file_id == other.file_id
        && one_line(part)
        && one_line(other)
        && (inside(part, other) || inside(other, part))
}
