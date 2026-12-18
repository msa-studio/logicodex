// =========================================================================
// Logicodex Semantic Gate — ACTIVE / CANONICAL MEANING AUTHORITY
//
// Canonical HIR semantic validation used by `check`, `compile`, and the
// defensive codegen boundary. The retired AST Analyzer in `semantic.rs` is
// not authoritative for current compiler behaviour.
//
// Checks: break/continue in loops, unsafe block correctness,
// FFI call safety, return path validity.
// =========================================================================

use crate::ffi::{CallableRegistry, FfiGatekeeper, SafetyContext};
use crate::hir::{
    BinaryOpAst, HirBlock, HirCallableKind, HirCallableSignature, HirCallableValueUse, HirExpr,
    HirExprKind, HirItem, HirModule, HirStmt, LiteralAst, LoweredModule, SymbolTable,
};
use crate::messages::label;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{CallableId, TypeId, TypeRegistry};
use std::collections::HashMap;

mod validated;
pub use validated::ValidatedHir;

/// M13 D8: largest owned-text capacity accepted in Stage B.
const MAX_OWNED_TEXT_CAPACITY: u32 = 4096;

/// Affine ownership state of an aggregate (`Struct` / `Array`) local.
/// M13 Stage 1 candidate: tracked per `LocalId`, reset per function and per run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffineState {
    Owned,
    Moved,
    /// Moved on some control-flow paths only; reads are rejected conservatively.
    MaybeMoved,
    /// Affine `let` parameter (D7): readable, never assigned or moved out.
    Borrowed,
    /// Affine `inout` parameter (D7): writable in place, never moved out.
    BorrowedMut,
}

impl AffineState {
    fn join(self, other: AffineState) -> AffineState {
        if self == other {
            self
        } else {
            AffineState::MaybeMoved
        }
    }
}

type AffineStates = HashMap<crate::hir::LocalId, AffineState>;

/// Private ownership classification of a type; see `ownership_class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnershipClass {
    Copy,
    Affine,
}

/// Test-only override that makes every aggregate (`Struct` / `Array`) affine,
/// so the affine engine stays covered before D8 introduces a real affine type.
/// Thread-local and reset on drop; compiled out of production builds.
#[cfg(test)]
mod test_affine_override {
    use std::cell::Cell;

    thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn is_active() -> bool {
        ACTIVE.with(Cell::get)
    }

    pub(super) struct Guard(bool);

    impl Guard {
        pub(super) fn enable() -> Guard {
            Guard(ACTIVE.with(|active| active.replace(true)))
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(self.0));
        }
    }
}

/// Argument shape of a `text_*` intrinsic (RFC-B-TEXT TX-9).
#[derive(Clone, Copy)]
enum TextArg {
    /// Owned text value.
    Text,
    /// Owned text value or a string literal that must fit the destination.
    Source,
    /// Integer value.
    Integer,
}

/// Parameter shapes of the Stage B text intrinsics; the destination of every
/// in-place form is the first argument (`INOUT`, enforced by the D7 modes).
fn text_intrinsic_spec(name: &str) -> Option<&'static [TextArg]> {
    use TextArg::{Integer, Source, Text};
    Some(match name {
        "text_len" | "text_scalar_count" => &[Text],
        "text_eq" => &[Text, Text],
        "text_append" | "text_copy" => &[Text, Source],
        "text_clear" => &[Text],
        "text_slice" => &[Text, Text, Integer, Integer],
        "text_byte_at" => &[Text, Integer],
        "text_push_byte" | "text_append_i64" => &[Text, Integer],
        _ => return None,
    })
}

/// Internal reachability result of the affine-state analysis only. It does not
/// influence semantic/type checking. `breaks`/`continues` carry the affine
/// states captured at loop-control statements for the innermost enclosing loop.
#[derive(Debug, Default)]
struct AffineFlow {
    terminated: bool,
    breaks: Vec<AffineStates>,
    continues: Vec<AffineStates>,
}

impl AffineFlow {
    fn terminated() -> Self {
        AffineFlow {
            terminated: true,
            ..Default::default()
        }
    }

    fn absorb_exits(&mut self, other: &mut AffineFlow) {
        self.breaks.append(&mut other.breaks);
        self.continues.append(&mut other.continues);
    }
}

/// Frozen language-level callable metadata carried by `LoweredModule`.
type CallableSignatures = HashMap<CallableId, HirCallableSignature>;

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

/// Coarse target classification used only by the I/O gate. Computed in
/// `main.rs` from the real LLVM target triple, never from host `cfg!`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetClass {
    HostedLinuxX86_64,
    HostedOther,
    Freestanding,
    Wasm,
    Unspecified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoGrants {
    pub storage_read: bool,
    pub storage_write: bool,
    pub console: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoGate {
    pub target: TargetClass,
    pub grants: IoGrants,
}

/// Capability an I/O intrinsic needs (A17-1 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoCapability {
    Console,
    StorageRead,
    StorageWrite,
}

impl IoCapability {
    /// Grant name as written after `--grant`.
    pub fn grant_name(self) -> &'static str {
        match self {
            IoCapability::Console => "console",
            IoCapability::StorageRead => "storage.read",
            IoCapability::StorageWrite => "storage.write",
        }
    }

    /// Key inside the manifest `[capabilities]` table.
    pub fn manifest_key(self) -> &'static str {
        match self {
            IoCapability::Console => "console",
            IoCapability::StorageRead => "storage_read",
            IoCapability::StorageWrite => "storage_write",
        }
    }
}

/// The capability required by an I/O intrinsic; `None` for every other name.
pub fn io_intrinsic_capability(name: &str) -> Option<IoCapability> {
    match name {
        "file_read_text" | "file_read_at" | "file_exists" => Some(IoCapability::StorageRead),
        "file_write_text" => Some(IoCapability::StorageWrite),
        "stdin_read_line" | "stdout_write" | "stderr_write" => Some(IoCapability::Console),
        _ => None,
    }
}

/// Why the gate rejects an I/O call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoGateViolation {
    UnavailableOnTarget(TargetClass),
    CapabilityDenied(IoCapability),
}

impl TargetClass {
    pub fn label(self) -> &'static str {
        match self {
            TargetClass::HostedLinuxX86_64 => "hosted-linux-x86_64",
            TargetClass::HostedOther => "hosted-other",
            TargetClass::Freestanding => "freestanding",
            TargetClass::Wasm => "wasm",
            TargetClass::Unspecified => "unspecified",
        }
    }
}

impl IoGate {
    /// Ordered check (A17-1 2.4): target first, then the required grant.
    pub fn check(&self, name: &str) -> Option<IoGateViolation> {
        let capability = io_intrinsic_capability(name)?;
        if self.target != TargetClass::HostedLinuxX86_64 {
            return Some(IoGateViolation::UnavailableOnTarget(self.target));
        }
        let granted = match capability {
            IoCapability::Console => self.grants.console,
            IoCapability::StorageRead => self.grants.storage_read,
            IoCapability::StorageWrite => self.grants.storage_write,
        };
        if granted {
            None
        } else {
            Some(IoGateViolation::CapabilityDenied(capability))
        }
    }

