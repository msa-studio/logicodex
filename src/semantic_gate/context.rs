//! SemanticContext: gate state and module check entry points dispatching to concern children. Public only through the coordinator re-export; add new checks by wiring a child here.
use super::io::IoGate;
use super::metadata::CallableSignatures;
use super::ownership::AffineState;
use super::ValidatedHir;
use crate::ffi::{CallableRegistry, SafetyContext};
use crate::hir::{
    HirExpr, HirExprKind, HirItem, HirModule, LiteralAst, LoweredModule, SymbolId, SymbolTable,
};
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::TypeRegistry;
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
    pub constant_values: HashMap<SymbolId, LiteralAst>,
    pub constant_types: HashMap<SymbolId, crate::types::TypeId>,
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
            constant_values: HashMap::new(),
            constant_types: HashMap::new(),
        }
    }

    /// Plain-HIR validation. A bare `HirModule` carries no frozen callable
    /// metadata, so every call or spawn in it fails closed with
    /// `CallableMetadataIntegrity`. Callable-bearing HIR must be validated
    /// through `check_lowered_module`.
    pub fn check_module(&mut self, module: &HirModule) -> Result<(), Vec<Diagnostic>> {
        self.reset_run_state();
        self.check_module_with_signatures(module, &HashMap::new())
    }

    /// Validate the canonical lowering artifact. Callable semantics are read
    /// only from the frozen table carried by `LoweredModule`; the lowering-time
    /// `SymbolTable` and the FFI `CallableRegistry` never substitute for it.
    pub fn check_lowered_module(&mut self, lowered: &LoweredModule) -> Result<(), Vec<Diagnostic>> {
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
        self.check_lowered_module(&lowered)?;
        self.rewrite_constants(&mut lowered.module);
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
        self.constant_values.clear();
        self.constant_types.clear();
    }

    fn check_module_with_signatures(
        &mut self,
        module: &HirModule,
        signatures: &CallableSignatures,
    ) -> Result<(), Vec<Diagnostic>> {
        self.collect_constants(module);
        // Duplicate function definitions (ported from the legacy analyzer).
        let mut seen_fns = std::collections::HashSet::new();
        for item in &module.items {
            if let HirItem::Function(f) = &item.node {
                if !seen_fns.insert(f.name.clone()) {
                    self.push_error(
                        DiagnosticCode::DuplicateDefinition,
                        item.span,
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
        for item in &module.items {
            self.check_item(item, signatures);
        }
        self.check_text_array_backstop();
        self.resolve_declaration_value_names(module);

        if self.diagnostics.is_empty() {
            Ok(())
        } else {
            Err(self.diagnostics.clone())
        }
    }

    fn collect_constants(&mut self, module: &HirModule) {
        let mut exprs = HashMap::new();
        for item in &module.items {
            if let HirItem::Const(c) = &item.node {
                self.constant_types.insert(c.symbol, c.ty.id);
                exprs.insert(c.symbol, (&c.value, c.ty.id));
            }
        }
        let mut state = HashMap::new();
        let symbols: Vec<_> = exprs.keys().copied().collect();
        for symbol in symbols {
            if let Some(value) = eval_const_dependency(self, symbol, &exprs, &mut state) {
                let ty = self.constant_types[&symbol];
                if self.integer_literal_fits(value, ty) {
                    self.constant_values
                        .insert(symbol, const_literal(self, value, ty));
                } else {
                    self.push_error(
                        DiagnosticCode::LiteralOutOfRange,
                        exprs[&symbol].0.span,
                        "semantic_gate.literal_out_of_range",
                        &[("value", value.to_string()), ("type", self.type_label(ty))],
                    );
                }
            }
        }
    }

    pub(super) fn rewrite_constants(&self, module: &mut HirModule) {
        for item in &mut module.items {
            if let HirItem::Function(function) = &mut item.node {
                for stmt in &mut function.body.statements {
                    rewrite_stmt(&mut stmt.node, &self.constant_values, &self.constant_types);
                }
            }
        }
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
                HirItem::Enum(_) | HirItem::ExternFunction(_) | HirItem::Const(_) => {}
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
                self.safety_context = previous_safety;
            }
            HirItem::Struct(struct_decl) => {
                self.check_struct_declaration(struct_decl, item.span);
            }
            HirItem::Const(c) => {
                self.check_const_expression(&c.value);
                self.check_expression(&c.value, signatures);
                self.value_type_against(c.ty.id, &c.value);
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

impl SemanticContext {
    fn check_const_expression(&mut self, expr: &HirExpr) {
        match &expr.kind {
            HirExprKind::Literal(_) | HirExprKind::Global(_) => {}
            HirExprKind::Unary { expr, .. } => self.check_const_expression(expr),
            HirExprKind::Binary { left, right, .. } => {
                self.check_const_expression(left);
                self.check_const_expression(right);
            }
            _ => self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                expr.span,
                "semantic_gate.constant_expression_invalid",
                &[],
            ),
        }
    }
}

fn eval_const_dependency(
    context: &mut SemanticContext,
    symbol: SymbolId,
    exprs: &HashMap<SymbolId, (&HirExpr, crate::types::TypeId)>,
    state: &mut HashMap<SymbolId, u8>,
) -> Option<i128> {
    if matches!(state.get(&symbol), Some(2)) {
        return context
            .constant_values
            .get(&symbol)
            .and_then(literal_integer);
    }
    if matches!(state.get(&symbol), Some(1)) {
        let span = exprs
            .get(&symbol)
            .map(|entry| entry.0.span)
            .unwrap_or(Span::unknown());
        // The catalog entry is not present on this branch. Keep the stable key
        // visible rather than inventing bilingual diagnostic text.
        context.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.constant_cycle",
            &[],
        );
        return None;
    }
    let Some((expr, ty)) = exprs.get(&symbol).copied() else {
        return None;
    };
    state.insert(symbol, 1);
    let value = eval_const_expr(context, expr, exprs, state);
    if let Some(value) = value {
        if context.integer_literal_fits(value, ty) {
            context
                .constant_values
                .insert(symbol, const_literal(context, value, ty));
        }
    }
    state.insert(symbol, 2);
    value
}

fn eval_const_expr(
    context: &mut SemanticContext,
    expr: &HirExpr,
    exprs: &HashMap<SymbolId, (&HirExpr, crate::types::TypeId)>,
    state: &mut HashMap<SymbolId, u8>,
) -> Option<i128> {
    match &expr.kind {
        HirExprKind::Literal(LiteralAst::Integer(v)) => Some(i128::from(*v)),
        HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => Some(*value),
        HirExprKind::Global(symbol) => eval_const_dependency(context, *symbol, exprs, state),
        HirExprKind::Unary {
            op: crate::hir::UnaryOpAst::Negate,
            expr,
        } => eval_const_expr(context, expr, exprs, state)?.checked_neg(),
        HirExprKind::Binary { left, op, right } => {
            let a = eval_const_expr(context, left, exprs, state)?;
            let b = eval_const_expr(context, right, exprs, state)?;
            if matches!(
                op,
                crate::hir::BinaryOpAst::Div | crate::hir::BinaryOpAst::Mod
            ) && b == 0
            {
                context.push_error(
                    DiagnosticCode::DivisionByZero,
                    expr.span,
                    "semantic_gate.division_by_zero",
                    &[],
                );
                return None;
            }
            let value = match op {
                crate::hir::BinaryOpAst::Add => a.checked_add(b),
                crate::hir::BinaryOpAst::Sub => a.checked_sub(b),
                crate::hir::BinaryOpAst::Mul => a.checked_mul(b),
                crate::hir::BinaryOpAst::Div => a.checked_div(b),
                crate::hir::BinaryOpAst::Mod => a.checked_rem(b),
                _ => None,
            };
            let Some(value) = value else {
                context.push_error(
                    DiagnosticCode::LiteralOutOfRange,
                    expr.span,
                    "semantic_gate.constant_overflow",
                    &[],
                );
                return None;
            };
            Some(value)
        }
        _ => None,
    }
}

fn literal_integer(literal: &LiteralAst) -> Option<i128> {
    match literal {
        LiteralAst::Integer(value) => Some(i128::from(*value)),
        LiteralAst::TypedInteger { value, .. } => Some(*value),
        _ => None,
    }
}

fn const_literal(context: &SemanticContext, value: i128, ty: crate::types::TypeId) -> LiteralAst {
    if matches!(
        context.types.resolve(ty),
        crate::types::TypeKind::Primitive(crate::types::PrimitiveType::I64)
    ) && i64::try_from(value).is_ok()
    {
        LiteralAst::Integer(value as i64)
    } else if let crate::types::TypeKind::Primitive(primitive) = context.types.resolve(ty) {
        LiteralAst::TypedInteger {
            value,
            ty: *primitive,
        }
    } else {
        LiteralAst::Integer(value as i64)
    }
}

fn rewrite_stmt(
    stmt: &mut crate::hir::HirStmt,
    values: &HashMap<SymbolId, LiteralAst>,
    types: &HashMap<SymbolId, crate::types::TypeId>,
) {
    match stmt {
        crate::hir::HirStmt::Expr(expr) | crate::hir::HirStmt::Return(Some(expr)) => {
            rewrite_expr(expr, values, types)
        }
        crate::hir::HirStmt::Let {
            value: Some(expr), ..
        } => rewrite_expr(expr, values, types),
        crate::hir::HirStmt::Assign { target, value } => {
            rewrite_expr(target, values, types);
            rewrite_expr(value, values, types);
        }
        _ => {}
    }
}

fn rewrite_expr(
    expr: &mut HirExpr,
    values: &HashMap<SymbolId, LiteralAst>,
    types: &HashMap<SymbolId, crate::types::TypeId>,
) {
    if let HirExprKind::Global(symbol) = expr.kind {
        if let Some(literal) = values.get(&symbol) {
            expr.kind = HirExprKind::Literal(literal.clone());
            if let Some(ty) = types.get(&symbol) {
                expr.ty.id = *ty;
            }
            return;
        }
    }
    match &mut expr.kind {
        HirExprKind::Global(_) => {}
        HirExprKind::Binary { left, right, .. } => {
            rewrite_expr(left, values, types);
            rewrite_expr(right, values, types);
        }
        HirExprKind::Unary { expr: inner, .. } => rewrite_expr(inner, values, types),
        HirExprKind::Call { args, .. } => {
            for arg in args {
                rewrite_expr(arg, values, types);
            }
        }
        _ => {}
    }
}