    /// Unspecified target, no grants.
    pub fn deny_all() -> Self {
        IoGate {
            target: TargetClass::Unspecified,
            grants: IoGrants {
                storage_read: false,
                storage_write: false,
                console: false,
            },
        }
    }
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
        self.check_lowered_module(&lowered)?;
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
    }

    fn check_module_with_signatures(
        &mut self,
        module: &HirModule,
        signatures: &CallableSignatures,
    ) -> Result<(), Vec<Diagnostic>> {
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

    /// M13 D8: every interned owned-text capacity must be in `1..=4096`, and
    /// owned text never crosses an `extern` declaration (Stage B).
    fn check_owned_text_declarations(&mut self, module: &HirModule) {
        for index in 0..self.types.len() {
            if let Some(crate::types::TypeKind::OwnedText { capacity }) =
                self.types.get(crate::types::TypeId(index as u32))
            {
                let capacity = *capacity;
                if !(1..=MAX_OWNED_TEXT_CAPACITY).contains(&capacity) {
                    self.push_error(
                        DiagnosticCode::TextCapacityInvalid,
                        Span::unknown(),
                        "semantic_gate.text_capacity_out_of_range",
                        &[("max_capacity", MAX_OWNED_TEXT_CAPACITY.to_string())],
                    );
                }
            }
        }
        for item in &module.items {
            let HirItem::ExternFunction(ext) = &item.node else {
                continue;
            };
            let uses_text = ext
                .params
                .iter()
                .chain(std::iter::once(&ext.return_type))
                .any(|ty| self.text_capacity(*ty).is_some());
            if uses_text {
                // Same rejection as `TypeInspector::validate_ffi_type`, which is
                // FutureReserved and must stay unwired from production.
                self.push_error(
                    DiagnosticCode::FfiBoundaryViolation,
                    item.span,
                    "semantic_gate.extern_owned_text_type",
                    &[("name", ext.name.to_string())],
                );
                continue;
            }
            // LG-007 (A26b2-1 Q26B2-9): an extern signature allows only what
            // `type_id_to_llvm` lowers. One diagnostic per extern; a struct by
            // value is reported earlier by the callable integrity check.
            let signature_types: Vec<crate::types::TypeId> = ext
                .params
                .iter()
                .copied()
                .chain(std::iter::once(ext.return_type))
                .collect();
            if signature_types
                .iter()
                .any(|ty| self.contains_text_array(*ty))
            {
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    item.span,
                    "semantic_gate.text_array_element_unsupported",
                    &[],
                );
            } else if let Some(bad) = signature_types
                .iter()
                .copied()
                .find(|ty| !self.is_extern_signature_type(*ty))
            {
                self.push_error(
                    DiagnosticCode::FfiBoundaryViolation,
                    item.span,
                    "semantic_gate.extern_signature_type_unsupported",
                    &[
                        ("name", ext.name.to_string()),
                        ("type", self.type_label(bad)),
                    ],
                );
            }
        }
    }

    /// Types an extern signature may use: exactly what `type_id_to_llvm` lowers.
    fn is_extern_signature_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::PrimitiveType as P;
        match self.types.resolve(id) {
            crate::types::TypeKind::Primitive(primitive) => {
                primitive.int_bits().is_some()
                    || matches!(primitive, P::Bool | P::F32 | P::F64 | P::Unit)
            }
            crate::types::TypeKind::Pointer { .. } => true,
            _ => false,
        }
    }

    /// `true` when `id` is, or wraps in an array/`Option`/`Result`, an array of
    /// owned text (LG-003). Struct fields are declaration sites of their own.
    /// Traversal is visited-set bounded, never depth-bounded: no nesting depth
    /// can make an unsupported type look supported.
    fn contains_text_array(&self, id: crate::types::TypeId) -> bool {
        let mut visited = std::collections::HashSet::new();
        self.contains_text_array_in(id, &mut visited)
    }

    fn contains_text_array_in(
        &self,
        id: crate::types::TypeId,
        visited: &mut std::collections::HashSet<crate::types::TypeId>,
    ) -> bool {
        if !visited.insert(id) {
            return false;
        }
        match self.types.resolve(id) {
            crate::types::TypeKind::Array { element, .. } => {
                self.text_capacity(*element).is_some()
                    || self.contains_text_array_in(*element, visited)
            }
            crate::types::TypeKind::Option { some } => self.contains_text_array_in(*some, visited),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_text_array_in(*ok, visited)
                    || self.contains_text_array_in(*err, visited)
            }
            _ => false,
        }
    }

    /// `true` when a value of `id` owns text at any depth (visited-set bounded).
    fn contains_owned_text(&self, id: crate::types::TypeId) -> bool {
        let mut visited = std::collections::HashSet::new();
        self.contains_owned_text_in(id, &mut visited)
    }

    fn contains_owned_text_in(
        &self,
        id: crate::types::TypeId,
        visited: &mut std::collections::HashSet<crate::types::TypeId>,
    ) -> bool {
        if !visited.insert(id) {
            return false;
        }
        match self.types.resolve(id) {
            crate::types::TypeKind::OwnedText { .. } => true,
            crate::types::TypeKind::Array { element, .. } => {
                self.contains_owned_text_in(*element, visited)
            }
            crate::types::TypeKind::Option { some } => self.contains_owned_text_in(*some, visited),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_owned_text_in(*ok, visited)
                    || self.contains_owned_text_in(*err, visited)
            }
            crate::types::TypeKind::Struct(layout) => {
                self.types.get_struct_layout(*layout).is_some_and(|layout| {
                    layout
                        .fields
                        .iter()
                        .any(|field| self.contains_owned_text_in(field.ty, visited))
                })
            }
            _ => false,
        }
    }

    /// LG-003 at one declaration site, with the real span.
    fn check_text_array_site(&mut self, ty: crate::types::TypeId, span: Span) {
        if self.contains_text_array(ty) {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "semantic_gate.text_array_element_unsupported",
                &[],
            );
        }
    }

    /// LG-003 backstop over every interned type: a text array that no
    /// declaration site reported still never reaches codegen.
    fn check_text_array_backstop(&mut self) {
        if self
            .diagnostics
            .iter()
            .any(|d| d.template() == "semantic_gate.text_array_element_unsupported")
        {
            return;
        }
        let found = (0..self.types.len()).any(|index| {
            matches!(
                self.types.get(crate::types::TypeId(index as u32)),
                Some(crate::types::TypeKind::Array { element, .. })
                    if self.text_capacity(*element).is_some()
            )
        });
        if found {
            self.push_error(
                DiagnosticCode::UnsupportedConstruct,
                Span::unknown(),
                "semantic_gate.text_array_element_unsupported",
                &[],
            );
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

    /// Capacity `N` when `id` is owned text `STR[N]`.
    fn text_capacity(&self, id: crate::types::TypeId) -> Option<u32> {
        match self.types.get(id) {
            Some(crate::types::TypeKind::OwnedText { capacity }) => Some(*capacity),
            _ => None,
        }
    }

    /// Value type used when checking `value` against `expected`. A string
    /// literal where `STR[N]` is expected is the only construction form: it
    /// is accepted as `expected` when its UTF-8 byte length fits `N`.
    fn value_type_against(
        &mut self,
        expected: crate::types::TypeId,
        value: &HirExpr,
    ) -> crate::types::TypeId {
        if let (Some(capacity), HirExprKind::Literal(crate::hir::LiteralAst::String(text))) =
            (self.text_capacity(expected), &value.kind)
        {
            self.check_text_literal_fits(text.len(), capacity, value.span);
            return expected;
        }
        if self.is_integer_type(expected) {
            // Rule A (A26b3-1): a literal-polymorphic expression takes the
            // expected integer type and each literal is range-checked there.
            if self.is_literal_polymorphic(value) {
                self.check_lpe_literals(value, expected, false);
                return expected;
            }
            // NU-3: any other integer value must have exactly the expected type.
            let actual = self.expression_effective_type(value);
            if self.is_integer_type(actual) && !self.types.is_equivalent(expected, actual) {
                self.push_implicit_integer_conversion(expected, actual, value.span);
                return expected;
            }
        }
        self.check_payload_flow(expected, value);
        self.expression_effective_type(value)
    }

    /// `Some`/`Ok`/`Err` payloads flow into the payload type of the expected
    /// `Option`/`Result` (NU-3). Only integer payload mismatches are added here;
    /// the constructor's own scalar-ABI type is judged by the caller.
    fn check_payload_flow(&mut self, expected: crate::types::TypeId, value: &HirExpr) {
        let (HirExprKind::OptionSome { value: payload }
        | HirExprKind::ResultOk { value: payload }
        | HirExprKind::ResultErr { value: payload }) = &value.kind
        else {
            return;
        };
        let target = match (&value.kind, self.types.resolve(expected)) {
            (HirExprKind::OptionSome { .. }, crate::types::TypeKind::Option { some }) => *some,
            (HirExprKind::ResultOk { .. }, crate::types::TypeKind::Result { ok, .. }) => *ok,
            (HirExprKind::ResultErr { .. }, crate::types::TypeKind::Result { err, .. }) => *err,
            _ => return,
        };
        if self.is_integer_type(target) {
            self.value_type_against(target, payload);
        }
    }

    /// Literal-polymorphic expression (A26b3-1 Q26B3-1): an unsuffixed integer
    /// literal, a negation of one, or an arithmetic/bitwise/shift operator over
    /// two of them.
    fn is_literal_polymorphic(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            // An `Unknown`-stamped literal stays a wildcard, not a literal.
            HirExprKind::Literal(LiteralAst::Integer(_)) => self.is_integer_type(expr.ty.id),
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => self.is_literal_polymorphic(inner),
            HirExprKind::Binary { left, op, right } => {
                Self::is_integer_arithmetic_op(op)
                    && self.is_literal_polymorphic(left)
                    && self.is_literal_polymorphic(right)
            }
            _ => false,
        }
    }

    fn is_integer_arithmetic_op(op: &BinaryOpAst) -> bool {
        matches!(
            op,
            BinaryOpAst::Add
                | BinaryOpAst::Sub
                | BinaryOpAst::Mul
                | BinaryOpAst::Div
                | BinaryOpAst::Mod
                | BinaryOpAst::BitAnd
                | BinaryOpAst::BitOr
                | BinaryOpAst::BitXor
                | BinaryOpAst::ShiftLeft
                | BinaryOpAst::ShiftRight
        )
    }

    /// Range-check every unsuffixed literal of a literal-polymorphic expression
    /// against the integer type `id` it took. A negation directly over a literal
    /// is folded first, so `-128` is checked as `-128`. Folded constant results
    /// are not checked (A26b3-1 Rule A item 6).
    fn check_lpe_literals(&mut self, expr: &HirExpr, id: crate::types::TypeId, negated: bool) {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => {
                record_lpe_type(id, expr);
                let value = i128::from(*value);
                let value = if negated { -value } else { value };
                self.check_integer_literal_fits(value, id, expr.span);
            }
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => {
                record_lpe_type(id, expr);
                self.check_lpe_literals(inner, id, !negated)
            }
            HirExprKind::Binary { left, right, .. } => {
                record_lpe_type(id, expr);
                self.check_lpe_literals(left, id, false);
                self.check_lpe_literals(right, id, false);
            }
            _ => {}
        }
    }

    fn push_implicit_integer_conversion(
        &mut self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
        span: Span,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.implicit_integer_conversion",
            &[
                ("expected", self.type_label(expected)),
                ("actual", self.type_label(actual)),
            ],
        );
    }

    /// Inclusive value range of an integer type.
    fn integer_range(&self, id: crate::types::TypeId) -> Option<(i128, i128)> {
        let crate::types::TypeKind::Primitive(prim) = self.types.resolve(id) else {
            return None;
        };
        let bits = prim.int_bits()?;
        Some(if prim.is_unsigned_int() {
            (0, (1i128 << bits) - 1)
        } else {
            (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
        })
    }

    fn integer_literal_fits(&self, value: i128, id: crate::types::TypeId) -> bool {
        self.integer_range(id)
            .map_or(true, |(low, high)| (low..=high).contains(&value))
    }

    fn check_integer_literal_fits(&mut self, value: i128, id: crate::types::TypeId, span: Span) {
        if !self.integer_literal_fits(value, id) {
            self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "semantic_gate.literal_out_of_range",
                &[("value", value.to_string()), ("type", self.type_label(id))],
            );
        }
    }

    /// A decimal literal must round to a finite value of its type (overflow to
    /// infinity is an error). Subnormal and underflow-to-zero results are
    /// accepted as the correctly rounded IEEE-754 value.
    fn check_float_literal_finite(
        &mut self,
        bits: u64,
        ty: crate::types::PrimitiveType,
        span: Span,
    ) {
        let finite = match ty {
            crate::types::PrimitiveType::F32 => f32::from_bits(bits as u32).is_finite(),
            _ => f64::from_bits(bits).is_finite(),
        };
        if !finite {
            let id = self.types.primitive(ty);
            self.push_error(
                DiagnosticCode::LiteralOutOfRange,
                span,
                "semantic_gate.float_literal_out_of_range",
                &[("type", self.type_label(id))],
            );
        }
    }

    fn check_text_literal_fits(&mut self, len: usize, capacity: u32, span: Span) {
        if len > capacity as usize {
            self.push_error(
                DiagnosticCode::TextLiteralExceedsCapacity,
                span,
                "semantic_gate.text_literal_exceeds_capacity",
                &[("len", len.to_string()), ("capacity", capacity.to_string())],
            );
        }
    }

    /// Typing of the `text_*` intrinsics, which are monomorphic per call site.
    fn check_text_intrinsic(&mut self, name: &str, args: &[HirExpr], span: Span) {
        let Some(spec) = text_intrinsic_spec(name) else {
            return;
        };
        if matches!(
            name,
            "text_append"
                | "text_copy"
                | "text_append_i64"
                | "text_byte_at"
                | "text_push_byte"
                | "text_slice"
        ) {
            self.check_target_runtime_failure(
                "semantic_gate.text_operation_unavailable_on_target",
                span,
                &[("name", name.to_string())],
            );
        }
        if args.len() != spec.len() {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.text_intrinsic_argument_count",
                &[
                    ("name", name.to_string()),
                    ("arity", spec.len().to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        for (idx, (arg, kind)) in args.iter().zip(spec).enumerate() {
            let params = [
                ("position", (idx + 1).to_string()),
                ("name", name.to_string()),
                ("type", self.type_label(arg.ty.id)),
            ];
            match kind {
                TextArg::Integer => {
                    if !self.is_integer_type(arg.ty.id) && !self.is_unknown_type(arg.ty.id) {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_integer",
                            &params,
                        );
                    }
                }
                TextArg::Source => {
                    if let HirExprKind::Literal(crate::hir::LiteralAst::String(text)) = &arg.kind {
                        if let Some(capacity) = self.text_capacity(args[0].ty.id) {
                            self.check_text_literal_fits(text.len(), capacity, arg.span);
                        }
                    } else if self.text_capacity(arg.ty.id).is_none() {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_owned_text",
                            &params,
                        );
                    }
                }
                TextArg::Text => {
                    if self.text_capacity(arg.ty.id).is_none() {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            arg.span,
                            "semantic_gate.text_intrinsic_argument_not_owned_text",
                            &params,
                        );
                    }
                }
            }
        }
    }

    /// Argument typing of the I/O intrinsics (RFC-B-IO IO-4, D15): a path or
    /// text argument is a string literal or owned text; `buf` is owned text
    /// (the D7 `UBAH` mode checks make it a mutable whole local).
    fn check_io_arguments(&mut self, name: &str, args: &[HirExpr], span: Span) {
        // `true` = destination buffer (owned text only), `false` = read-only text.
        let spec: &[bool] = match name {
            "file_read_text" => &[false, true],
            // The middle entry is the `I64` offset, typed separately below.
            "file_read_at" => &[false, false, true],
            "file_write_text" => &[false, false],
            "stdin_read_line" => &[true],
            _ => &[false],
        };
        if args.len() != spec.len() {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.text_intrinsic_argument_count",
                &[
                    ("name", name.to_string()),
                    ("arity", spec.len().to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        for (idx, (arg, is_buffer)) in args.iter().zip(spec).enumerate() {
            if name == "file_read_at" && idx == 1 {
                self.check_io_offset_argument(arg);
                continue;
            }
            let literal = matches!(
                &arg.kind,
                HirExprKind::Literal(crate::hir::LiteralAst::String(_))
            );
            if self.is_unknown_type(arg.ty.id) {
                continue;
            }
            if self.text_capacity(arg.ty.id).is_none() && (*is_buffer || !literal) {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    arg.span,
                    "semantic_gate.text_intrinsic_argument_not_owned_text",
                    &[
                        ("position", (idx + 1).to_string()),
                        ("name", name.to_string()),
                        ("type", self.type_label(arg.ty.id)),
                    ],
                );
            }
        }
    }

    /// IO-9: the `file_read_at` offset must have exactly type `I64`; Rule A
    /// lets a literal take it (as for a channel send).
    fn check_io_offset_argument(&mut self, arg: &HirExpr) {
        let expected = self.types.primitive(crate::types::PrimitiveType::I64);
        let actual = self.value_type_against(expected, arg);
        if !(self.types.is_equivalent(expected, actual) || self.is_unknown_type(actual)) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                arg.span,
                "semantic_gate.binding_type_mismatch",
                &[
                    ("expected", self.type_label(expected)),
                    ("actual", self.type_label(actual)),
                ],
            );
        }
    }

    /// A17-1 2.4: target class first, then the required grant. This is the
    /// only place I/O availability is decided.
    fn check_io_gate(&mut self, name: &str, span: Span) {
        match self.io_gate.check(name) {
            None => {}
            Some(IoGateViolation::UnavailableOnTarget(target)) => self.push_error(
                DiagnosticCode::IoUnavailableOnTarget,
                span,
                "semantic_gate.io_unavailable_on_target",
                &[
                    ("name", name.to_string()),
                    ("target", target.label().to_string()),
                ],
            ),
            Some(IoGateViolation::CapabilityDenied(capability)) => self.push_error(
                DiagnosticCode::IoCapabilityDenied,
                span,
                "semantic_gate.io_capability_denied",
                &[
                    ("name", name.to_string()),
                    ("capability", capability.grant_name().to_string()),
                    ("manifest_key", capability.manifest_key().to_string()),
                ],
            ),
        }
    }

    /// LG-005: `print` of owned text exists only on hosted Linux x86_64. An
    /// `Unspecified` target has no lowering and is never rejected here.
    fn check_print_owned_text_target(&mut self, args: &[HirExpr], span: Span) {
        let target = self.io_gate.target;
        if matches!(
            target,
            TargetClass::HostedLinuxX86_64 | TargetClass::Unspecified
        ) {
            return;
        }
        if args
            .iter()
            .any(|arg| self.text_capacity(arg.ty.id).is_some())
        {
            self.push_error(
                DiagnosticCode::IoUnavailableOnTarget,
                span,
                "semantic_gate.print_owned_text_unavailable_on_target",
                &[("target", target.label().to_string())],
            );
        }
    }

    /// LG-006: target classes with no defined runtime failure action. Hosted
    /// Linux x86_64 (syscall) and freestanding (`llvm.trap`) define one;
    /// `Unspecified` has no lowering, so nothing target-dependent is rejected.
    fn target_lacks_runtime_failure_action(&self) -> bool {
        matches!(
            self.io_gate.target,
            TargetClass::Wasm | TargetClass::HostedOther
        )
    }

    fn check_target_runtime_failure(
        &mut self,
        key: &'static str,
        span: Span,
        fields: &[(&'static str, String)],
    ) {
        if !self.target_lacks_runtime_failure_action() {
            return;
        }
        let mut fields = fields.to_vec();
        fields.push(("target", self.io_gate.target.label().to_string()));
        self.push_error(
            DiagnosticCode::RuntimeFailureUnavailableOnTarget,
            span,
            key,
            &fields,
        );
    }

    /// Typing of `array_len(a)` (AR-3): exactly one argument that is a local
    /// fixed array whose elements are not owned text (FUT-29 keeps text
    /// element arrays rejected). The length is the compile-time constant `N`.
    fn check_array_len(&mut self, args: &[HirExpr], span: Span) {
        if args.len() != 1 {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.function_argument_count_mismatch",
                &[
                    ("name", "array_len".to_string()),
                    ("expected", "1".to_string()),
                    ("got", args.len().to_string()),
                ],
            );
            return;
        }
        let arg = &args[0];
        if self.is_unknown_type(arg.ty.id) {
            return;
        }
        if !self.is_supported_index_base(arg) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                arg.span,
                "semantic_gate.index_base_not_local_array",
                &[("base", self.type_label(arg.ty.id))],
            );
            return;
        }
        if let crate::types::TypeKind::Array { element, .. } = self.types.resolve(arg.ty.id) {
            if self.text_capacity(*element).is_some() {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    arg.span,
                    "semantic_gate.function_argument_type_mismatch",
                    &[
                        ("name", "array_len".to_string()),
                        ("position", "1".to_string()),
                        ("expected", label::FIXED_ARRAY_NON_TEXT.to_string()),
                        ("actual", self.type_label(arg.ty.id)),
                    ],
                );
            }
        }
    }

    /// Fail closed on missing, duplicate, stale, inconsistent, or
    /// provenance-invalid frozen callable metadata before any other semantic
    /// check (and therefore before any LLVM construction) runs.
    fn check_callable_metadata_integrity(&mut self, lowered: &LoweredModule) {
        let signatures = &lowered.callable_signatures;

        let mut declarations: HashMap<&str, Vec<HirCallableKind>> = HashMap::new();
        for item in &lowered.module.items {
            let declared = match &item.node {
                HirItem::Function(function) => {
                    Some((function.name.as_str(), HirCallableKind::Function))
                }
                HirItem::Struct(decl) => Some((decl.name.as_str(), HirCallableKind::Constructor)),
                HirItem::ExternFunction(ext) => {
                    Some((ext.name.as_str(), HirCallableKind::UserExtern))
                }
                HirItem::Enum(_) => None,
            };
            if let Some((name, kind)) = declared {
                declarations.entry(name).or_default().push(kind);
            }
        }

        // Table-level integrity: exact identity keys, unique names, coherent
        // shapes, canonical builtins, and no metadata without a declaration.
        let mut by_name: HashMap<&str, CallableId> = HashMap::new();
        let mut keys: Vec<&CallableId> = signatures.keys().collect();
        keys.sort_by_key(|id| id.0);
        for key in keys {
            let signature = &signatures[key];
            if *key != signature.callable {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_key_mismatch",
                    &[
                        ("key", format!("{key:?}")),
                        ("identity", format!("{:?}", signature.callable)),
                    ],
                );
            }
            if signature.params.len() != signature.param_enums.len() {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_param_enum_count",
                    &[
                        ("name", signature.name.to_string()),
                        ("param_count", signature.params.len().to_string()),
                        ("enum_count", signature.param_enums.len().to_string()),
                    ],
                );
            }
            // A missing mode reads as `Let`; only user functions may declare others.
            if signature.kind != HirCallableKind::Function
                && !(signature.kind == HirCallableKind::Builtin
                    && (text_intrinsic_spec(&signature.name).is_some()
                        || io_intrinsic_capability(&signature.name).is_some()
                        || signature.name == "array_len"))
                && signature
                    .param_modes
                    .iter()
                    .any(|mode| *mode != crate::ast::ParamMode::Let)
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_param_modes_inconsistent",
                    &[("name", signature.name.to_string())],
                );
            }
            if let Some(previous) = by_name.insert(signature.name.as_str(), *key) {
                if previous != *key {
                    self.push_callable_metadata_error(
                        Span::unknown(),
                        "semantic_gate.callable_metadata_duplicate_identity",
                        &[("name", signature.name.to_string())],
                    );
                }
            }
            if signature.kind == HirCallableKind::Builtin {
                let provenance_matches = lowered
                    .builtin_provenance
                    .get(&signature.name)
                    .is_some_and(|callable| callable == key);
                if !provenance_matches || !self.is_canonical_builtin_signature(signature) {
                    self.push_callable_metadata_error(
                        Span::unknown(),
                        "semantic_gate.callable_builtin_invalid_shape",
                        &[("name", signature.name.to_string())],
                    );
                }
            } else if !declarations
                .get(signature.name.as_str())
                .is_some_and(|kinds| kinds.contains(&signature.kind))
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_without_declaration",
                    &[("name", signature.name.to_string())],
                );
            }
        }
        let mut provenance: Vec<(&String, &CallableId)> =
            lowered.builtin_provenance.iter().collect();
        provenance.sort_by_key(|(name, _)| *name);
        for (name, callable) in provenance {
            if !matches!(
                signatures.get(callable),
                Some(signature)
                    if signature.kind == HirCallableKind::Builtin && signature.name == *name
            ) {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_builtin_provenance_invalid",
                    &[("name", name.to_string())],
                );
            }
        }

        // Declaration-level integrity: every callable declaration is bound to
        // exactly one frozen signature of the same kind, name, and shape.
        // Functions and user externs carry their exact CallableId and are
        // indexed by it; struct declarations carry none, so their constructor
        // is verified through the unique-name table established above. Names
        // that are declared more than once are reported as DuplicateDefinition.
        for item in &lowered.module.items {
            let (name, kind, exact_id) = match &item.node {
                HirItem::Function(function) => (
                    function.name.as_str(),
                    HirCallableKind::Function,
                    Some(function.callable),
                ),
                HirItem::Struct(decl) => (decl.name.as_str(), HirCallableKind::Constructor, None),
                HirItem::ExternFunction(ext) => (
                    ext.name.as_str(),
                    HirCallableKind::UserExtern,
                    Some(ext.callable),
                ),
                HirItem::Enum(_) => continue,
            };
            let indexed = match exact_id {
                Some(callable) => signatures.get(&callable),
                None => by_name
                    .get(name)
                    .and_then(|callable| signatures.get(callable)),
            };
            let signature = indexed.filter(|signature| {
                signature.kind == kind
                    && signature.name == name
                    && exact_id.is_none_or(|id| id == signature.callable)
            });
            let Some(signature) = signature else {
                self.push_callable_metadata_error(
                    item.span,
                    "semantic_gate.callable_metadata_missing_or_inconsistent",
                    &[("name", name.to_string())],
                );
                continue;
            };
            if declarations.get(name).is_some_and(|kinds| kinds.len() > 1) {
                continue;
            }
            // Frozen enum annotations must equal the declaration-side
            // annotations carried by HIR (read from the AST, independently of
            // the frozen metadata). Parameters/fields are compared before the
            // return; both precede the shape check below.
            match &item.node {
                HirItem::Function(function) => {
                    if signature.param_enums != function.declaration_param_enums {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_param_enums_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    let declared: Vec<_> = function.params.iter().map(|param| param.mode).collect();
                    let width = signature.param_modes.len().max(declared.len());
                    if (0..width).any(|idx| {
                        signature.param_modes.get(idx).copied().unwrap_or_default()
                            != declared.get(idx).copied().unwrap_or_default()
                    }) {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_param_modes_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    if signature.return_enum != function.declaration_return_enum {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_return_enum_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                }
                HirItem::Struct(decl) => {
                    if signature.param_enums != decl.declaration_field_enums {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_constructor_field_enums_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    // A constructor returns its struct, never an enum.
                    if signature.return_enum.is_some() {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_constructor_return_enum_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                }
                HirItem::ExternFunction(_) | HirItem::Enum(_) => {}
            }
            let expected_value_use = |return_type| {
                if self.is_unit_type(return_type) {
                    HirCallableValueUse::StatementOnly
                } else {
                    HirCallableValueUse::Value
                }
            };
            let shape_matches = match &item.node {
                HirItem::Function(function) => {
                    signature.params
                        == function
                            .params
                            .iter()
                            .map(|param| param.ty.id)
                            .collect::<Vec<_>>()
                        && signature.return_type == function.return_type.id
                        && !signature.is_variadic
                        && signature.value_use == expected_value_use(function.return_type.id)
                }
                HirItem::Struct(decl) => {
                    signature.params
                        == decl
                            .fields
                            .iter()
                            .map(|field| field.ty.id)
                            .collect::<Vec<_>>()
                        && self.is_canonical_constructor_return(&decl.name, signature.return_type)
                        && !signature.is_variadic
                        && signature.value_use == HirCallableValueUse::Value
                }
                HirItem::ExternFunction(ext) => {
                    signature.params == ext.params
                        && signature.return_type == ext.return_type
                        && signature.is_variadic == ext.is_variadic
                        && signature.value_use == expected_value_use(ext.return_type)
                }
                HirItem::Enum(_) => true,
            };
            if !shape_matches {
                self.push_callable_metadata_error(
                    item.span,
                    "semantic_gate.callable_shape_mismatch",
                    &[("name", name.to_string())],
                );
            }
            // Struct-by-value FFI signatures have no supported foreign ABI;
            // reject them here rather than failing inside LLVM construction.
            if signature.kind == HirCallableKind::UserExtern {
                let struct_typed = signature
                    .params
                    .iter()
                    .chain(std::iter::once(&signature.return_type))
                    .any(|ty| {
                        matches!(self.types.get(*ty), Some(crate::types::TypeKind::Struct(_)))
                    });
                let uses_text = signature
                    .params
                    .iter()
                    .chain(std::iter::once(&signature.return_type))
                    .any(|ty| self.text_capacity(*ty).is_some());
                // Q26B2-9 precedence: owned text is reported first, by
                // `check_owned_text_declarations`.
                if struct_typed && !uses_text {
                    self.push_error(
                        DiagnosticCode::FfiBoundaryViolation,
                        item.span,
                        "semantic_gate.extern_struct_by_value",
                        &[("name", name.to_string())],
                    );
                }
            }
        }

        // Reference-level integrity: every call and spawn target resolves to
        // frozen metadata, and call result stamps are not stale.
        for item in &lowered.module.items {
            if let HirItem::Function(function) = &item.node {
                self.check_callable_references_in_block(&function.body, signatures);
            }
        }
    }

    /// A struct constructor returns exactly the struct type of its own
    /// declaration: the interned `Struct` kind of the layout registered under
    /// that name (the identity lowering assigned). Unknown or out-of-range
    /// type ids never match.
    fn is_canonical_constructor_return(&self, struct_name: &str, return_type: TypeId) -> bool {
        let Some((layout, _)) = self.types.find_struct_by_name(struct_name) else {
            return false;
        };
        matches!(
            self.types.get(return_type),
            Some(crate::types::TypeKind::Struct(id)) if *id == layout
        )
    }

    fn is_canonical_builtin_signature(&self, signature: &HirCallableSignature) -> bool {
        let ids = self.types.primitive_ids();
        let shape = |return_type, value_use| {
            signature.return_type == return_type
                && signature.return_enum.is_none()
                && signature.value_use == value_use
                && signature.param_enums.iter().all(Option::is_none)
        };
        let common = shape(ids.unit, HirCallableValueUse::StatementOnly);
        let text_intrinsic = |modes: &[crate::ast::ParamMode]| {
            signature.params.is_empty()
                && signature.is_variadic
                && signature.param_modes.as_slice() == modes
        };
        use crate::ast::ParamMode;
        match signature.name.as_str() {
            "text_len" | "array_len" => {
                return shape(ids.i64_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_eq" => {
                return shape(ids.bool_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_byte_at" | "text_scalar_count" => {
                return shape(ids.i64_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_append" | "text_copy" | "text_push_byte" | "text_append_i64" => {
                return common && text_intrinsic(&[ParamMode::Inout, ParamMode::Let])
            }
            "text_clear" => return common && text_intrinsic(&[ParamMode::Inout]),
            "text_slice" => {
                return common
                    && text_intrinsic(&[
                        ParamMode::Inout,
                        ParamMode::Let,
                        ParamMode::Let,
                        ParamMode::Let,
                    ])
            }
            "file_exists" => {
                return shape(ids.bool_, HirCallableValueUse::Value)
                    && text_intrinsic(&[ParamMode::Let])
            }
            "file_read_text" | "file_read_at" | "file_write_text" | "stdin_read_line"
            | "stdout_write" | "stderr_write" => {
                let modes: &[ParamMode] = match signature.name.as_str() {
                    "file_read_text" => &[ParamMode::Let, ParamMode::Inout],
                    "file_read_at" => &[ParamMode::Let, ParamMode::Let, ParamMode::Inout],
                    "file_write_text" => &[ParamMode::Let, ParamMode::Let],
                    "stdin_read_line" => &[ParamMode::Inout],
                    _ => &[ParamMode::Let],
                };
                // The return type is the built-in `Result<I64, IoError>` instance.
                // A program without an I/O call has no instance; the callable
                // then keeps its `I64` placeholder, which nothing can reference.
                let returns_result = match self
                    .types
                    .find_struct_by_name(crate::hir::IO_RESULT_INSTANCE)
                {
                    Some((layout, _)) => matches!(
                        self.types.get(signature.return_type),
                        Some(crate::types::TypeKind::Struct(id)) if *id == layout
                    ),
                    None => signature.return_type == ids.i64_,
                };
                return returns_result
                    && signature.return_enum.is_none()
                    && signature.value_use == HirCallableValueUse::Value
                    && signature.param_enums.iter().all(Option::is_none)
                    && text_intrinsic(modes);
            }
            _ => {}
        }
        common
            && match signature.name.as_str() {
                "print" => signature.params.is_empty() && signature.is_variadic,
                "logicodex_sleep" => signature.params == [ids.i64_] && !signature.is_variadic,
                "logicodex_yield" => signature.params.is_empty() && !signature.is_variadic,
                _ => false,
            }
    }

    fn check_callable_references_in_block(
        &mut self,
        block: &HirBlock,
        signatures: &CallableSignatures,
    ) {
        for stmt in &block.statements {
            match &stmt.node {
                HirStmt::Let { value, .. } => {
                    if let Some(value) = value {
                        self.check_callable_references_in_expr(value, signatures);
                    }
                }
                HirStmt::Assign { target, value } => {
                    self.check_callable_references_in_expr(target, signatures);
                    self.check_callable_references_in_expr(value, signatures);
                }
                HirStmt::If {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.check_callable_references_in_expr(condition, signatures);
                    self.check_callable_references_in_block(then_branch, signatures);
                    if let Some(else_branch) = else_branch {
                        self.check_callable_references_in_block(else_branch, signatures);
                    }
                }
                HirStmt::While { condition, body } => {
                    self.check_callable_references_in_expr(condition, signatures);
                    self.check_callable_references_in_block(body, signatures);
                }
                HirStmt::Loop { body }
                | HirStmt::UnsafeBlock(body)
                | HirStmt::HardwareZone(body) => {
                    self.check_callable_references_in_block(body, signatures);
                }
                HirStmt::Expr(expr) | HirStmt::Return(Some(expr)) => {
                    self.check_callable_references_in_expr(expr, signatures);
                }
                HirStmt::Break { .. }
                | HirStmt::Continue { .. }
                | HirStmt::HardwareDecl { .. }
                | HirStmt::Return(None) => {}
            }
        }
    }

    fn check_callable_references_in_expr(
        &mut self,
        expr: &HirExpr,
        signatures: &CallableSignatures,
    ) {
        match &expr.kind {
            HirExprKind::Call { callee, args } => {
                match signatures.get(callee) {
                    None => self.push_missing_callable_metadata(*callee, expr.span),
                    Some(signature) if expr.ty.id != signature.return_type => {
                        let name = signature.name.clone();
                        self.push_callable_metadata_error(expr.span, "semantic_gate.callable_result_stamp_mismatch", &[("name", name.to_string())]);
                    }
                    Some(_) => {}
                }
                for arg in args {
                    self.check_callable_references_in_expr(arg, signatures);
                }
            }
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => {
                self.check_spawn_target(actor_name, *actor_callable, args, expr.span, signatures);
                for arg in args {
                    self.check_callable_references_in_expr(arg, signatures);
                }
            }
            HirExprKind::Binary { left, right, .. } => {
                self.check_callable_references_in_expr(left, signatures);
                self.check_callable_references_in_expr(right, signatures);
            }
            HirExprKind::Unary { expr: inner, .. }
            | HirExprKind::Cast { expr: inner, .. }
            | HirExprKind::Field { base: inner, .. }
            | HirExprKind::ResultOk { value: inner }
            | HirExprKind::ResultErr { value: inner }
            | HirExprKind::OptionSome { value: inner }
            | HirExprKind::ChannelCreate { capacity: inner }
            | HirExprKind::ChannelRecv { channel: inner }
            | HirExprKind::ChannelTrySend {
                channel_name: _,
                value: inner,
            }
            | HirExprKind::Sleep { duration_ms: inner }
            | HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms: inner,
            } => self.check_callable_references_in_expr(inner, signatures),
            HirExprKind::Index { base, index } => {
                self.check_callable_references_in_expr(base, signatures);
                self.check_callable_references_in_expr(index, signatures);
            }
            HirExprKind::ArrayLiteral { elements } => {
                for element in elements {
                    self.check_callable_references_in_expr(element, signatures);
                }
            }
            HirExprKind::ChannelSend { channel, value } => {
                self.check_callable_references_in_expr(channel, signatures);
                self.check_callable_references_in_expr(value, signatures);
            }
            HirExprKind::Literal(_)
            | HirExprKind::Local(_)
            | HirExprKind::Global(_)
            // No expression-bearing fields: every field is bound explicitly
            // so a future expression operand fails to compile until covered.
            | HirExprKind::OptionNone
            | HirExprKind::Join { actor_name: _ }
            | HirExprKind::ChannelTryRecv { channel_name: _ }
            | HirExprKind::Yield => {}
        }
    }

    /// A spawn resolves only through the exact actor CallableId it carries,
    /// which must index the frozen Function `__actor_<name>` whose shape
    /// accepts the spawn arguments and returns Unit.
    fn check_spawn_target(
        &mut self,
        actor_name: &str,
        actor_callable: CallableId,
        args: &[HirExpr],
        span: Span,
        signatures: &CallableSignatures,
    ) {
        let actor_symbol = format!("__actor_{actor_name}");
        let Some(signature) = signatures.get(&actor_callable) else {
            self.push_callable_metadata_error(
                span,
                "semantic_gate.actor_callable_missing",
                &[
                    ("actor_callable", format!("{actor_callable:?}")),
                    ("actor_name", actor_name.to_string()),
                ],
            );
            return;
        };
        let unit = self.types.primitive_ids().unit;
        let shape_matches = signature.callable == actor_callable
            && signature.kind == HirCallableKind::Function
            && signature.name == actor_symbol
            && signature.params.len() == args.len()
            && signature
                .params
                .iter()
                .zip(args)
                .all(|(expected, actual)| *expected == actual.ty.id)
            && signature.return_type == unit
            && !signature.is_variadic
            && signature.value_use == HirCallableValueUse::StatementOnly;
        if !shape_matches {
            self.push_callable_metadata_error(
                span,
                "semantic_gate.actor_callable_shape_mismatch",
                &[
                    ("actor_name", actor_name.to_string()),
                    ("actor_callable", format!("{actor_callable:?}")),
                ],
            );
        }
    }

    /// BND-1 (A26b1-1): only a scalar passed by value may cross a thread
    /// boundary. Channels carry an i64 payload and a spawn packs its arguments
    /// into an i64 context buffer, so any aggregate or owned text would cross
    /// as an address into the sender's stack. Affine first: one diagnostic per
    /// offending value.
    fn check_thread_boundary(&mut self, value: &HirExpr, boundary: &'static str) {
        let id = value.ty.id;
        if self.contains_affine(id) {
            self.push_error(
                DiagnosticCode::AffineAcrossActorBoundary,
                value.span,
                "semantic_gate.affine_across_actor_boundary",
                &[
                    ("type", self.type_label(id)),
                    ("boundary", boundary.to_string()),
                ],
            );
        } else if !self.is_boundary_scalar(id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                value.span,
                "semantic_gate.non_scalar_across_actor_boundary",
                &[
                    ("type", self.type_label(id)),
                    ("boundary", boundary.to_string()),
                ],
            );
        }
    }

    /// A26b4-1: Stage B channels carry `I64` only (runtime ABI is `int64`), so a
    /// sent value must have exactly type `I64`; Rule A lets a literal take it.
    fn check_channel_send_value(&mut self, value: &HirExpr) {
        let expected = self.types.primitive(crate::types::PrimitiveType::I64);
        let actual = self.value_type_against(expected, value);
        // Exactly `I64`: the transitional `Option`/`Result` scalar-ABI
        // compatibility of ordinary bindings does not apply to a channel send.
        if !(self.types.is_equivalent(expected, actual) || self.is_unknown_type(actual)) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                value.span,
                "semantic_gate.binding_type_mismatch",
                &[
                    ("expected", self.type_label(expected)),
                    ("actual", self.type_label(actual)),
                ],
            );
        }
    }

    /// A26b4-1/A26b4-3: `try_send` and `try_recv` have no runtime backend in
    /// Stage B (FUT, Stage C actor runtime). `timeout_recv` is rejected earlier,
    /// in HIR, as `hir.function_not_found` (F-CHAN-TIMEOUT-001).
    fn push_channel_operation_unavailable(&mut self, op: &str, span: Span) {
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.channel_operation_unavailable",
            &[("op", op.to_string())],
        );
    }

    /// Affine type, or an `Option`/`Result` instance that wraps one.
    fn contains_affine(&self, id: crate::types::TypeId) -> bool {
        match self.types.resolve(id) {
            crate::types::TypeKind::Option { some } => self.contains_affine(*some),
            crate::types::TypeKind::Result { ok, err } => {
                self.contains_affine(*ok) || self.contains_affine(*err)
            }
            _ => self.is_affine_type(id),
        }
    }

    /// BND-1 scalar set: integers, `Bool`, `F32`, `F64` (a channel handle is an
    /// `I64`), `Option<I64>` and `Result<I64, I64>`.
    fn is_boundary_scalar(&self, id: crate::types::TypeId) -> bool {
        use crate::types::PrimitiveType as P;
        match self.types.resolve(id) {
            crate::types::TypeKind::Primitive(primitive) => {
                !matches!(primitive, P::String | P::Unit)
            }
            _ => self.is_option_result_i64_scalar_abi(id),
        }
    }

    fn push_missing_callable_metadata(&mut self, callee: CallableId, span: Span) {
        self.push_callable_metadata_error(
            span,
            "semantic_gate.callable_metadata_missing_reference",
            &[("callee", format!("{callee:?}"))],
        );
    }

    fn push_callable_metadata_error(
        &mut self,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.push_error(DiagnosticCode::CallableMetadataIntegrity, span, id, fields);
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
            HirItem::Enum(_) | HirItem::ExternFunction(_) => {}
        }
    }

    /// LG-001 (A26b2-1 Q26B2-1): a fixed array whose elements own text cannot
    /// be passed or returned by value; `UBAH`/`INOUT` stays available.
    fn check_affine_array_by_value(&mut self, ty: crate::types::TypeId, span: Span) {
        if !matches!(self.types.resolve(ty), crate::types::TypeKind::Array { .. })
            || self.contains_text_array(ty)
            || !self.contains_owned_text(ty)
        {
            return;
        }
        self.push_error(
            DiagnosticCode::UnsupportedConstruct,
            span,
            "semantic_gate.affine_array_by_value_unsupported",
            &[("type", self.type_label(ty))],
        );
    }

    /// D13: a generic function is checked at every concrete instance (HIR
    /// names an instance `generic<Args>`). A use-after-move inside an instance
    /// whose signature is affine means the generic body copies `T`; it is
    /// reported as `GenericAffineCopy`, naming the instance and the generic.
    /// The same body passes at a Copy instance because nothing moves there.
    fn check_generic_affine_copy(&mut self, function: &crate::hir::HirFunction, first: usize) {
        let Some((generic, _)) = function.name.split_once('<') else {
            return;
        };
        let affine_signature = function
            .params
            .iter()
            .any(|param| self.is_affine_type(param.ty.id))
            || self.is_affine_type(function.return_type.id);
        if !affine_signature {
            return;
        }
        for index in first..self.diagnostics.len() {
            let copied = matches!(
                self.diagnostics[index].code,
                DiagnosticCode::UseAfterMove | DiagnosticCode::MoveFromMaybeMovedValue
            );
            if copied {
                let previous = &self.diagnostics[index];
                let mut diagnostic = Diagnostic::from_catalog(
                    DiagnosticCode::GenericAffineCopy,
                    previous.severity,
                    "semantic_gate.generic_affine_copy",
                    vec![
                        ("instance", function.name.clone()),
                        ("generic", generic.to_string()),
                    ],
                    previous.primary_span,
                );
                diagnostic.notes = previous.notes.clone();
                self.diagnostics[index] = diagnostic;
            }
        }
    }

    fn check_struct_declaration(&mut self, struct_decl: &crate::hir::HirStructDecl, span: Span) {
        let mut seen_fields = std::collections::BTreeSet::new();

        // LG-004: codegen routes these constructor names to the Raylib packed
        // layouts, so a user struct of the same name would silently miscompile.
        if crate::ffi::raylib::is_struct_constructor(&struct_decl.name) {
            self.push_error(
                DiagnosticCode::DuplicateDefinition,
                span,
                "semantic_gate.struct_name_reserved",
                &[("name", struct_decl.name.to_string())],
            );
        }

        for field in &struct_decl.fields {
            self.check_text_array_site(field.ty.id, span);
            if !seen_fields.insert(field.name.clone()) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    "semantic_gate.struct_field_duplicate",
                    &[
                        ("field", field.name.to_string()),
                        ("struct", struct_decl.name.to_string()),
                    ],
                );
            }

            if self.is_unknown_type(field.ty.id) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    "semantic_gate.struct_field_unknown_type",
                    &[
                        ("struct", struct_decl.name.to_string()),
                        ("field", field.name.to_string()),
                    ],
                );
                continue;
            }

            match self.types.resolve(field.ty.id) {
                crate::types::TypeKind::Struct(layout_id) => {
                    if let Some(layout) = self.types.get_struct_layout(*layout_id) {
                        if layout.name == struct_decl.name {
                            self.push_error(
                                DiagnosticCode::LayoutError,
                                span,
                                "semantic_gate.struct_recursive_field",
                                &[
                                    ("struct", struct_decl.name.to_string()),
                                    ("field", field.name.to_string()),
                                ],
                            );
                        }
                    }
                }
                crate::types::TypeKind::Never => {
                    self.push_error(
                        DiagnosticCode::LayoutError,
                        span,
                        "semantic_gate.struct_field_never",
                        &[
                            ("struct", struct_decl.name.to_string()),
                            ("field", field.name.to_string()),
                        ],
                    );
                }
                _ => {}
            }
        }
    }

    fn check_missing_return(
        &mut self,
        return_type: crate::types::TypeId,
        body: &HirBlock,
        span: Span,
    ) {
        if self.is_unit_type(return_type) || self.is_unknown_type(return_type) {
            return;
        }

        if self.block_definitely_returns(body) {
            return;
        }

        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.missing_return_path",
            &[("type", self.type_label(return_type))],
        );
    }

    fn block_definitely_returns(&self, block: &HirBlock) -> bool {
        // P0 fail-fast policy: only explicit return/control-flow returns satisfy
        // a non-Unit function return obligation. Tail expressions are still HIR
        // `Expr` statements and codegen discards their value; treating them as
        // returns would silently reach codegen's implicit return-zero fallback.
        self.block_definitely_returns_with_tail_values(block, false)
    }

    fn block_definitely_returns_with_tail_values(
        &self,
        block: &HirBlock,
        tail_values_allowed: bool,
    ) -> bool {
        let last_index = block.statements.len().saturating_sub(1);
        block.statements.iter().enumerate().any(|(idx, stmt)| {
            self.statement_definitely_returns(&stmt.node, tail_values_allowed && idx == last_index)
        })
    }

    fn statement_definitely_returns(&self, stmt: &HirStmt, tail_value_position: bool) -> bool {
        match stmt {
            HirStmt::Return(_) => true,
            HirStmt::Expr(expr) if tail_value_position => {
                self.tail_expr_returns_current_function(expr)
            }
            HirStmt::If {
                then_branch,
                else_branch: None,
                control_origin: crate::hir::HirControlOrigin::LoweredExhaustiveMatch,
                ..
            } => self.block_definitely_returns_with_tail_values(then_branch, tail_value_position),
            HirStmt::If {
                then_branch,
                else_branch: Some(else_branch),
                ..
            } => {
                self.block_definitely_returns_with_tail_values(then_branch, tail_value_position)
                    && self
                        .block_definitely_returns_with_tail_values(else_branch, tail_value_position)
            }
            HirStmt::UnsafeBlock(block) | HirStmt::HardwareZone(block) => {
                self.block_definitely_returns_with_tail_values(block, tail_value_position)
            }
            // Conservative P0: loops are not treated as guaranteed-return yet.
            // Full control-flow graph / divergence analysis is a later pass.
            _ => false,
        }
    }

    fn tail_expr_returns_current_function(&self, expr: &HirExpr) -> bool {
        let Some(expected) = self.current_return_type else {
            return false;
        };

        if self.is_unit_type(expected) || self.is_unknown_type(expected) {
            return false;
        }

        self.types_compatible(expected, self.expression_effective_type(expr))
    }

    fn check_block(&mut self, block: &HirBlock, signatures: &CallableSignatures) -> AffineFlow {
        let mut flow = AffineFlow::default();
        for stmt in &block.statements {
            if flow.terminated {
                // Unreachable after break/continue/return: still type-checked,
                // but with affine state masked so it has no affine effect.
                let saved = std::mem::take(&mut self.affine_states);
                self.check_statement(stmt, signatures);
                self.affine_states = saved;
                continue;
            }
            let mut stmt_flow = self.check_statement(stmt, signatures);
            flow.absorb_exits(&mut stmt_flow);
            flow.terminated = stmt_flow.terminated;
        }
        flow
    }

    fn check_statement(
        &mut self,
        stmt: &Spanned<HirStmt>,
        signatures: &CallableSignatures,
    ) -> AffineFlow {
        let mut flow = AffineFlow::default();
        match &stmt.node {
            HirStmt::Let { local, ty, value } => {
                if self.is_affine_type(ty.id) {
                    self.affine_states.insert(*local, AffineState::Owned);
                }
                self.check_text_array_site(ty.id, stmt.span);
                if let Some(value) = value {
                    if matches!(value.kind, HirExprKind::ArrayLiteral { .. }) {
                        // The typed local initializer is the one position codegen lowers.
                        self.check_array_literal(value, signatures);
                    } else {
                        self.check_expression(value, signatures);
                    }
                    if self.is_affine_type(ty.id) {
                        self.consume_local_source(value, Some(*local));
                    }
                    if !self.is_unit_type(ty.id) {
                        self.check_call_result_used_as_value(
                            value, stmt.span, "binding", signatures,
                        );
                    }
                    let actual = self.value_type_against(ty.id, value);
                    if !self.types_compatible(ty.id, actual) {
                        self.push_error(
                            DiagnosticCode::TypeMismatch,
                            stmt.span,
                            "semantic_gate.binding_type_mismatch",
                            &[
                                ("expected", self.type_label(ty.id)),
                                ("actual", self.type_label(actual)),
                            ],
                        );
                    }
                }
            }
            HirStmt::Assign { target, value } => {
                // A whole-local target is a (re)initialization, not a read.
                if !matches!(target.kind, HirExprKind::Local(_)) {
                    self.check_expression(target, signatures);
                }
                self.check_expression(value, signatures);
                self.check_assignment_target(target, target.span);
                if let HirExprKind::Local(dest) = target.kind {
                    if self.is_affine_type(target.ty.id) {
                        match self.affine_states.get(&dest) {
                            Some(AffineState::Borrowed) => self.push_move_out_of_borrowed(
                                stmt.span,
                                "semantic_gate.borrowed_param_reassigned",
                            ),
                            // An `inout` parameter is rewritten in place and
                            // stays borrowed.
                            Some(AffineState::BorrowedMut) => {}
                            _ => {
                                self.affine_states.insert(dest, AffineState::Owned);
                            }
                        }
                        self.consume_local_source(value, Some(dest));
                    }
                } else if self.is_affine_type(value.ty.id) {
                    // Storing an affine local into a field or element moves it.
                    self.consume_local_source(value, None);
                }
                let value_ty = self.value_type_against(target.ty.id, value);
                if !self.types_compatible(target.ty.id, value_ty) {
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        stmt.span,
                        "semantic_gate.assignment_type_mismatch",
                        &[
                            ("expected", self.type_label(target.ty.id)),
                            ("actual", self.type_label(value_ty)),
                        ],
                    );
                }
            }
            HirStmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.check_expression(condition, signatures);
                self.check_condition_type(condition, condition.span, "if");
                let before = self.affine_states.clone();
                let mut then_flow = self.check_block(then_branch, signatures);
                let after_then = std::mem::replace(&mut self.affine_states, before.clone());
                // Missing else: the else path is the pre-branch state.
                let mut else_flow = AffineFlow::default();
                if let Some(else_branch) = else_branch {
                    else_flow = self.check_block(else_branch, signatures);
                }
                let after_else = std::mem::take(&mut self.affine_states);
                // Terminated branches do not contribute their post-state.
                let live: Vec<&AffineStates> = [
                    (!then_flow.terminated).then_some(&after_then),
                    (!else_flow.terminated).then_some(&after_else),
                ]
                .into_iter()
                .flatten()
                .collect();
                self.affine_states = Self::join_reachable(&before, &live);
                flow.terminated = live.is_empty();
                flow.absorb_exits(&mut then_flow);
                flow.absorb_exits(&mut else_flow);
            }
            HirStmt::While { condition, body } => {
                self.check_expression(condition, signatures);
                self.check_condition_type(condition, stmt.span, "while");
                flow.terminated = self.check_loop_body(body, signatures, true);
            }
            HirStmt::Loop { body } => {
                flow.terminated = self.check_loop_body(body, signatures, false);
            }
            HirStmt::Break { .. } | HirStmt::Continue { .. } if self.loop_depth == 0 => {
                self.push_error(
                    DiagnosticCode::UnsafeBoundaryViolation,
                    stmt.span,
                    "semantic_gate.loop_control_outside_loop",
                    &[],
                );
                flow.terminated = true;
            }
            HirStmt::Break { .. } => {
                flow.breaks.push(self.affine_states.clone());
                flow.terminated = true;
            }
            HirStmt::Continue { .. } => {
                flow.continues.push(self.affine_states.clone());
                flow.terminated = true;
            }
            HirStmt::UnsafeBlock(block) => {
                let previous = self.safety_context;
                self.safety_context = SafetyContext::Unsafe;
                flow = self.check_block(block, signatures);
                self.safety_context = previous;
            }
            HirStmt::HardwareZone(block) => {
                // MMIO zone: inherently unsafe context (volatile hardware access).
                let previous = self.safety_context;
                self.safety_context = SafetyContext::Unsafe;
                flow = self.check_block(block, signatures);
                self.safety_context = previous;
            }
            HirStmt::HardwareDecl { .. } => {
                // Hardware register declaration: no sub-expressions to check.
            }
            HirStmt::Expr(expr) => self.check_expression(expr, signatures),
            HirStmt::Return(expr) => {
                flow.terminated = true;
                match expr {
                    Some(expr) => {
                        self.check_expression(expr, signatures);
                        if let HirExprKind::Local(local) = expr.kind {
                            if self.is_borrowed_param(local) {
                                self.push_move_out_of_borrowed(
                                    expr.span,
                                    "semantic_gate.borrowed_param_returned",
                                );
                            }
                        } else {
                            self.consume_local_source(expr, None);
                        }
                        if let Some(expected) = self.current_return_type {
                            if !self.is_unit_type(expected) {
                                self.check_call_result_used_as_value(
                                    expr, stmt.span, "return", signatures,
                                );
                            }
                            let actual = self.value_type_against(expected, expr);
                            // A Unit function returning a value owns one
                            // Unit-specific diagnostic; the generic mismatch below
                            // would only duplicate it.
                            let unit_return_value =
                                self.is_unit_type(expected) && !self.is_unit_type(actual);

                            if unit_return_value {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.unit_function_returns_value",
                                    &[("type", self.type_label(actual))],
                                );
                            }

                            if self.is_unknown_type(expected) || self.is_unknown_type(actual) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_type_unknown",
                                    &[],
                                );
                            }

                            if !unit_return_value && !self.types_compatible(expected, actual) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_type_mismatch",
                                    &[
                                        ("expected", self.type_label(expected)),
                                        ("actual", self.type_label(actual)),
                                    ],
                                );
                            }
                        }
                    }
                    None => {
                        if let Some(expected) = self.current_return_type {
                            if !self.is_unit_type(expected) && !self.is_unknown_type(expected) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "semantic_gate.return_requires_value",
                                    &[("expected", self.type_label(expected))],
                                );
                            }
                        }
                    }
                }
            }
        }
        flow
    }

    fn is_affine_type(&self, id: crate::types::TypeId) -> bool {
        self.ownership_class(id) == OwnershipClass::Affine
    }

    /// Ownership classification (M13 D5). Every currently representable type
    /// is `Copy`: affine ownership starts with D8 `STR[N]`. Aggregates inherit
    /// affinity from their fields/elements, so that once a type can be affine,
    /// containing structs and arrays become affine without further changes here.
    fn ownership_class(&self, id: crate::types::TypeId) -> OwnershipClass {
        match self.types.resolve(id) {
            crate::types::TypeKind::Struct(layout) => {
                #[cfg(test)]
                if test_affine_override::is_active() {
                    return OwnershipClass::Affine;
                }
                let affine_field = self.types.get_struct_layout(*layout).is_some_and(|layout| {
                    layout
                        .fields
                        .iter()
                        .any(|field| self.ownership_class(field.ty) == OwnershipClass::Affine)
                });
                if affine_field {
                    OwnershipClass::Affine
                } else {
                    OwnershipClass::Copy
                }
            }
            crate::types::TypeKind::Array { element, .. } => {
                #[cfg(test)]
                if test_affine_override::is_active() {
                    return OwnershipClass::Affine;
                }
                self.ownership_class(*element)
            }
            // D8: owned text is the first affine leaf type.
            crate::types::TypeKind::OwnedText { .. } => OwnershipClass::Affine,
            _ => OwnershipClass::Copy,
        }
    }

    /// Join two branch-end states over the locals known before the branch.
    fn join_affine(before: &AffineStates, a: &AffineStates, b: &AffineStates) -> AffineStates {
        before
            .iter()
            .map(|(local, pre)| {
                let left = a.get(local).copied().unwrap_or(*pre);
                let right = b.get(local).copied().unwrap_or(*pre);
                (*local, left.join(right))
            })
            .collect()
    }

    /// Join the states of reachable paths only; no reachable path leaves the
    /// pre-branch state (the continuation is unreachable and masked anyway).
    fn join_reachable(before: &AffineStates, live: &[&AffineStates]) -> AffineStates {
        let Some((first, rest)) = live.split_first() else {
            return before.clone();
        };
        rest.iter()
            .fold(Self::join_affine(before, first, first), |acc, next| {
                Self::join_affine(before, &acc, next)
            })
    }

    /// A direct aggregate local-to-local bind/assign consumes the source.
    fn consume_local_source(&mut self, value: &HirExpr, dest: Option<crate::hir::LocalId>) {
        // A12-1.2: a generated payload extraction from a `match` temporary
        // consumes the whole temporary. Only compiler output can name the
        // payload field, so this is never a source-level partial move.
        if let HirExprKind::Field {
            base, field_name, ..
        } = &value.kind
        {
            if field_name.starts_with(crate::hir::MATCH_PAYLOAD_PREFIX)
                && self.is_affine_type(value.ty.id)
            {
                if let HirExprKind::Local(temp) = base.kind {
                    if self.affine_states.contains_key(&temp) {
                        self.affine_states.insert(temp, AffineState::Moved);
                    }
                    return;
                }
            }
        }
        // D16: moving an affine field or element out of an aggregate is rejected.
        if matches!(
            value.kind,
            HirExprKind::Field { .. } | HirExprKind::Index { .. }
        ) && self.is_affine_type(value.ty.id)
        {
            self.push_error(
                DiagnosticCode::PartialMoveNotSupported,
                value.span,
                "semantic_gate.partial_move_not_supported",
                &[],
            );
            return;
        }
        if let HirExprKind::Local(src) = value.kind {
            if Some(src) != dest && self.affine_states.contains_key(&src) {
                if self.is_borrowed_param(src) {
                    self.push_move_out_of_borrowed(
                        value.span,
                        "semantic_gate.borrowed_param_moved_out",
                    );
                } else {
                    self.affine_states.insert(src, AffineState::Moved);
                }
            }
        }
    }

    /// Move one of several values stored or passed by a single construct. A
    /// local that an earlier value of the same construct already moved is a
    /// second move of the same text and is rejected as a use after move.
    fn consume_sequential(&mut self, value: &HirExpr, moved: &mut Vec<crate::hir::LocalId>) {
        if let HirExprKind::Local(src) = value.kind {
            if self.affine_states.contains_key(&src) {
                if moved.contains(&src) {
                    self.push_error(
                        DiagnosticCode::UseAfterMove,
                        value.span,
                        "semantic_gate.aggregate_use_after_move",
                        &[],
                    );
                    return;
                }
                moved.push(src);
            }
        }
        self.consume_local_source(value, None);
    }

    fn is_borrowed_param(&self, local: crate::hir::LocalId) -> bool {
        matches!(
            self.affine_states.get(&local),
            Some(AffineState::Borrowed | AffineState::BorrowedMut)
        )
    }

    fn push_move_out_of_borrowed(&mut self, span: Span, id: &'static str) {
        self.push_error(DiagnosticCode::MoveOutOfBorrowedParam, span, id, &[]);
    }

    /// D7 call-site rules over the callee's declared passing modes: `inout`
    /// arguments must be whole locals (1), a local may not alias an `inout`
    /// argument (2), borrowed parameters cannot feed `inout`/`sink` (3), and a
    /// `sink` argument of affine type becomes `Moved` (4). Argument reads were
    /// already checked, so a moved or maybe-moved `inout` source is rejected there.
    fn check_call_pass_modes(&mut self, modes: &[crate::ast::ParamMode], args: &[HirExpr]) {
        use crate::ast::ParamMode;
        if modes.iter().all(|mode| *mode == ParamMode::Let) {
            return;
        }
        for (arg, mode) in args.iter().zip(modes) {
            if *mode != ParamMode::Inout {
                continue;
            }
            match arg.kind {
                HirExprKind::Local(local) => {
                    if self.affine_states.get(&local) == Some(&AffineState::Borrowed) {
                        self.push_move_out_of_borrowed(
                            arg.span,
                            "semantic_gate.borrowed_param_mutated",
                        );
                    }
                }
                _ => self.push_error(
                    DiagnosticCode::InoutArgumentNotLocal,
                    arg.span,
                    "semantic_gate.inout_argument_not_local",
                    &[],
                ),
            }
        }
        let mut reported = Vec::new();
        for (idx, arg) in args.iter().enumerate().take(modes.len()) {
            let HirExprKind::Local(local) = arg.kind else {
                continue;
            };
            let conflicts = args
                .iter()
                .zip(modes)
                .take(idx)
                .any(|(earlier, earlier_mode)| {
                    matches!(earlier.kind, HirExprKind::Local(other) if other == local)
                        && (*earlier_mode == ParamMode::Inout || modes[idx] == ParamMode::Inout)
                });
            if conflicts && !reported.contains(&local) {
                reported.push(local);
                self.push_error(
                    DiagnosticCode::InoutAliasConflict,
                    arg.span,
                    "semantic_gate.inout_alias_conflict",
                    &[],
                );
            }
        }
        let mut sunk = Vec::new();
        for (arg, mode) in args.iter().zip(modes) {
            if *mode != ParamMode::Sink || !self.is_affine_type(arg.ty.id) {
                continue;
            }
            self.consume_sequential(arg, &mut sunk);
        }
    }

    /// Analyze a loop body from a snapshot and conservatively join its effects
    /// with the pre-loop state. The body is re-analyzed once from the state
    /// joined over the back edges (fallthrough and `continue`) so a move in one
    /// iteration is seen by the next; diagnostics identical to earlier ones are
    /// not duplicated. Returns whether code after the loop is unreachable
    /// (only for `loop` without any reachable `break`).
    fn check_loop_body(
        &mut self,
        body: &HirBlock,
        signatures: &CallableSignatures,
        conditional: bool,
    ) -> bool {
        let before = self.affine_states.clone();
        self.loop_depth += 1;
        let first = self.check_block(body, signatures);
        let after_first = std::mem::replace(&mut self.affine_states, before.clone());
        let mut entry: Vec<&AffineStates> = vec![&before];
        if !first.terminated {
            entry.push(&after_first);
        }
        entry.extend(first.continues.iter());
        let joined = Self::join_reachable(&before, &entry);
        self.affine_states = joined.clone();
        let known = self.diagnostics.len();
        let second = self.check_block(body, signatures);
        let mut seen: Vec<Diagnostic> = self.diagnostics[..known].to_vec();
        let later: Vec<Diagnostic> = self.diagnostics.split_off(known);
        for diagnostic in later {
            if !seen.contains(&diagnostic) {
                seen.push(diagnostic.clone());
                self.diagnostics.push(diagnostic);
            }
        }
        self.loop_depth -= 1;
        let after_second = std::mem::take(&mut self.affine_states);
        // Loop exits: `break` states, plus the normal exit of a conditional
        // loop (pre-loop, fallthrough and `continue` states).
        let mut exits: Vec<&AffineStates> = second.breaks.iter().collect();
        if conditional {
            exits.push(&joined);
            if !second.terminated {
                exits.push(&after_second);
            }
            exits.extend(second.continues.iter());
        }
        self.affine_states = Self::join_reachable(&before, &exits);
        exits.is_empty()
    }

    /// Reading a moved aggregate local is rejected; field/index reads reach
    /// here through their base and are non-consuming.
    fn check_affine_read(&mut self, local: crate::hir::LocalId, span: Span) {
        match self.affine_states.get(&local).copied() {
            Some(AffineState::Moved) => {
                self.push_error(
                    DiagnosticCode::UseAfterMove,
                    span,
                    "semantic_gate.aggregate_use_after_move",
                    &[],
                );
            }
            Some(AffineState::MaybeMoved) => {
                self.push_error(
                    DiagnosticCode::MoveFromMaybeMovedValue,
                    span,
                    "semantic_gate.aggregate_maybe_moved",
                    &[],
                );
            }
            _ => {}
        }
    }

    fn check_expression(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => {
                self.check_integer_literal_fits(*value, expr.ty.id, expr.span);
            }
            HirExprKind::Literal(LiteralAst::Float { bits, ty }) => {
                self.check_float_literal_finite(*bits, *ty, expr.span);
            }
            HirExprKind::Literal(_) => {}
            HirExprKind::Global(symbol) => {
                // `u32::MAX` is the lowering's unresolved name (`hir.name_not_found`).
                if symbol.0 != u32::MAX {
                    self.push_error(
                        DiagnosticCode::UnsupportedConstruct,
                        expr.span,
                        "semantic_gate.declaration_used_as_value",
                        &[("name", format!("#{}", symbol.0))],
                    );
                }
            }
            HirExprKind::Local(local) => self.check_affine_read(*local, expr.span),
            HirExprKind::Binary { left, op, right } => {
                self.check_expression(left, signatures);
                self.check_expression(right, signatures);
                self.check_binary_operator(op, left, right, expr.span);
            }
            HirExprKind::Unary { op, expr: operand } => {
                self.check_expression(operand, signatures);
                self.check_unary_operator(op, operand, expr.span);
            }
            HirExprKind::Field {
                base, field_name, ..
            } => {
                self.check_expression(base, signatures);
                self.check_field_access(base, field_name, expr.span);
            }
            HirExprKind::Cast {
                expr: operand,
                target,
            } => {
                self.check_expression(operand, signatures);
                self.check_cast_expression(operand, *target, expr.span);
            }
            HirExprKind::Index { base, index } => {
                self.check_expression(base, signatures);
                self.check_expression(index, signatures);
                self.check_index_expression(base, index, expr.span);
            }
            HirExprKind::ArrayLiteral { .. } => {
                // Reached only outside a typed local initializer (LG-001).
                self.push_error(
                    DiagnosticCode::UnsupportedConstruct,
                    expr.span,
                    "semantic_gate.array_literal_position_unsupported",
                    &[],
                );
                self.check_array_literal(expr, signatures);
            }
            HirExprKind::Call { callee, args } => {
                for arg in args {
                    self.check_expression(arg, signatures);
                }

                // Callable semantics come only from frozen metadata. A plain
                // HirModule has none, so its calls fail closed here.
                let Some(callable) = signatures.get(callee).cloned() else {
                    self.push_missing_callable_metadata(*callee, expr.span);
                    return;
                };
                // Arity follows the frozen signature: a variadic callable
                // requires at least its fixed prefix and permits trailing
                // arguments; any other callable requires exact arity. Every
                // fixed-prefix argument is type-checked.
                let expected_params = callable.params.clone();
                let name = callable.name.clone();
                let wrong_arity = if callable.is_variadic {
                    args.len() < expected_params.len()
                } else {
                    args.len() != expected_params.len()
                };
                if wrong_arity {
                    let id = if callable.is_variadic {
                        "semantic_gate.function_argument_count_mismatch_variadic"
                    } else {
                        "semantic_gate.function_argument_count_mismatch"
                    };
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        expr.span,
                        id,
                        &[
                            ("name", name.to_string()),
                            ("expected", expected_params.len().to_string()),
                            ("got", args.len().to_string()),
                        ],
                    );
                } else {
                    for (idx, (expected, actual)) in
                        expected_params.iter().copied().zip(args.iter()).enumerate()
                    {
                        if !self.is_unit_type(expected) {
                            self.check_call_result_used_as_value(
                                actual,
                                actual.span,
                                "argument",
                                signatures,
                            );
                        }
                        let actual_ty = self.value_type_against(expected, actual);
                        if !self.types_compatible(expected, actual_ty) {
                            self.push_error(
                                DiagnosticCode::TypeMismatch,
                                actual.span,
                                "semantic_gate.function_argument_type_mismatch",
                                &[
                                    ("name", name.to_string()),
                                    ("position", (idx + 1).to_string()),
                                    ("expected", self.type_label(expected)),
                                    ("actual", self.type_label(actual_ty)),
                                ],
                            );
                        }
                    }
                }

                // A constructor stores its affine local arguments in the new
                // aggregate: that moves them (and cannot move a borrowed parameter).
                if callable.kind == HirCallableKind::Constructor {
                    let mut moved = Vec::new();
                    for arg in args {
                        if self.is_affine_type(arg.ty.id) {
                            self.consume_sequential(arg, &mut moved);
                        }
                    }
                }

                if callable.kind == HirCallableKind::Constructor
                    && name == "Color"
                    && args.len() == 4
                    && !args.iter().all(|arg| {
                        matches!(
                            arg.kind,
                            HirExprKind::Literal(LiteralAst::Integer(value)) if (0..=255).contains(&value)
                        )
                    })
                {
                    // LG-004: the Raylib `Color` constructor packs literal bytes only.
                    self.push_error(
                        DiagnosticCode::UnsupportedConstruct,
                        expr.span,
                        "semantic_gate.color_constructor_literal_only",
                        &[],
                    );
                }

                if callable.kind == HirCallableKind::Builtin {
                    match name.as_str() {
                        "print" => self.check_print_owned_text_target(args, expr.span),
                        name if text_intrinsic_spec(name).is_some() => {
                            self.check_text_intrinsic(name, args, expr.span)
                        }
                        "array_len" => self.check_array_len(args, expr.span),
                        name if io_intrinsic_capability(name).is_some() => {
                            self.check_io_gate(name, expr.span);
                            self.check_io_arguments(name, args, expr.span);
                        }
                        _ => {}
                    }
                }

                if !wrong_arity {
                    self.check_call_pass_modes(&callable.param_modes, args);
                }

                // Only a frozen UserExtern has foreign-call provenance. Function,
                // Constructor, and Builtin callables are language callables and
                // never become FFI calls, even when their name collides with a
                // CallableRegistry entry.
                if callable.kind == HirCallableKind::UserExtern {
                    self.check_frozen_extern_call(&callable, args, expr.span);
                }
            }
            HirExprKind::Spawn {
                actor_name,
                actor_callable,
                args,
            } => {
                for arg in args {
                    self.check_expression(arg, signatures);
                    self.check_thread_boundary(arg, label::ACTOR_CAPTURE);
                }
                self.check_spawn_target(actor_name, *actor_callable, args, expr.span, signatures);
            }
            HirExprKind::ChannelTrySend {
                channel_name: _,
                value,
            } => {
                self.check_expression(value, signatures);
                self.push_channel_operation_unavailable("try_send", expr.span);
            }
            HirExprKind::ResultOk { value }
            | HirExprKind::ResultErr { value }
            | HirExprKind::OptionSome { value } => self.check_expression(value, signatures),
            HirExprKind::ChannelCreate { capacity } => self.check_expression(capacity, signatures),
            HirExprKind::ChannelRecv { channel } => self.check_expression(channel, signatures),
            HirExprKind::ChannelSend { channel, value } => {
                self.check_expression(channel, signatures);
                self.check_expression(value, signatures);
                let before = self.diagnostics.len();
                self.check_thread_boundary(value, label::CHANNEL_SEND);
                if self.diagnostics.len() == before {
                    self.check_channel_send_value(value);
                }
            }
            HirExprKind::Sleep { duration_ms } => self.check_expression(duration_ms, signatures),
            HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms,
            } => self.check_expression(timeout_ms, signatures),
            HirExprKind::ChannelTryRecv { channel_name: _ } => {
                self.push_channel_operation_unavailable("try_recv", expr.span);
            }
            // No expression-bearing fields (bound explicitly, see above).
            HirExprKind::OptionNone | HirExprKind::Join { actor_name: _ } | HirExprKind::Yield => {}
        }
    }

    /// Apply the frozen UserExtern policy to a foreign call. Frozen language
    /// metadata is authoritative for safety (UnsafeRequired), arity, argument
    /// types, and capability. A same-named FFI registry entry is binding
    /// information only: it must agree with the frozen declaration or the call
    /// is rejected, and its own safety/arity/policy never replaces the frozen
    /// policy.
    fn check_frozen_extern_call(
        &mut self,
        callable: &HirCallableSignature,
        args: &[HirExpr],
        span: Span,
    ) {
        let name = callable.name.as_str();
        let frozen = crate::ffi::CallableSignature {
            name: callable.name.clone(),
            params: callable.params.clone(),
            return_type: callable.return_type,
            abi: crate::ffi::CallingConvention::C,
            safety: crate::ffi::CallableSafety::UnsafeRequired,
            is_extern: true,
            is_variadic: callable.is_variadic,
        };
        // The HIR Call.callee is a language CallableId whose id-space is
        // independent of the FFI CallableRegistry, so the registry is consulted
        // by the frozen extern's NAME only, and only to validate the binding.
        if let Some((_, binding)) = self.callables.find_by_name(name) {
            let compatible = binding.is_extern
                && binding.params == frozen.params
                && binding.return_type == frozen.return_type
                && binding.is_variadic == frozen.is_variadic
                && binding.abi == frozen.abi;
            if !compatible {
                self.push_error(
                    DiagnosticCode::FfiBoundaryViolation,
                    span,
                    "semantic_gate.ffi_binding_incompatible",
                    &[("name", name.to_string())],
                );
                return;
            }
        }
        let gate = FfiGatekeeper {
            types: &self.types,
            callables: Some(&self.callables),
            policy: Some(&self.policy),
        };
        if let Err(diagnostic) = gate.validate_call(&frozen, args, self.safety_context, span) {
            self.diagnostics.push(diagnostic);
        }
    }

    /// Call result stamps equal the frozen callable return type: lowering
    /// stamps them from the frozen table, and `check_lowered_module` rejects a
    /// stale stamp before this is consulted.
    ///
    /// Integer arithmetic is typed here by Rule A (A26b3-1): HIR stamps an
    /// unsuffixed literal `I64`, so a literal-polymorphic operand takes the type
    /// of the other operand, and a negation keeps its operand's type.
    fn is_lpe_trace_candidate(expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(_)) => true,
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => Self::is_lpe_trace_candidate(inner),
            HirExprKind::Binary { left, op, right } => {
                Self::is_integer_arithmetic_op(op)
                    && Self::is_lpe_trace_candidate(left)
                    && Self::is_lpe_trace_candidate(right)
            }
            _ => false,
        }
    }

    fn expression_effective_type(&self, expr: &HirExpr) -> crate::types::TypeId {
        let ty = self.expression_effective_type_untraced(expr);
        if lpe_trace_active() && Self::is_lpe_trace_candidate(expr) {
            record_lpe_type(ty, expr);
        }
        ty
    }

    fn expression_effective_type_untraced(&self, expr: &HirExpr) -> crate::types::TypeId {
        match &expr.kind {
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => {
                let inner_ty = self.expression_effective_type(inner);
                if self.is_integer_type(inner_ty) {
                    inner_ty
                } else {
                    expr.ty.id
                }
            }
            HirExprKind::Binary { left, op, right } if Self::is_integer_arithmetic_op(op) => {
                let left_ty = self.expression_effective_type(left);
                let right_ty = self.expression_effective_type(right);
                if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    expr.ty.id
                } else if self.is_literal_polymorphic(left) && !self.is_literal_polymorphic(right) {
                    right_ty
                } else {
                    left_ty
                }
            }
            _ => expr.ty.id,
        }
    }

    fn check_call_result_used_as_value(
        &mut self,
        expr: &HirExpr,
        span: Span,
        context: &str,
        signatures: &CallableSignatures,
    ) {
        let HirExprKind::Call { callee, .. } = &expr.kind else {
            return;
        };
        let frozen = signatures.get(callee);
        let name = frozen
            .map(|signature| signature.name.clone())
            .unwrap_or_else(|| "<unknown>".to_string());
        let return_type = frozen
            .map(|signature| signature.return_type)
            .unwrap_or(expr.ty.id);

        if self.is_unit_type(return_type) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.unit_call_used_as_value",
                &[("name", name.to_string()), ("context", context.to_string())],
            );
        } else if self.is_unknown_type(return_type) {
            let id = if frozen.is_none() {
                "semantic_gate.call_result_type_unresolved"
            } else {
                "semantic_gate.call_result_type_unknown"
            };
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                id,
                &[("name", name.to_string()), ("context", context.to_string())],
            );
        }
    }

    fn check_cast_expression(
        &mut self,
        source: &HirExpr,
        target: crate::types::TypeRef,
        span: Span,
    ) {
        if self.is_unknown_type(source.ty.id) || self.is_unknown_type(target.id) {
            return;
        }

        if self.is_allowed_cast(source.ty.id, target.id) {
            return;
        }

        self.push_error(
            DiagnosticCode::InvalidCast,
            span,
            "semantic_gate.invalid_cast",
            &[
                ("source", self.type_label(source.ty.id)),
                ("target", self.type_label(target.id)),
            ],
        );
    }

    fn is_allowed_cast(&self, source: crate::types::TypeId, target: crate::types::TypeId) -> bool {
        self.types.is_equivalent(source, target)
            || (self.is_integer_type(source) && self.is_integer_type(target))
            // NU-3: integer -> float rounds, float -> integer saturates (NaN -> 0),
            // float -> float converts between binary32 and binary64.
            || (self.is_numeric_type(source) && self.is_numeric_type(target))
            || self.is_transitional_scalar_abi_cast(source, target)
    }

    fn is_transitional_scalar_abi_cast(
        &self,
        source: crate::types::TypeId,
        target: crate::types::TypeId,
    ) -> bool {
        self.is_option_result_i64_scalar_abi(source) && self.is_i64_type(target)
    }

    fn check_field_access(&mut self, base: &HirExpr, field_name: &str, span: Span) {
        if self.is_unknown_type(base.ty.id) {
            return;
        }

        match self.types.resolve(base.ty.id) {
            crate::types::TypeKind::Struct(layout_id) => {
                if let Some(layout) = self.types.get_struct_layout(*layout_id) {
                    if layout.fields.iter().any(|field| field.name == field_name) {
                        return;
                    }

                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        span,
                        "semantic_gate.struct_field_not_found",
                        &[
                            ("field", field_name.to_string()),
                            ("base", self.type_label(base.ty.id)),
                        ],
                    );
                }
            }
            _ => {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    "semantic_gate.field_access_base_not_struct",
                    &[("base", self.type_label(base.ty.id))],
                );
            }
        }
    }

    fn check_index_expression(&mut self, base: &HirExpr, index: &HirExpr, span: Span) {
        // An unknown base or index type must never reach codegen: lowering
        // reports the root cause, and the gate refuses what slips through.
        if self.is_unknown_type(base.ty.id) || self.is_unknown_type(index.ty.id) {
            self.push_error(
                DiagnosticCode::UnknownType,
                span,
                "semantic_gate.array_index_type_unknown",
                &[],
            );
            return;
        }

        if !self.is_supported_index_base(base) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.index_base_not_local_array",
                &[("base", self.type_label(base.ty.id))],
            );
        }

        if !self.is_integer_type(index.ty.id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.array_index_not_integer",
                &[("index", self.type_label(index.ty.id))],
            );
        }

        self.check_constant_index_bounds(base, index, span);

        // LG-006: an index that is not an integer literal needs the runtime bounds guard.
        if !matches!(
            index.kind,
            HirExprKind::Literal(LiteralAst::Integer(_) | LiteralAst::TypedInteger { .. })
        ) {
            self.check_target_runtime_failure(
                "semantic_gate.dynamic_index_unavailable_on_target",
                span,
                &[],
            );
        }
    }

    /// Reject a constant fixed-array index outside `[0, len)`.
    fn check_constant_index_bounds(&mut self, base: &HirExpr, index: &HirExpr, span: Span) {
        let crate::types::TypeKind::Array { len, .. } = self.types.resolve(base.ty.id) else {
            return;
        };
        let len = *len;
        let Some(value) = Self::fold_constant_index(index) else {
            return;
        };
        if value >= 0 && (value as u128) < len as u128 {
            return;
        }
        self.push_error(
            DiagnosticCode::IndexOutOfBounds,
            span,
            "semantic_gate.array_index_out_of_bounds",
            &[("value", value.to_string()), ("len", len.to_string())],
        );
    }

    /// Fold the integer-constant index forms the HIR can express: integer
    /// literals, unary negation, and checked `+ - *` over folded operands.
    /// A result outside i64 is not folded (runtime wraps; the dynamic guard
    /// covers it), so folding never disagrees with runtime semantics.
    fn fold_constant_index(expr: &HirExpr) -> Option<i64> {
        match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => Some(*value),
            HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: inner,
            } => Self::fold_constant_index(inner)?.checked_neg(),
            HirExprKind::Binary { left, op, right } => {
                let left = Self::fold_constant_index(left)?;
                let right = Self::fold_constant_index(right)?;
                match op {
                    BinaryOpAst::Add => left.checked_add(right),
                    BinaryOpAst::Sub => left.checked_sub(right),
                    BinaryOpAst::Mul => left.checked_mul(right),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn is_supported_index_base(&self, base: &HirExpr) -> bool {
        matches!(base.kind, HirExprKind::Local(_))
            && matches!(
                self.types.resolve(base.ty.id),
                crate::types::TypeKind::Array { .. }
            )
    }

    /// Element checks of an array literal (shared by the initializer position
    /// and the rejected positions).
    fn check_array_literal(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
        let HirExprKind::ArrayLiteral { elements } = &expr.kind else {
            return;
        };
        for element in elements {
            // A nested literal stays inside the permitted initializer context.
            if matches!(element.kind, HirExprKind::ArrayLiteral { .. }) {
                self.check_array_literal(element, signatures);
            } else {
                self.check_expression(element, signatures);
            }
        }
        self.check_array_literal_elements(elements, expr.span);
        // An array literal stores its affine elements: that moves them.
        let mut moved = Vec::new();
        for element in elements {
            if self.is_affine_type(element.ty.id) {
                self.consume_sequential(element, &mut moved);
            }
        }
    }

    fn check_array_literal_elements(&mut self, elements: &[HirExpr], _span: Span) {
        // A literal-polymorphic element takes the type of the others (Rule A), so
        // a leading one defers to the first non-literal integer element.
        let Some(first) = elements
            .iter()
            .find(|element| !self.is_unknown_type(self.expression_effective_type(element)))
        else {
            return;
        };
        let expected = if self.is_literal_polymorphic(first) {
            elements
                .iter()
                .find(|element| {
                    !self.is_literal_polymorphic(element)
                        && self.is_integer_type(self.expression_effective_type(element))
                })
                .unwrap_or(first)
        } else {
            first
        };
        let expected = self.expression_effective_type(expected);

        for (idx, element) in elements.iter().enumerate() {
            let actual = self.expression_effective_type(element);
            if self.is_unknown_type(actual) {
                continue;
            }

            if self.is_integer_type(expected) && self.is_literal_polymorphic(element) {
                self.check_lpe_literals(element, expected, false);
            } else if self.is_integer_type(expected)
                && self.is_integer_type(actual)
                && !self.types.is_equivalent(expected, actual)
            {
                self.push_implicit_integer_conversion(expected, actual, element.span);
            } else if !self.types_compatible(expected, actual) {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    element.span,
                    "semantic_gate.array_literal_element_mismatch",
                    &[
                        ("position", (idx + 1).to_string()),
                        ("expected", self.type_label(expected)),
                        ("actual", self.type_label(actual)),
                    ],
                );
            }
        }
    }

    fn check_assignment_target(&mut self, target: &HirExpr, span: Span) {
        if self.is_assignment_target(target) {
            return;
        }

        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.assignment_target_not_writable",
            &[("target", self.assignment_target_label(target).to_string())],
        );
    }

    fn is_assignment_target(&self, target: &HirExpr) -> bool {
        match &target.kind {
            HirExprKind::Local(_) | HirExprKind::Index { .. } | HirExprKind::Field { .. } => true,
            _ => false,
        }
    }

    fn assignment_target_label(&self, target: &HirExpr) -> &'static str {
        match &target.kind {
            HirExprKind::Literal(_) => "literal",
            HirExprKind::Local(_) => "local",
            HirExprKind::Global(_) => "global",
            HirExprKind::Binary { .. } => "binary expression",
            HirExprKind::Unary { .. } => "unary expression",
            HirExprKind::Call { .. } => "call result",
            HirExprKind::Field { .. } => "field",
            HirExprKind::Index { .. } => "index",
            HirExprKind::ArrayLiteral { .. } => "array literal",
            HirExprKind::Cast { .. } => "cast result",
            HirExprKind::ResultOk { .. } => "Result::Ok",
            HirExprKind::ResultErr { .. } => "Result::Err",
            HirExprKind::OptionSome { .. } => "Option::Some",
            HirExprKind::OptionNone => "Option::None",
            HirExprKind::Spawn { .. } => "spawn result",
            HirExprKind::Join { .. } => "join result",
            HirExprKind::ChannelCreate { .. } => "channel creation",
            HirExprKind::ChannelSend { .. } => "channel send",
            HirExprKind::ChannelRecv { .. } => "channel receive",
            HirExprKind::ChannelTrySend { .. } => "channel try_send",
            HirExprKind::ChannelTryRecv { .. } => "channel try_recv",
            HirExprKind::Yield => "yield",
            HirExprKind::Sleep { .. } => "sleep",
            HirExprKind::ChannelTimeoutRecv { .. } => "channel timeout_recv",
        }
    }

    fn check_binary_operator(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) {
        if matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) {
            if matches!(
                &right.kind,
                HirExprKind::Literal(LiteralAst::Integer(0))
                    | HirExprKind::Literal(LiteralAst::TypedInteger { value: 0, .. })
            ) {
                self.push_error(
                    DiagnosticCode::DivisionByZero,
                    span,
                    "semantic_gate.division_by_zero",
                    &[],
                );
            }
        }

        if self.is_float_type(left.ty.id) || self.is_float_type(right.ty.id) {
            self.check_float_binary_operator(op, left, right, span);
            return;
        }

        if self.is_unknown_type(left.ty.id) || self.is_unknown_type(right.ty.id) {
            return;
        }

        match op {
            BinaryOpAst::Add
            | BinaryOpAst::Sub
            | BinaryOpAst::Mul
            | BinaryOpAst::Div
            | BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight => {
                let (left_ty, right_ty) = (
                    self.expression_effective_type(left),
                    self.expression_effective_type(right),
                );
                if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    self.push_binary_operator_error(span, label::INTEGER, left_ty, right_ty);
                } else {
                    // NU-3: operands (and a shift count) share one integer type.
                    self.check_integer_operands_match(left, right, span);
                }
            }
            BinaryOpAst::Lt | BinaryOpAst::Lte | BinaryOpAst::Gt | BinaryOpAst::Gte => {
                let (left_ty, right_ty) = (
                    self.expression_effective_type(left),
                    self.expression_effective_type(right),
                );
                if !(self.is_integer_type(left_ty) && self.is_integer_type(right_ty)) {
                    self.push_binary_operator_error(
                        span,
                        label::INTEGER_COMPARISON,
                        left_ty,
                        right_ty,
                    );
                } else {
                    self.check_integer_operands_match(left, right, span);
                }
            }
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                if !(self.is_bool_type(left.ty.id) && self.is_bool_type(right.ty.id)) {
                    self.push_binary_operator_error(span, label::BOOL, left.ty.id, right.ty.id);
                }
            }
            BinaryOpAst::Eq | BinaryOpAst::NotEq => {
                if self.text_capacity(left.ty.id).is_some()
                    || self.text_capacity(right.ty.id).is_some()
                {
                    // TX-8: text equality across capacities and with a literal.
                    if !(self.is_text_operand(left) && self.is_text_operand(right)) {
                        self.push_binary_operator_error(span, label::TEXT, left.ty.id, right.ty.id);
                    }
                } else if self.is_integer_type(self.expression_effective_type(left))
                    && self.is_integer_type(self.expression_effective_type(right))
                {
                    self.check_integer_operands_match(left, right, span);
                } else if !self.types_compatible(left.ty.id, right.ty.id) {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                }
            }
        }
    }

    /// NU-6: `+ - * /` and the six comparisons accept two operands of the same
    /// float type. `%`, bitwise operators and shifts stay unsupported. An
    /// `Unknown` partner is rejected here so codegen never applies an integer
    /// operation to float bits. Float division is never folded or inspected.
    fn check_float_binary_operator(
        &mut self,
        op: &BinaryOpAst,
        left: &HirExpr,
        right: &HirExpr,
        span: Span,
    ) {
        let either_unknown = self.is_unknown_type(left.ty.id) || self.is_unknown_type(right.ty.id);
        match op {
            BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight => self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                "semantic_gate.float_operation_unsupported",
                &[
                    ("left", self.type_label(left.ty.id)),
                    ("right", self.type_label(right.ty.id)),
                ],
            ),
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                if either_unknown {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                } else {
                    self.push_binary_operator_error(span, label::BOOL, left.ty.id, right.ty.id);
                }
            }
            _ => {
                if either_unknown {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                } else if !(self.is_numeric_type(left.ty.id) && self.is_numeric_type(right.ty.id)) {
                    self.push_binary_operator_error(span, label::NUMERIC, left.ty.id, right.ty.id);
                } else if !self.types.is_equivalent(left.ty.id, right.ty.id) {
                    self.push_binary_operator_error(span, label::MATCHING, left.ty.id, right.ty.id);
                }
            }
        }
    }

    /// NU-3 for integer binary operators (A26b3-1 Q26B3-2 item 8): both operands
    /// have the same integer type. A literal-polymorphic operand opposite a
    /// non-literal one takes that type and is range-checked against it (Rule A
    /// item 2); two literal-polymorphic operands are `I64` and need no check.
    fn check_integer_operands_match(&mut self, left: &HirExpr, right: &HirExpr, span: Span) {
        let (left_ty, right_ty) = (
            self.expression_effective_type(left),
            self.expression_effective_type(right),
        );
        match (
            self.is_literal_polymorphic(left),
            self.is_literal_polymorphic(right),
        ) {
            (true, true) => {}
            (true, false) => self.check_lpe_literals(left, right_ty, false),
            (false, true) => self.check_lpe_literals(right, left_ty, false),
            (false, false) => {
                if !self.types.is_equivalent(left_ty, right_ty) {
                    self.push_binary_operator_error(span, label::MATCHING, left_ty, right_ty);
                }
            }
        }
    }

    /// Owned text value or string literal, as accepted by `==` and `!=`.
    fn is_text_operand(&self, expr: &HirExpr) -> bool {
        self.text_capacity(expr.ty.id).is_some()
            || matches!(
                &expr.kind,
                HirExprKind::Literal(crate::hir::LiteralAst::String(_))
            )
    }

    fn check_unary_operator(&mut self, op: &crate::hir::UnaryOpAst, operand: &HirExpr, span: Span) {
        if self.is_unknown_type(operand.ty.id) {
            return;
        }

        match op {
            crate::hir::UnaryOpAst::Negate => {
                if !self.is_numeric_type(operand.ty.id) {
                    self.push_unary_operator_error(span, label::NUMERIC, operand.ty.id);
                }
            }
            crate::hir::UnaryOpAst::LogicalNot => {
                if !self.is_bool_type(operand.ty.id) {
                    self.push_unary_operator_error(span, label::BOOL, operand.ty.id);
                }
            }
            crate::hir::UnaryOpAst::AddressOf | crate::hir::UnaryOpAst::Deref => {}
        }
    }

    fn push_binary_operator_error(
        &mut self,
        span: Span,
        expected: &str,
        left: crate::types::TypeId,
        right: crate::types::TypeId,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.binary_operand_types",
            &[
                ("expected", expected.to_string()),
                ("left", self.type_label(left)),
                ("right", self.type_label(right)),
            ],
        );
    }

    fn push_unary_operator_error(
        &mut self,
        span: Span,
        expected: &str,
        actual: crate::types::TypeId,
    ) {
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.unary_operand_type",
            &[
                ("expected", expected.to_string()),
                ("actual", self.type_label(actual)),
            ],
        );
    }

    fn check_condition_type(&mut self, condition: &HirExpr, span: Span, context: &str) {
        if self.is_condition_type(condition.ty.id) {
            return;
        }

        let label = self.type_label(condition.ty.id);
        self.push_error(
            DiagnosticCode::TypeMismatch,
            span,
            "semantic_gate.condition_type_mismatch",
            &[
                ("context", context.to_string()),
                ("label", label.to_string()),
            ],
        );
    }

    fn is_condition_type(&self, id: crate::types::TypeId) -> bool {
        self.is_bool_type(id) || self.is_unknown_type(id)
    }

    fn is_bool_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::Bool)
        )
    }

    /// True if a TypeId resolves to any integer primitive (I8..U64). Used to
    /// treat integer operands of differing widths as compatible under the
    /// uniform-i64 codegen model.
    fn is_integer_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::{PrimitiveType, TypeKind};
        matches!(
            self.types.resolve(id),
            TypeKind::Primitive(
                PrimitiveType::I8
                    | PrimitiveType::I16
                    | PrimitiveType::I32
                    | PrimitiveType::I64
                    | PrimitiveType::U8
                    | PrimitiveType::U16
                    | PrimitiveType::U32
                    | PrimitiveType::U64
            )
        )
    }

    fn is_float_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::{PrimitiveType, TypeKind};
        matches!(
            self.types.resolve(id),
            TypeKind::Primitive(PrimitiveType::F32 | PrimitiveType::F64)
        )
    }

    fn is_numeric_type(&self, id: crate::types::TypeId) -> bool {
        self.is_integer_type(id) || self.is_float_type(id)
    }

    /// True if a TypeId is the not-yet-inferred Unknown type. Call results carry
    /// Unknown today (return-type inference is not wired), so treat it as a
    /// wildcard rather than a hard binary-operand mismatch.
    fn is_unknown_type(&self, id: crate::types::TypeId) -> bool {
        matches!(self.types.resolve(id), crate::types::TypeKind::Unknown)
    }

    fn types_compatible(
        &self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
    ) -> bool {
        self.types.is_equivalent(expected, actual)
            || self.is_unknown_type(expected)
            || self.is_unknown_type(actual)
            || self.is_transitional_scalar_abi_compatible(expected, actual)
    }

    fn is_transitional_scalar_abi_compatible(
        &self,
        expected: crate::types::TypeId,
        actual: crate::types::TypeId,
    ) -> bool {
        (self.is_option_result_i64_scalar_abi(expected) && self.is_i64_type(actual))
            || (self.is_option_result_i64_scalar_abi(actual) && self.is_i64_type(expected))
    }

    fn is_option_result_i64_scalar_abi(&self, id: crate::types::TypeId) -> bool {
        match self.types.resolve(id) {
            crate::types::TypeKind::Option { some } => self.is_i64_type(*some),
            crate::types::TypeKind::Result { ok, err } => {
                self.is_i64_type(*ok) && self.is_i64_type(*err)
            }
            _ => false,
        }
    }

    fn is_i64_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::I64)
        )
    }

    fn is_unit_type(&self, id: crate::types::TypeId) -> bool {
        matches!(
            self.types.resolve(id),
            crate::types::TypeKind::Primitive(crate::types::PrimitiveType::Unit)
        )
    }

    fn type_label(&self, id: crate::types::TypeId) -> String {
        format!("{:?}", self.types.resolve(id))
    }

    fn push_error(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::{CallableSafety, CallingConvention};
    use crate::hir::{HirExprKind, HirFunction, LiteralAst, SymbolId};
    use crate::types::TypeRef;

    fn spanned<T>(node: T) -> Spanned<T> {
        Spanned {
            node,
            span: Span::unknown(),
        }
    }

    fn expr_i64(types: &TypeRegistry, value: i64) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Literal(LiteralAst::Integer(value)),
            ty: TypeRef {
                id: types.primitive_ids().i64_,
            },
            span: Span::unknown(),
        }
    }

    fn gate(target: TargetClass, read: bool, write: bool, console: bool) -> IoGate {
        IoGate {
            target,
            grants: IoGrants {
                storage_read: read,
                storage_write: write,
                console,
            },
        }
    }

    const IO_NAMES: [&str; 7] = [
        "file_read_text",
        "file_read_at",
        "file_write_text",
        "file_exists",
        "stdin_read_line",
        "stdout_write",
        "stderr_write",
    ];

    #[test]
    fn io_gate_checks_target_before_grant() {
        for target in [
            TargetClass::Freestanding,
            TargetClass::Wasm,
            TargetClass::HostedOther,
            TargetClass::Unspecified,
        ] {
            // Fully granted, still rejected: the target comes first.
            let all = gate(target, true, true, true);
            let none = gate(target, false, false, false);
            for name in IO_NAMES {
                assert_eq!(
                    all.check(name),
                    Some(IoGateViolation::UnavailableOnTarget(target))
                );
                assert_eq!(
                    none.check(name),
                    Some(IoGateViolation::UnavailableOnTarget(target))
                );
            }
        }
    }

    #[test]
    fn io_gate_hosted_linux_grant_matrix() {
        let linux = TargetClass::HostedLinuxX86_64;
        let default = gate(linux, false, false, true);
        for name in ["stdin_read_line", "stdout_write", "stderr_write"] {
            assert_eq!(default.check(name), None);
        }
        for name in ["file_read_text", "file_read_at", "file_exists"] {
            assert_eq!(
                default.check(name),
                Some(IoGateViolation::CapabilityDenied(IoCapability::StorageRead))
            );
            assert_eq!(gate(linux, true, false, true).check(name), None);
        }
        assert_eq!(
            default.check("file_write_text"),
            Some(IoGateViolation::CapabilityDenied(
                IoCapability::StorageWrite
            ))
        );
        assert_eq!(
            gate(linux, false, true, true).check("file_write_text"),
            None
        );
        assert_eq!(default.check("array_len"), None);
    }

    #[test]
    fn io_gate_deny_all_rejects_every_intrinsic() {
        for name in IO_NAMES {
            assert!(IoGate::deny_all().check(name).is_some(), "{name}");
        }
    }

    fn base_context() -> SemanticContext {
        SemanticContext {
            types: TypeRegistry::new(),
            symbols: SymbolTable::default(),
            callables: CallableRegistry::default(),
            diagnostics: Vec::new(),
            loop_depth: 0,
            safety_context: SafetyContext::Safe,
            current_return_type: None,
            policy: crate::ffi::CapabilityPolicy::with_runtime_builtins(),
            extern_symbols: std::collections::HashSet::new(),
            affine_states: HashMap::new(),
            io_gate: IoGate::deny_all(),
        }
    }

    fn expr_bool(types: &TypeRegistry, value: bool) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Literal(LiteralAst::Boolean(value)),
            ty: TypeRef {
                id: types.primitive_ids().bool_,
            },
            span: Span::unknown(),
        }
    }

    fn array_base(types: &mut TypeRegistry, len: usize) -> HirExpr {
        let ids = types.primitive_ids();
        let array = types.intern(crate::types::TypeKind::Array {
            element: ids.i64_,
            len,
        });
        HirExpr {
            kind: HirExprKind::Local(crate::hir::LocalId(0)),
            ty: TypeRef { id: array },
            span: Span::unknown(),
        }
    }

    fn negate(inner: HirExpr) -> HirExpr {
        HirExpr {
            ty: inner.ty,
            kind: HirExprKind::Unary {
                op: crate::hir::UnaryOpAst::Negate,
                expr: Box::new(inner),
            },
            span: Span::unknown(),
        }
    }

    fn binary(left: HirExpr, op: BinaryOpAst, right: HirExpr) -> HirExpr {
        HirExpr {
            ty: left.ty,
            kind: HirExprKind::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
            },
            span: Span::unknown(),
        }
    }

    #[test]
    fn constant_index_bounds_are_enforced() {
        let mut types = TypeRegistry::new();
        let base = array_base(&mut types, 3);
        let mut ctx = base_context();
        ctx.types = types;
        let ok = |ctx: &mut SemanticContext, index: HirExpr| {
            ctx.diagnostics.clear();
            ctx.check_index_expression(&base, &index, Span::unknown());
            ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>()
        };
        let lit = |ctx: &SemanticContext, v| expr_i64(&ctx.types, v);

        // in range: first and last element
        for v in [0, 2] {
            let index = lit(&ctx, v);
            assert!(ok(&mut ctx, index).is_empty(), "index {v}");
        }
        // equal to length and beyond
        for v in [3, 4, i64::MAX] {
            let index = lit(&ctx, v);
            assert_eq!(
                ok(&mut ctx, index),
                [DiagnosticCode::IndexOutOfBounds],
                "index {v}"
            );
        }
        // negative literal and unary negation
        let index = negate(lit(&ctx, 1));
        assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
        let index = negate(lit(&ctx, 0));
        assert!(ok(&mut ctx, index).is_empty(), "-0 is index 0");
        // folded forms: 1 + 1 in range, 1 + 2 == len, 0 - 1 negative, 2 * 2
        let index = binary(lit(&ctx, 1), BinaryOpAst::Add, lit(&ctx, 1));
        assert!(ok(&mut ctx, index).is_empty());
        let index = binary(lit(&ctx, 1), BinaryOpAst::Add, lit(&ctx, 2));
        assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
        let index = binary(lit(&ctx, 0), BinaryOpAst::Sub, lit(&ctx, 1));
        assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
        let index = binary(lit(&ctx, 2), BinaryOpAst::Mul, lit(&ctx, 2));
        assert_eq!(ok(&mut ctx, index), [DiagnosticCode::IndexOutOfBounds]);
        // i64 overflow is not folded: the runtime guard owns it
        let index = binary(lit(&ctx, i64::MAX), BinaryOpAst::Add, lit(&ctx, 1));
        assert!(ok(&mut ctx, index).is_empty());
    }

    #[test]
    fn unknown_index_base_or_index_type_never_passes_the_gate() {
        let mut types = TypeRegistry::new();
        let base = array_base(&mut types, 3);
        let unknown = types.unknown();
        let mut ctx = base_context();
        ctx.types = types;

        let unknown_base = HirExpr {
            ty: TypeRef { id: unknown },
            ..base.clone()
        };
        let index = expr_i64(&ctx.types, 0);
        ctx.check_index_expression(&unknown_base, &index, Span::unknown());
        assert_eq!(
            ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
            [DiagnosticCode::UnknownType]
        );

        ctx.diagnostics.clear();
        let unknown_index = HirExpr {
            ty: TypeRef { id: unknown },
            ..expr_i64(&ctx.types, 0)
        };
        ctx.check_index_expression(&base, &unknown_index, Span::unknown());
        assert_eq!(
            ctx.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
            [DiagnosticCode::UnknownType]
        );
    }

    #[test]
    fn rejects_i64_if_condition_in_hir() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "bad_if".to_string(),
                symbol: SymbolId(0),
                params: vec![],
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().unit,
                },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::If {
                        control_origin: crate::hir::HirControlOrigin::Plain,
                        condition: expr_i64(&ctx.types, 1),
                        then_branch: HirBlock { statements: vec![] },
                        else_branch: None,
                    })],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        let diagnostics = ctx
            .check_module(&module)
            .expect_err("i64 if condition should fail");

        let rendered = diagnostics
            .iter()
            .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            rendered.contains("if condition type mismatch") || rendered.contains("Jenis syarat if"),
            "expected if condition type diagnostic, got:\n{}",
            rendered
        );
    }

    #[test]
    fn rejects_i64_while_condition_in_hir() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "bad_while".to_string(),
                symbol: SymbolId(0),
                params: vec![],
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().unit,
                },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::While {
                        condition: expr_i64(&ctx.types, 1),
                        body: HirBlock { statements: vec![] },
                    })],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        let diagnostics = ctx
            .check_module(&module)
            .expect_err("i64 while condition should fail");

        let rendered = diagnostics
            .iter()
            .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            rendered.contains("while condition type mismatch")
                || rendered.contains("Jenis syarat while"),
            "expected while condition type diagnostic, got:\n{}",
            rendered
        );
    }

    #[test]
    fn accepts_bool_if_and_while_conditions_in_hir() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "good_conditions".to_string(),
                symbol: SymbolId(0),
                params: vec![],
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().unit,
                },
                body: HirBlock {
                    statements: vec![
                        spanned(HirStmt::If {
                            control_origin: crate::hir::HirControlOrigin::Plain,
                            condition: expr_bool(&ctx.types, true),
                            then_branch: HirBlock { statements: vec![] },
                            else_branch: None,
                        }),
                        spanned(HirStmt::While {
                            condition: expr_bool(&ctx.types, false),
                            body: HirBlock { statements: vec![] },
                        }),
                    ],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        ctx.check_module(&module)
            .expect("bool if/while conditions should pass");
    }

    #[test]
    fn rejects_bare_return_in_non_unit_hir_function() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "bad".to_string(),
                symbol: SymbolId(0),
                params: vec![],
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().i64_,
                },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::Return(None))],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        let diagnostics = ctx
            .check_module(&module)
            .expect_err("bare return in non-Unit function should fail");

        let rendered = diagnostics
            .iter()
            .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            rendered.contains("Return requires a value")
                || rendered.contains("Pulangan memerlukan nilai"),
            "expected missing return value diagnostic, got:\n{rendered}"
        );
    }

    #[test]
    fn rejects_break_outside_loop() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "test".to_string(),
                symbol: SymbolId(0),
                params: Vec::new(),
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().unit,
                },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::Break { target_depth: 0 })],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        let diagnostics = ctx
            .check_module(&module)
            .expect_err("break outside loop must fail");
        assert_eq!(diagnostics[0].code, DiagnosticCode::UnsafeBoundaryViolation);
    }

    #[test]
    fn allows_break_inside_loop() {
        let mut ctx = base_context();
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "test".to_string(),
                symbol: SymbolId(0),
                params: Vec::new(),
                return_type: TypeRef {
                    id: ctx.types.primitive_ids().unit,
                },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::Loop {
                        body: HirBlock {
                            statements: vec![spanned(HirStmt::Break { target_depth: 0 })],
                        },
                    })],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        assert!(ctx.check_module(&module).is_ok());
    }

    #[test]
    fn ffi_call_requires_unsafe_block() {
        let mut ctx = base_context();
        let ids = ctx.types.primitive_ids();
        let _callable = ctx.callables.register(crate::ffi::CallableSignature {
            name: "puts".to_string(),
            params: vec![ids.i64_],
            return_type: ids.i32_,
            abi: CallingConvention::C,
            safety: CallableSafety::UnsafeRequired,
            is_extern: true,
            is_variadic: false,
        });
        // The language CallableId is independent of the FFI registry identity;
        // the gate routes the frozen callee name to the registry binding.
        let callee = CallableId(7);
        let call = HirExpr {
            kind: HirExprKind::Call {
                callee,
                args: vec![expr_i64(&ctx.types, 1)],
            },
            ty: TypeRef { id: ids.i32_ },
            span: Span::unknown(),
        };
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "test".to_string(),
                symbol: SymbolId(0),
                params: Vec::new(),
                return_type: TypeRef { id: ids.unit },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::Expr(call))],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        let artifact = ffi_test_artifact(module, callee, ids);
        let diagnostics = ctx
            .check_lowered_module(&artifact)
            .expect_err("unsafe ffi call must fail");
        assert_eq!(diagnostics[0].code, DiagnosticCode::FfiBoundaryViolation);
    }

    #[test]
    fn ffi_call_inside_unsafe_block_succeeds() {
        let mut ctx = base_context();
        let ids = ctx.types.primitive_ids();
        let _ffi_callable = ctx.callables.register(crate::ffi::CallableSignature {
            name: "puts".to_string(),
            params: vec![ids.i64_],
            return_type: ids.i32_,
            abi: CallingConvention::C,
            safety: CallableSafety::UnsafeRequired,
            is_extern: true,
            is_variadic: false,
        });
        let call = HirExpr {
            kind: HirExprKind::Call {
                callee: CallableId(7),
                args: vec![expr_i64(&ctx.types, 1)],
            },
            ty: TypeRef { id: ids.i32_ },
            span: Span::unknown(),
        };
        let module = HirModule {
            items: vec![spanned(HirItem::Function(HirFunction {
                callable: CallableId(8),
                name: "test".to_string(),
                symbol: SymbolId(0),
                params: Vec::new(),
                return_type: TypeRef { id: ids.unit },
                body: HirBlock {
                    statements: vec![spanned(HirStmt::UnsafeBlock(HirBlock {
                        statements: vec![spanned(HirStmt::Expr(call))],
                    }))],
                },
                safety: SafetyContext::Safe,
                declaration_param_enums: Vec::new(),
                declaration_return_enum: None,
            }))],
        };

        // A declared user extern must also pass the capability policy.
        ctx.policy.allow_symbol("puts");
        let artifact = ffi_test_artifact(module, CallableId(7), ids);
        let result = ctx.check_lowered_module(&artifact);
        assert!(result.is_ok(), "unexpected diagnostics: {result:?}");
    }

    /// Wrap a single unit `test` function calling extern `puts` in a canonical
    /// lowering artifact with exact frozen metadata for both callables.
    fn ffi_test_artifact(
        mut module: HirModule,
        puts: CallableId,
        ids: crate::types::PrimitiveTypeIds,
    ) -> LoweredModule {
        module.items.insert(
            0,
            spanned(HirItem::ExternFunction(crate::hir::HirExternFunction {
                callable: puts,
                name: "puts".to_string(),
                params: vec![ids.i64_],
                return_type: ids.i32_,
                is_variadic: false,
            })),
        );
        let test = CallableId(8);
        let signature = |callable, name: &str, kind, params: Vec<_>, return_type, value_use| {
            HirCallableSignature {
                callable,
                name: name.to_string(),
                kind,
                param_enums: vec![None; params.len()],
                param_modes: vec![crate::ast::ParamMode::Let; params.len()],
                params,
                return_type,
                return_enum: None,
                is_variadic: false,
                value_use,
            }
        };
        LoweredModule {
            module,
            callable_signatures: HashMap::from([
                (
                    puts,
                    signature(
                        puts,
                        "puts",
                        HirCallableKind::UserExtern,
                        vec![ids.i64_],
                        ids.i32_,
                        HirCallableValueUse::Value,
                    ),
                ),
                (
                    test,
                    signature(
                        test,
                        "test",
                        HirCallableKind::Function,
                        Vec::new(),
                        ids.unit,
                        HirCallableValueUse::StatementOnly,
                    ),
                ),
            ]),
            builtin_provenance: HashMap::new(),
            tests: Vec::new(),
        }
    }

    fn hir_function_returning_i64(
        ctx: &super::SemanticContext,
        expr: crate::hir::HirExpr,
    ) -> crate::hir::HirModule {
        crate::hir::HirModule {
            items: vec![spanned(crate::hir::HirItem::Function(
                crate::hir::HirFunction {
                    callable: CallableId(8),
                    name: "cast_test".to_string(),
                    symbol: crate::hir::SymbolId(0),
                    params: vec![],
                    return_type: crate::types::TypeRef {
                        id: ctx.types.primitive_ids().i64_,
                    },
                    body: crate::hir::HirBlock {
                        statements: vec![spanned(crate::hir::HirStmt::Return(Some(expr)))],
                    },
                    safety: SafetyContext::Safe,
                    declaration_param_enums: Vec::new(),
                    declaration_return_enum: None,
                },
            ))],
        }
    }

    #[test]
    fn accepts_same_type_hir_cast() {
        let mut ctx = base_context();
        let ids = ctx.types.primitive_ids();
        let i64_ref = crate::types::TypeRef { id: ids.i64_ };

        let cast = crate::hir::HirExpr {
            kind: crate::hir::HirExprKind::Cast {
                expr: Box::new(expr_i64(&ctx.types, 7)),
                target: i64_ref,
            },
            ty: i64_ref,
            span: Span::unknown(),
        };

        let module = hir_function_returning_i64(&ctx, cast);
        ctx.check_module(&module)
            .expect("same-type HIR cast should pass");
    }

    #[test]
    fn rejects_invalid_unit_to_i64_hir_cast() {
        let mut ctx = base_context();
        let ids = ctx.types.primitive_ids();
        let unit_ref = crate::types::TypeRef { id: ids.unit };
        let i64_ref = crate::types::TypeRef { id: ids.i64_ };

        let unit_expr = crate::hir::HirExpr {
            kind: crate::hir::HirExprKind::Literal(crate::hir::LiteralAst::Unit),
            ty: unit_ref,
            span: Span::unknown(),
        };

        let cast = crate::hir::HirExpr {
            kind: crate::hir::HirExprKind::Cast {
                expr: Box::new(unit_expr),
                target: i64_ref,
            },
            ty: i64_ref,
            span: Span::unknown(),
        };

        let module = hir_function_returning_i64(&ctx, cast);
        let diagnostics = ctx
            .check_module(&module)
            .expect_err("Unit -> I64 HIR cast should fail");

        let rendered = diagnostics
            .iter()
            .map(|d| format!("{} / {}", d.message_ms(), d.message_en()))
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            rendered.contains("Invalid cast") || rendered.contains("Cast tidak sah"),
            "expected invalid cast diagnostic, got:\n{rendered}"
        );
    }

    // --- M13 affine engine coverage under the test-only affine override ---

    const POINT: &str = "struct Point begin\n    x: I64;\n    y: I64;\nend\n";
    const MAIN_A: &str =
        "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n";

    fn main_with(body: &str) -> String {
        format!("{MAIN_A}{body}end\n")
    }

    /// Lex, parse, lower, and semantic-check `source`; returns diagnostic codes.
    fn check_source(source: &str) -> Vec<DiagnosticCode> {
        use crate::lexer::{Lexer, Lexicon};
        use crate::parser::{CompilerPipeline, Parser};

        let lexicon = Lexicon::from_path(std::path::Path::new("dict/core_map.json"))
            .expect("load dictionary");
        let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
        let program = Parser::new(tokens)
            .with_pipeline(CompilerPipeline::Hir)
            .parse()
            .expect("parse");
        let mut types = TypeRegistry::new();
        let mut symbols = SymbolTable::default();
        let lowered = crate::hir::LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        }
        .lower_program_with_metadata(program)
        .expect("lower");
        let mut ctx = base_context();
        ctx.types = types;
        ctx.symbols = symbols;
        match ctx.check_lowered_module(&lowered) {
            Ok(()) => Vec::new(),
            Err(diagnostics) => diagnostics.iter().map(|d| d.code).collect(),
        }
    }

    fn affine_ok(source: &str) {
        let _guard = test_affine_override::Guard::enable();
        assert_eq!(check_source(source), [], "{source}");
    }

    fn affine_codes(source: &str, code: DiagnosticCode, count: usize) {
        let _guard = test_affine_override::Guard::enable();
        assert_eq!(check_source(source), vec![code; count], "{source}");
    }

    #[test]
    fn production_classification_makes_aggregates_copy() {
        // Without the override, aggregate "moves" are plain copies (D5).
        let source = format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    let r: [I64; 2] = [1, 2];\n    let s: [I64; 2] = r;\n    return b.x + r[0];\nend\n"
        );
        assert_eq!(check_source(&source), []);
    }

    #[test]
    fn affine_override_is_scoped_and_reset() {
        assert!(!test_affine_override::is_active());
        {
            let _outer = test_affine_override::Guard::enable();
            {
                let _inner = test_affine_override::Guard::enable();
                assert!(test_affine_override::is_active());
            }
            assert!(test_affine_override::is_active());
        }
        assert!(!test_affine_override::is_active());
    }

    #[test]
    fn affine_aggregate_move_then_use_is_rejected() {
        affine_codes(
            &format!(
                "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let b: Point = a;\n    let d: Point = a;\n    return b.x;\nend\n"
            ),
            DiagnosticCode::UseAfterMove,
            1,
        );
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    return a[0];\nend\n",
            DiagnosticCode::UseAfterMove,
            1,
        );
    }

    #[test]
    fn affine_invalid_state_persists_after_diagnostic() {
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    let x: I64 = a[0];\n    return a[1];\nend\n",
            DiagnosticCode::UseAfterMove,
            2,
        );
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    let x: I64 = a[0];\n    return a[1];\nend\n",
            DiagnosticCode::MoveFromMaybeMovedValue,
            2,
        );
    }

    #[test]
    fn affine_assignment_move_then_use_is_rejected_and_reassign_restores() {
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = [3, 4];\n    b = a;\n    return a[0];\nend\n",
            DiagnosticCode::UseAfterMove,
            1,
        );
        affine_ok(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    let n: [I64; 2] = [5, 6];\n    a = n;\n    return a[0] + b[0];\nend\n",
        );
    }

    #[test]
    fn affine_primitive_copy_and_field_index_reads_do_not_consume() {
        affine_ok(
            "function main() -> I64 begin\n    let a: I64 = 1;\n    let b: I64 = a;\n    let d: I64 = a;\n    return b + d;\nend\n",
        );
        affine_ok(&format!(
            "{POINT}function main() -> I64 begin\n    let a: Point = Point(1, 2);\n    let x: I64 = a.x;\n    let y: I64 = a.y;\n    return x + y + a.x;\nend\n"
        ));
        affine_ok(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let x: I64 = a[0];\n    return x + a[1];\nend\n",
        );
    }

    #[test]
    fn affine_branch_disagreement_becomes_maybe_moved() {
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: I64 = 0;\n    end\n    return a[0];\nend\n",
            DiagnosticCode::MoveFromMaybeMovedValue,
            1,
        );
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
            DiagnosticCode::MoveFromMaybeMovedValue,
            1,
        );
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    if true begin\n        let b: [I64; 2] = a;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\nend\n",
            DiagnosticCode::UseAfterMove,
            1,
        );
    }

    #[test]
    fn affine_loop_conservatively_joins() {
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 1 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return a[0];\nend\n",
            DiagnosticCode::MoveFromMaybeMovedValue,
            2,
        );
        affine_codes(
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let i: I64 = 0;\n    while i < 2 begin\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return 0;\nend\n",
            DiagnosticCode::MoveFromMaybeMovedValue,
            1,
        );
        affine_ok(
            "function main() -> I64 begin\n    let i: I64 = 0;\n    while i < 2 begin\n        let a: [I64; 2] = [1, 2];\n        let b: [I64; 2] = a;\n        i = i + 1;\n    end\n    return i;\nend\n",
        );
    }

    #[test]
    fn affine_return_terminated_branch_does_not_join() {
        affine_ok(&main_with(
            "    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end\n    return a[0];\n",
        ));
        affine_codes(
            &main_with("    if i < 2 begin\n        let b: [I64; 2] = a;\n        return 0;\n    end else begin\n        let d: [I64; 2] = a;\n    end\n    return a[0];\n"),
            DiagnosticCode::UseAfterMove,
            1,
        );
        affine_codes(
            &main_with(
                "    if i < 2 begin\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n",
            ),
            DiagnosticCode::MoveFromMaybeMovedValue,
            1,
        );
    }

    #[test]
    fn affine_statements_after_terminator_have_no_effect() {
        affine_ok(&main_with(
            "    if i < 2 begin\n        return 0;\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n",
        ));
        affine_ok(&main_with(
            "    let b: [I64; 2] = a;\n    return 0;\n    return a[0];\n",
        ));
    }

    #[test]
    fn affine_break_and_continue_stop_state_propagation() {
        for term in ["break;", "continue;"] {
            affine_ok(&main_with(&format!(
                "    while i < 2 begin\n        i = i + 1;\n        {term}\n        let b: [I64; 2] = a;\n    end\n    return a[0];\n"
            )));
        }
        affine_codes(
            &main_with("    loop begin\n        let b: [I64; 2] = a;\n        break;\n    end\n    return a[0];\n"),
            DiagnosticCode::UseAfterMove,
            1,
        );
        affine_codes(
            &main_with("    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            break;\n        end\n        i = i + 1;\n    end\n    return a[0];\n"),
            DiagnosticCode::MoveFromMaybeMovedValue,
            1,
        );
        affine_ok(&main_with(
            "    while i < 2 begin\n        if i == 1 begin\n            let b: [I64; 2] = a;\n            return 0;\n        end\n        let x: I64 = a[0];\n        i = i + 1;\n    end\n    return a[0];\n",
        ));
        affine_codes(
            &main_with("    while i < 2 begin\n        i = i + 1;\n        let x: I64 = a[0];\n        let b: [I64; 2] = a;\n        continue;\n    end\n    return 0;\n"),
            DiagnosticCode::MoveFromMaybeMovedValue,
            2,
        );
    }

    // --- M13 D7 passing modes under the test-only affine override ---

    const ARR: &str = "[I64; 2]";

    /// `prelude` declares callees; `body` is the body of `main`.
    fn modes(prelude: &str, body: &str) -> String {
        format!(
            "{prelude}function main() -> I64 begin\n    let a: {ARR} = [1, 2];\n    let d: {ARR} = [3, 4];\n{body}    return 0;\nend\n"
        )
    }

    #[test]
    fn affine_sink_argument_marks_caller_local_moved() {
        let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
        affine_ok(&modes(&eat, "    let r: I64 = eat(a);\n"));
        affine_codes(
            &modes(&eat, "    let r: I64 = eat(a);\n    let s: I64 = a[0];\n"),
            DiagnosticCode::UseAfterMove,
            1,
        );
        // Malay spelling is the same mode.
        let ambil = eat.replace("SINK", "AMBIL");
        affine_codes(
            &modes(&ambil, "    let r: I64 = eat(a);\n    let s: I64 = a[0];\n"),
            DiagnosticCode::UseAfterMove,
            1,
        );
    }

    #[test]
    fn affine_inout_argument_stays_owned_and_must_be_owned() {
        let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 9;\nend\n");
        affine_ok(&modes(
            &bump,
            "    bump(a);\n    bump(a);\n    let r: I64 = a[0];\n",
        ));
        affine_codes(
            &modes(&bump, &format!("    let b: {ARR} = a;\n    bump(a);\n")),
            DiagnosticCode::UseAfterMove,
            1,
        );
    }

    #[test]
    fn affine_inout_argument_must_be_a_whole_local() {
        let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 9;\nend\n");
        let prelude = format!("{bump}function pick() -> {ARR} begin\n    let r: {ARR} = [5, 6];\n    return r;\nend\n");
        affine_codes(
            &modes(&prelude, "    bump(pick());\n"),
            DiagnosticCode::InoutArgumentNotLocal,
            1,
        );
        // A bare array literal argument is also an LG-001 position rejection.
        let _guard = test_affine_override::Guard::enable();
        assert_eq!(
            check_source(&modes(&prelude, "    bump([7, 8]);\n")),
            [
                DiagnosticCode::UnsupportedConstruct,
                DiagnosticCode::InoutArgumentNotLocal
            ]
        );
        affine_codes(
            &format!(
                "{bump}function main() -> I64 begin\n    let r: [I64; 2] = [1, 2];\n    let g: [[I64; 2]; 1] = [r];\n    bump(g[0]);\n    return 0;\nend\n"
            ),
            DiagnosticCode::InoutArgumentNotLocal,
            1,
        );
    }

    #[test]
    fn affine_inout_alias_conflict_is_rejected() {
        let two = format!("function two(INOUT x: {ARR}, y: {ARR}) begin\n    x[0] = y[0];\nend\n");
        affine_codes(
            &modes(&two, "    two(a, a);\n"),
            DiagnosticCode::InoutAliasConflict,
            1,
        );
        affine_ok(&modes(&two, "    two(a, d);\n"));
        let reads = format!(
            "function two(x: {ARR}, y: {ARR}) -> I64 begin\n    return x[0] + y[0];\nend\n"
        );
        affine_ok(&modes(&reads, "    let r: I64 = two(a, a);\n"));
    }

    #[test]
    fn affine_let_parameter_cannot_move_out_or_be_reassigned() {
        let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
        let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 1;\nend\n");
        let cases = [
            format!("function f(p: {ARR}) -> I64 begin\n    let b: {ARR} = p;\n    return b[0];\nend\n"),
            format!("function f(p: {ARR}) -> {ARR} begin\n    return p;\nend\n"),
            format!("function f(p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    return 0;\nend\n"),
            format!("{eat}function f(p: {ARR}) -> I64 begin\n    return eat(p);\nend\n"),
            format!("{bump}function f(p: {ARR}) -> I64 begin\n    bump(p);\n    return 0;\nend\n"),
        ];
        for source in cases {
            let source = format!("{source}function main() -> I64 begin\n    return 0;\nend\n");
            affine_codes(&source, DiagnosticCode::MoveOutOfBorrowedParam, 1);
        }
        // Reading a `let` parameter stays fine.
        affine_ok(&format!(
            "function f(p: {ARR}) -> I64 begin\n    return p[0] + p[1];\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        ));
    }

    #[test]
    fn affine_inout_parameter_cannot_move_out_but_can_be_rewritten() {
        let eat = format!("function eat(SINK x: {ARR}) -> I64 begin\n    return x[0];\nend\n");
        let bump = format!("function bump(INOUT x: {ARR}) begin\n    x[0] = 1;\nend\n");
        let cases = [
            format!("function f(INOUT p: {ARR}) -> I64 begin\n    let b: {ARR} = p;\n    return b[0];\nend\n"),
            format!("function f(INOUT p: {ARR}) -> {ARR} begin\n    return p;\nend\n"),
            format!("{eat}function f(INOUT p: {ARR}) -> I64 begin\n    return eat(p);\nend\n"),
        ];
        for source in cases {
            let source = format!("{source}function main() -> I64 begin\n    return 0;\nend\n");
            affine_codes(&source, DiagnosticCode::MoveOutOfBorrowedParam, 1);
        }
        // Rewriting in place and re-lending to another `inout` are allowed, and
        // rewriting does not make the parameter movable afterwards.
        affine_ok(&format!(
            "{bump}function f(INOUT p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    bump(p);\n    return p[0];\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        ));
        affine_codes(
            &format!(
                "function f(INOUT p: {ARR}) -> I64 begin\n    let q: {ARR} = [1, 2];\n    p = q;\n    let b: {ARR} = p;\n    return 0;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
            ),
            DiagnosticCode::MoveOutOfBorrowedParam,
            1,
        );
    }

    #[test]
    fn affine_sink_parameter_is_owned_and_movable() {
        affine_ok(&format!(
            "function f(SINK p: {ARR}) -> {ARR} begin\n    let b: {ARR} = p;\n    return b;\nend\nfunction main() -> I64 begin\n    return 0;\nend\n"
        ));
    }
}

// =========================================================================
// Public API for semantic gatekeeper validation
// =========================================================================

/// Run the semantic gatekeeper as a final validation pass before codegen.
/// Returns Ok(()) if no issues found, or a list of diagnostics otherwise.
pub fn validate_module(module: &HirModule, types: TypeRegistry) -> Result<(), Vec<Diagnostic>> {
    let callables = CallableRegistry::default();
    let mut ctx = SemanticContext {
        types,
        symbols: SymbolTable::default(),
        callables,
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: SafetyContext::Safe,
        current_return_type: None,
        policy: crate::ffi::CapabilityPolicy::with_runtime_builtins(),
        extern_symbols: std::collections::HashSet::new(),
        affine_states: HashMap::new(),
        io_gate: IoGate::deny_all(),
    };
    ctx.check_module(module)
}

/// One literal-polymorphic node: the type the gate assigned it (Rule A) and
/// the type HIR stamped on it. They must be equal (A26b3-2 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LpeTypeObservation {
    pub span: Span,
    /// Address of the observed `HirExpr` inside the borrowed `LoweredModule`:
    /// a stable node identity for the duration of the call (spans are not
    /// unique, e.g. a parenthesized operand shares its parent's span).
    pub node: usize,
    pub gate_ty: crate::types::TypeId,
    pub hir_ty: crate::types::TypeId,
}

thread_local! {
    static LPE_TRACE: std::cell::RefCell<Option<Vec<LpeTypeObservation>>> =
        const { std::cell::RefCell::new(None) };
}

fn lpe_trace_active() -> bool {
    LPE_TRACE.with(|trace| trace.borrow().is_some())
}

/// Records one observation per (node, gate type): the gate may re-type a node
/// while checking, and an identical recomputation adds nothing, but a node typed
/// two different ways yields two observations so the test can reject it.
fn record_lpe_type(gate_ty: crate::types::TypeId, expr: &HirExpr) {
    let node = expr as *const HirExpr as usize;
    LPE_TRACE.with(|trace| {
        if let Some(trace) = trace.borrow_mut().as_mut() {
            if trace.iter().any(|o| o.node == node && o.gate_ty == gate_ty) {
                return;
            }
            trace.push(LpeTypeObservation {
                span: expr.span,
                node,
                gate_ty,
                hir_ty: expr.ty.id,
            });
        }
    });
}

/// Test helper (A26b3-2 §4): validate like `validate_lowered_module_with_gate`
/// and also return the gate-computed vs HIR-stamped type of every LPE node the
/// gate typed. Diagnostics are unchanged.
pub fn validate_lowered_module_tracing_lpe_types(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> (Result<(), Vec<Diagnostic>>, Vec<LpeTypeObservation>) {
    LPE_TRACE.with(|trace| *trace.borrow_mut() = Some(Vec::new()));
    let mut context =
        SemanticContext::new(types, SymbolTable::default(), callables, policy, io_gate);
    let result = context.check_lowered_module(lowered);
    let observed = LPE_TRACE.with(|trace| trace.borrow_mut().take().unwrap_or_default());
    (result, observed)
}

/// Defensive validation that returns the owned artifact consumed by codegen.
pub fn validate_lowered_module_for_codegen(
    lowered: LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> Result<ValidatedHir, Vec<Diagnostic>> {
    SemanticContext::new(types, SymbolTable::default(), callables, policy, io_gate)
        .check_lowered_module_for_codegen(lowered)
}

/// Defensive revalidation of the canonical lowering artifact with the same
/// FFI registry and capability policy used by the production semantic check.
/// Codegen calls this immediately before LLVM construction; it does not create
/// a second Meaning Authority.
pub fn validate_lowered_module(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
) -> Result<(), Vec<Diagnostic>> {
    validate_lowered_module_with_gate(lowered, types, callables, policy, IoGate::deny_all())
}

/// Same as `validate_lowered_module` with the caller's I/O gate (A17-1), so
/// the defensive revalidation judges I/O exactly as the production check did.
pub fn validate_lowered_module_with_gate(
    lowered: &LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: IoGate,
) -> Result<(), Vec<Diagnostic>> {
    validate_lowered_module_for_codegen(lowered.clone(), types, callables, policy, io_gate)
        .map(|_| ())
}

/// Run the semantic gatekeeper and print any diagnostics.
/// Returns true if validation passed.
pub fn validate_module_with_reporting(module: &HirModule, types: TypeRegistry) -> bool {
    match validate_module(module, types) {
        Ok(()) => {
            println!("logicodex: Semantic gatekeeper validation passed");
            true
        }
        Err(diagnostics) => {
            eprintln!(
                "logicodex: Semantic gatekeeper found {} issue(s):",
                diagnostics.len()
            );
            for d in &diagnostics {
                eprintln!("  [{:?}] {}", d.severity, d.message_en());
            }
            false
        }
    }
}
