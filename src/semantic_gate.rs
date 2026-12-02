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
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{CallableId, TypeId, TypeRegistry};
use std::collections::HashMap;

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
}

impl SemanticContext {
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
                        format!("Ralat: Fungsi '{}' ditakrif lebih daripada sekali", f.name),
                        format!("Error: Function '{}' is defined more than once", f.name),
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
                    // NR-2-PENDING: TextCapacityInvalid
                    self.push_error(
                        DiagnosticCode::TextCapacityInvalid,
                        Span::unknown(),
                        format!(
                            "Ralat: Kapasiti teks mestilah literal integer antara 1 dan {MAX_OWNED_TEXT_CAPACITY}"
                        ),
                        format!(
                            "Error: Text capacity must be an integer literal between 1 and {MAX_OWNED_TEXT_CAPACITY}"
                        ),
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
                    format!(
                        "Ralat: Fungsi luar '{}' tidak boleh menggunakan jenis teks bermilik STR[N]",
                        ext.name
                    ),
                    format!(
                        "Error: Extern function '{}' cannot use owned text types (STR[N]) in Stage B",
                        ext.name
                    ),
                );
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
        self.expression_effective_type(value)
    }

    fn check_text_literal_fits(&mut self, len: usize, capacity: u32, span: Span) {
        if len > capacity as usize {
            // NR-2-PENDING: TextLiteralExceedsCapacity
            self.push_error(
                DiagnosticCode::TextLiteralExceedsCapacity,
                span,
                format!("Ralat: Literal teks ({len} bait) melebihi kapasiti STR[{capacity}]"),
                format!("Error: Text literal ({len} bytes) exceeds the STR[{capacity}] capacity"),
            );
        }
    }

    /// Typing of the `text_*` intrinsics, which are monomorphic per call site.
    fn check_text_intrinsic(&mut self, name: &str, args: &[HirExpr], span: Span) {
        let arity = if name == "text_len" { 1 } else { 2 };
        if args.len() != arity {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                format!(
                    "Ralat: Bilangan argumen fungsi `{name}` tidak sepadan: dijangka {arity}, diterima {}",
                    args.len()
                ),
                format!(
                    "Error: Function `{name}` argument count mismatch: expected {arity}, got {}",
                    args.len()
                ),
            );
            return;
        }
        for (idx, arg) in args.iter().enumerate() {
            let literal_src = name == "text_append" && idx == 1;
            if let (true, HirExprKind::Literal(crate::hir::LiteralAst::String(text))) =
                (literal_src, &arg.kind)
            {
                if let Some(capacity) = self.text_capacity(args[0].ty.id) {
                    self.check_text_literal_fits(text.len(), capacity, arg.span);
                }
                continue;
            }
            if self.text_capacity(arg.ty.id).is_none() {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    arg.span,
                    format!(
                        "Ralat: Argumen {} bagi `{name}` mestilah teks bermilik STR[N], diterima {}",
                        idx + 1,
                        self.type_label(arg.ty.id)
                    ),
                    format!(
                        "Error: Argument {} of `{name}` must be owned text STR[N], got {}",
                        idx + 1,
                        self.type_label(arg.ty.id)
                    ),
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
                    format!(
                        "Ralat: metadata callable rosak: kekunci {key:?} tidak sepadan dengan identiti {:?}",
                        signature.callable
                    ),
                    format!(
                        "Error: corrupt callable metadata: key {key:?} does not match identity {:?}",
                        signature.callable
                    ),
                );
            }
            if signature.params.len() != signature.param_enums.len() {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    format!(
                        "Ralat: metadata callable `{}` rosak: {} jenis parameter tetapi {} anotasi enum",
                        signature.name,
                        signature.params.len(),
                        signature.param_enums.len()
                    ),
                    format!(
                        "Error: corrupt callable metadata for `{}`: {} parameter types but {} enum annotations",
                        signature.name,
                        signature.params.len(),
                        signature.param_enums.len()
                    ),
                );
            }
            // A missing mode reads as `Let`; only user functions may declare others.
            if signature.kind != HirCallableKind::Function
                && !(signature.kind == HirCallableKind::Builtin && signature.name == "text_append")
                && signature
                    .param_modes
                    .iter()
                    .any(|mode| *mode != crate::ast::ParamMode::Let)
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    format!(
                        "Ralat: metadata callable `{}` rosak: mod parameter tidak konsisten",
                        signature.name
                    ),
                    format!(
                        "Error: corrupt callable metadata for `{}`: inconsistent parameter modes",
                        signature.name
                    ),
                );
            }
            if let Some(previous) = by_name.insert(signature.name.as_str(), *key) {
                if previous != *key {
                    self.push_callable_metadata_error(
                        Span::unknown(),
                        format!(
                            "Ralat: metadata callable rosak: nama `{}` mempunyai identiti berganda",
                            signature.name
                        ),
                        format!(
                            "Error: corrupt callable metadata: name `{}` has duplicate identities",
                            signature.name
                        ),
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
                        format!(
                            "Ralat: provenance atau bentuk builtin `{}` tidak sah",
                            signature.name
                        ),
                        format!(
                            "Error: builtin `{}` has invalid provenance or canonical shape",
                            signature.name
                        ),
                    );
                }
            } else if !declarations
                .get(signature.name.as_str())
                .is_some_and(|kinds| kinds.contains(&signature.kind))
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    format!(
                        "Ralat: metadata callable `{}` tiada deklarasi HIR yang sepadan",
                        signature.name
                    ),
                    format!(
                        "Error: callable metadata `{}` has no matching HIR declaration",
                        signature.name
                    ),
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
                    format!("Ralat: provenance builtin `{name}` tidak sah"),
                    format!("Error: builtin provenance `{name}` is invalid"),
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
                    format!(
                        "Ralat: metadata callable hilang atau tidak sepadan untuk deklarasi `{name}`"
                    ),
                    format!(
                        "Error: callable metadata is missing or inconsistent for declaration `{name}`"
                    ),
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
                            format!(
                                "Ralat: metadata callable untuk fungsi '{name}' mempunyai anotasi enum parameter yang tidak konsisten dengan deklarasi"
                            ),
                            format!(
                                "Error: callable metadata for function '{name}' has parameter enum annotations inconsistent with the declaration"
                            ),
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
                            format!(
                                "Ralat: metadata callable untuk fungsi '{name}' mempunyai mod parameter yang tidak konsisten dengan deklarasi"
                            ),
                            format!(
                                "Error: callable metadata for function '{name}' has parameter modes inconsistent with the declaration"
                            ),
                        );
                    }
                    if signature.return_enum != function.declaration_return_enum {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            format!(
                                "Ralat: metadata callable untuk fungsi '{name}' mempunyai anotasi enum pulangan yang tidak konsisten dengan deklarasi"
                            ),
                            format!(
                                "Error: callable metadata for function '{name}' has return enum annotation inconsistent with the declaration"
                            ),
                        );
                    }
                }
                HirItem::Struct(decl) => {
                    if signature.param_enums != decl.declaration_field_enums {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            format!(
                                "Ralat: metadata callable untuk konstruktor '{name}' mempunyai anotasi enum medan yang tidak konsisten dengan deklarasi struct"
                            ),
                            format!(
                                "Error: callable metadata for constructor '{name}' has field enum annotations inconsistent with the struct declaration"
                            ),
                        );
                    }
                    // A constructor returns its struct, never an enum.
                    if signature.return_enum.is_some() {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            format!(
                                "Ralat: metadata callable untuk konstruktor '{name}' mempunyai anotasi enum pulangan yang tidak konsisten dengan deklarasi struct"
                            ),
                            format!(
                                "Error: callable metadata for constructor '{name}' has an enum return annotation inconsistent with the struct declaration"
                            ),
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
                    format!(
                        "Ralat: bentuk metadata callable `{name}` tidak sepadan dengan deklarasi HIR"
                    ),
                    format!(
                        "Error: callable metadata shape for `{name}` does not match its HIR declaration"
                    ),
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
                if struct_typed {
                    self.push_error(
                        DiagnosticCode::FfiBoundaryViolation,
                        item.span,
                        format!(
                            "Ralat: extern `{name}` menggunakan jenis struct mengikut nilai, yang tidak disokong oleh sempadan FFI"
                        ),
                        format!(
                            "Error: extern `{name}` uses a struct type by value, which the FFI boundary does not support"
                        ),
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
            "text_len" => {
                return shape(ids.i64_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_eq" => {
                return shape(ids.bool_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_append" => return common && text_intrinsic(&[ParamMode::Inout, ParamMode::Let]),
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
                        self.push_callable_metadata_error(
                            expr.span,
                            format!(
                                "Ralat: cap jenis hasil panggilan `{name}` tidak sepadan dengan metadata beku"
                            ),
                            format!(
                                "Error: call result type stamp for `{name}` does not match frozen metadata"
                            ),
                        );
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
                format!(
                    "Ralat: metadata callable actor {actor_callable:?} hilang untuk spawn `{actor_name}`"
                ),
                format!(
                    "Error: frozen actor callable {actor_callable:?} is missing for spawn `{actor_name}`"
                ),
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
                format!(
                    "Ralat: spawn `{actor_name}` tidak sepadan dengan callable actor beku {actor_callable:?}"
                ),
                format!(
                    "Error: spawn `{actor_name}` does not match its frozen actor callable {actor_callable:?}"
                ),
            );
        }
    }

    fn push_missing_callable_metadata(&mut self, callee: CallableId, span: Span) {
        self.push_callable_metadata_error(
            span,
            format!("Ralat: metadata callable hilang untuk rujukan {callee:?}"),
            format!("Error: callable metadata is missing for reference {callee:?}"),
        );
    }

    fn push_callable_metadata_error(&mut self, span: Span, message_ms: String, message_en: String) {
        self.push_error(
            DiagnosticCode::CallableMetadataIntegrity,
            span,
            message_ms,
            message_en,
        );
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
                    if self.is_affine_type(param.ty.id) {
                        let state = match param.mode {
                            crate::ast::ParamMode::Let => AffineState::Borrowed,
                            crate::ast::ParamMode::Inout => AffineState::BorrowedMut,
                            crate::ast::ParamMode::Sink => AffineState::Owned,
                        };
                        self.affine_states.insert(param.local, state);
                    }
                }
                self.check_block(&function.body, signatures);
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

    fn check_struct_declaration(&mut self, struct_decl: &crate::hir::HirStructDecl, span: Span) {
        let mut seen_fields = std::collections::BTreeSet::new();

        for field in &struct_decl.fields {
            if !seen_fields.insert(field.name.clone()) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    format!(
                        "Ralat: Medan struct `{}` diisytihar lebih daripada sekali dalam `{}`",
                        field.name, struct_decl.name
                    ),
                    format!(
                        "Error: Struct field `{}` is declared more than once in `{}`",
                        field.name, struct_decl.name
                    ),
                );
            }

            if self.is_unknown_type(field.ty.id) {
                self.push_error(
                    DiagnosticCode::LayoutError,
                    span,
                    format!(
                        "Ralat: Medan struct `{}.{}` menggunakan jenis yang tidak diketahui",
                        struct_decl.name, field.name
                    ),
                    format!(
                        "Error: Struct field `{}.{}` uses an unknown type",
                        struct_decl.name, field.name
                    ),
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
                                format!(
                                    "Ralat: Struct `{}` mengandungi medan rekursif by-value `{}`",
                                    struct_decl.name, field.name
                                ),
                                format!(
                                    "Error: Struct `{}` contains recursive by-value field `{}`",
                                    struct_decl.name, field.name
                                ),
                            );
                        }
                    }
                }
                crate::types::TypeKind::Never => {
                    self.push_error(
                        DiagnosticCode::LayoutError,
                        span,
                        format!(
                            "Ralat: Medan struct `{}.{}` menggunakan jenis Never yang tiada layout nilai",
                            struct_decl.name, field.name
                        ),
                        format!(
                            "Error: Struct field `{}.{}` uses Never, which has no value layout",
                            struct_decl.name, field.name
                        ),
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
            format!(
                "Ralat: Fungsi yang memulangkan {} mesti mempunyai laluan return yang dijamin",
                self.type_label(return_type)
            ),
            format!(
                "Error: Function returning {} must have a guaranteed return path",
                self.type_label(return_type)
            ),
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
                if let Some(value) = value {
                    self.check_expression(value, signatures);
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
                            format!(
                                "Ralat: Jenis ikatan tidak sepadan: dijangka {}, diterima {}",
                                self.type_label(ty.id),
                                self.type_label(actual)
                            ),
                            format!(
                                "Error: Binding type mismatch: expected {}, got {}",
                                self.type_label(ty.id),
                                self.type_label(actual)
                            ),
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
                self.check_assignment_target(target, stmt.span);
                if let HirExprKind::Local(dest) = target.kind {
                    if self.is_affine_type(target.ty.id) {
                        match self.affine_states.get(&dest) {
                            Some(AffineState::Borrowed) => self.push_move_out_of_borrowed(
                                stmt.span,
                                "ditugaskan semula",
                                "reassigned",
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
                        format!(
                            "Ralat: Jenis tugasan tidak sepadan: dijangka {}, diterima {}",
                            self.type_label(target.ty.id),
                            self.type_label(value_ty)
                        ),
                        format!(
                            "Error: Assignment type mismatch: expected {}, got {}",
                            self.type_label(target.ty.id),
                            self.type_label(value_ty)
                        ),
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
                self.check_condition_type(condition, stmt.span, "if");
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
                    "Ralat: Kawalan gelung digunakan di luar gelung".to_string(),
                    "Error: Loop control used outside a loop".to_string(),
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
                                    "dipulangkan",
                                    "returned",
                                );
                            }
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
                                    format!(
                                        "Ralat: Fungsi Unit tidak boleh memulangkan nilai jenis {}",
                                        self.type_label(actual)
                                    ),
                                    format!(
                                        "Error: Unit function cannot return a value of type {}",
                                        self.type_label(actual)
                                    ),
                                );
                            }

                            if self.is_unknown_type(expected) || self.is_unknown_type(actual) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    "Ralat: Jenis pulangan tidak diketahui".to_string(),
                                    "Error: Return type is unknown".to_string(),
                                );
                            }

                            if !unit_return_value && !self.types_compatible(expected, actual) {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    stmt.span,
                                    format!(
                                    "Ralat: Jenis pulangan tidak sepadan: dijangka {}, diterima {}",
                                    self.type_label(expected),
                                    self.type_label(actual)
                                ),
                                    format!(
                                        "Error: Return type mismatch: expected {}, got {}",
                                        self.type_label(expected),
                                        self.type_label(actual)
                                    ),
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
                                    format!(
                                        "Ralat: Pulangan memerlukan nilai jenis {}",
                                        self.type_label(expected)
                                    ),
                                    format!(
                                        "Error: Return requires a value of type {}",
                                        self.type_label(expected)
                                    ),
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
        if let HirExprKind::Local(src) = value.kind {
            if Some(src) != dest && self.affine_states.contains_key(&src) {
                if self.is_borrowed_param(src) {
                    self.push_move_out_of_borrowed(value.span, "dipindahkan", "moved out");
                } else {
                    self.affine_states.insert(src, AffineState::Moved);
                }
            }
        }
    }

    fn is_borrowed_param(&self, local: crate::hir::LocalId) -> bool {
        matches!(
            self.affine_states.get(&local),
            Some(AffineState::Borrowed | AffineState::BorrowedMut)
        )
    }

    fn push_move_out_of_borrowed(&mut self, span: Span, action_ms: &str, action_en: &str) {
        self.push_error(
            DiagnosticCode::MoveOutOfBorrowedParam,
            span,
            format!("Ralat: Parameter `let`/`inout` berjenis afin tidak boleh {action_ms}"),
            format!("Error: Affine `let`/`inout` parameter cannot be {action_en}"),
        );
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
                        self.push_move_out_of_borrowed(arg.span, "diubah", "mutated");
                    }
                }
                _ => self.push_error(
                    DiagnosticCode::InoutArgumentNotLocal,
                    arg.span,
                    "Ralat: Argumen `inout` mestilah pembolehubah tempatan yang lengkap"
                        .to_string(),
                    "Error: An `inout` argument must be a whole local variable".to_string(),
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
                    "Ralat: Pembolehubah yang sama dihantar ke beberapa parameter dan satu ialah `inout`"
                        .to_string(),
                    "Error: The same local is passed to several parameters and one is `inout`"
                        .to_string(),
                );
            }
        }
        for (arg, mode) in args.iter().zip(modes) {
            if *mode != ParamMode::Sink {
                continue;
            }
            if let HirExprKind::Local(local) = arg.kind {
                if self.is_borrowed_param(local) {
                    self.push_move_out_of_borrowed(arg.span, "dipindahkan", "moved out");
                } else if self.affine_states.contains_key(&local) {
                    self.affine_states.insert(local, AffineState::Moved);
                }
            }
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
                    "Ralat: Nilai agregat digunakan selepas dipindahkan".to_string(),
                    "Error: Aggregate value used after move".to_string(),
                );
            }
            Some(AffineState::MaybeMoved) => {
                self.push_error(
                    DiagnosticCode::MoveFromMaybeMovedValue,
                    span,
                    "Ralat: Nilai agregat mungkin telah dipindahkan pada sebahagian laluan kawalan"
                        .to_string(),
                    "Error: Aggregate value may have been moved on some control-flow paths"
                        .to_string(),
                );
            }
            _ => {}
        }
    }

    fn check_expression(&mut self, expr: &HirExpr, signatures: &CallableSignatures) {
        match &expr.kind {
            HirExprKind::Literal(_) | HirExprKind::Global(_) => {}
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
            HirExprKind::ArrayLiteral { elements } => {
                for element in elements {
                    self.check_expression(element, signatures);
                }
                self.check_array_literal_elements(elements, expr.span);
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
                    let (expected_ms, expected_en) = if callable.is_variadic {
                        (
                            format!("sekurang-kurangnya {}", expected_params.len()),
                            format!("at least {}", expected_params.len()),
                        )
                    } else {
                        (
                            expected_params.len().to_string(),
                            expected_params.len().to_string(),
                        )
                    };
                    self.push_error(
                        DiagnosticCode::TypeMismatch,
                        expr.span,
                        format!(
                            "Ralat: Bilangan argumen fungsi `{name}` tidak sepadan: dijangka {expected_ms}, diterima {}",
                            args.len()
                        ),
                        format!(
                            "Error: Function `{name}` argument count mismatch: expected {expected_en}, got {}",
                            args.len()
                        ),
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
                                format!(
                                    "Ralat: Jenis argumen fungsi `{name}` tidak sepadan pada argumen {}: dijangka {}, diterima {}",
                                    idx + 1,
                                    self.type_label(expected),
                                    self.type_label(actual_ty)
                                ),
                                format!(
                                    "Error: Function `{name}` argument {} type mismatch: expected {}, got {}",
                                    idx + 1,
                                    self.type_label(expected),
                                    self.type_label(actual_ty)
                                ),
                            );
                        }
                    }
                }

                // A constructor stores its affine local arguments in the new
                // aggregate: that moves them (and cannot move a borrowed parameter).
                if callable.kind == HirCallableKind::Constructor {
                    for arg in args {
                        if self.is_affine_type(arg.ty.id) {
                            self.consume_local_source(arg, None);
                        }
                    }
                }

                if callable.kind == HirCallableKind::Builtin {
                    match name.as_str() {
                        "text_len" | "text_append" | "text_eq" => {
                            self.check_text_intrinsic(&name, args, expr.span)
                        }
                        // Owned text printing is out of scope in Stage B.
                        "print" => {
                            if let Some(arg) =
                                args.iter().find(|a| self.text_capacity(a.ty.id).is_some())
                            {
                                self.push_error(
                                    DiagnosticCode::TypeMismatch,
                                    arg.span,
                                    "Ralat: `print` tidak menerima teks bermilik STR[N]"
                                        .to_string(),
                                    "Error: `print` does not accept owned text STR[N]".to_string(),
                                );
                            }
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
                }
                self.check_spawn_target(actor_name, *actor_callable, args, expr.span, signatures);
            }
            HirExprKind::ResultOk { value }
            | HirExprKind::ResultErr { value }
            | HirExprKind::OptionSome { value }
            | HirExprKind::ChannelTrySend {
                channel_name: _,
                value,
            } => self.check_expression(value, signatures),
            HirExprKind::ChannelCreate { capacity } => self.check_expression(capacity, signatures),
            HirExprKind::ChannelRecv { channel } => self.check_expression(channel, signatures),
            HirExprKind::ChannelSend { channel, value } => {
                self.check_expression(channel, signatures);
                self.check_expression(value, signatures);
            }
            HirExprKind::Sleep { duration_ms } => self.check_expression(duration_ms, signatures),
            HirExprKind::ChannelTimeoutRecv {
                channel_name: _,
                timeout_ms,
            } => self.check_expression(timeout_ms, signatures),
            // No expression-bearing fields (bound explicitly, see above).
            HirExprKind::OptionNone
            | HirExprKind::Join { actor_name: _ }
            | HirExprKind::ChannelTryRecv { channel_name: _ }
            | HirExprKind::Yield => {}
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
                self.diagnostics.push(Diagnostic {
                    code: DiagnosticCode::FfiBoundaryViolation,
                    severity: Severity::Error,
                    message_ms: format!(
                        "Ralat: binding FFI '{name}' tidak serasi dengan deklarasi extern beku"
                    ),
                    message_en: format!(
                        "Error: FFI binding '{name}' is incompatible with its frozen extern declaration"
                    ),
                    primary_span: span,
                    notes: Vec::new(),
                });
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
    fn expression_effective_type(&self, expr: &HirExpr) -> crate::types::TypeId {
        expr.ty.id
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
                format!(
                    "Ralat: Panggilan `{name}` memulangkan Unit dan tidak boleh digunakan sebagai nilai dalam {context}"
                ),
                format!(
                    "Error: Call `{name}` returns Unit and cannot be used as a value in {context}"
                ),
            );
        } else if self.is_unknown_type(return_type) {
            let metadata_missing = frozen.is_none();

            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                if metadata_missing {
                    format!(
                        "Ralat: Jenis hasil panggilan `{name}` tidak dapat diselesaikan untuk digunakan sebagai nilai dalam {context}"
                    )
                } else {
                    format!(
                        "Ralat: Jenis hasil panggilan `{name}` tidak diketahui untuk digunakan sebagai nilai dalam {context}"
                    )
                },
                if metadata_missing {
                    format!(
                        "Error: Call `{name}` result type could not be resolved for value use in {context}"
                    )
                } else {
                    format!(
                        "Error: Call `{name}` result type is unknown for value use in {context}"
                    )
                },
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
            DiagnosticCode::TypeMismatch,
            span,
            format!(
                "Ralat: Cast tidak sah: tidak boleh cast {} kepada {}",
                self.type_label(source.ty.id),
                self.type_label(target.id)
            ),
            format!(
                "Error: Invalid cast: cannot cast {} to {}",
                self.type_label(source.ty.id),
                self.type_label(target.id)
            ),
        );
    }

    fn is_allowed_cast(&self, source: crate::types::TypeId, target: crate::types::TypeId) -> bool {
        self.types.is_equivalent(source, target)
            || (self.is_integer_type(source) && self.is_integer_type(target))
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
                        format!(
                            "Ralat: Medan struct `{}` tidak ditemui pada {}",
                            field_name,
                            self.type_label(base.ty.id)
                        ),
                        format!(
                            "Error: Struct field `{}` was not found on {}",
                            field_name,
                            self.type_label(base.ty.id)
                        ),
                    );
                }
            }
            _ => {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    format!(
                        "Ralat: Asas akses medan mesti struct, diterima {}",
                        self.type_label(base.ty.id)
                    ),
                    format!(
                        "Error: Field access base must be a struct, got {}",
                        self.type_label(base.ty.id)
                    ),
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
                "Ralat: Jenis asas atau indeks tatasusunan tidak diketahui".to_string(),
                "Error: Array index base or index type is unknown".to_string(),
            );
            return;
        }

        if !self.is_supported_index_base(base) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                format!(
                    "Ralat: Asas indeks mesti tatasusunan tetap tempatan, diterima {}",
                    self.type_label(base.ty.id)
                ),
                format!(
                    "Error: Index base must be a local fixed array, got {}",
                    self.type_label(base.ty.id)
                ),
            );
        }

        if !self.is_integer_type(index.ty.id) {
            self.push_error(
                DiagnosticCode::TypeMismatch,
                span,
                format!(
                    "Ralat: Indeks tatasusunan mesti integer, diterima {}",
                    self.type_label(index.ty.id)
                ),
                format!(
                    "Error: Array index must be an integer, got {}",
                    self.type_label(index.ty.id)
                ),
            );
        }

        self.check_constant_index_bounds(base, index, span);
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
            format!(
                "Ralat: Indeks tatasusunan {value} di luar had untuk tatasusunan panjang {len}"
            ),
            format!("Error: Array index {value} is out of bounds for array of length {len}"),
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

    fn check_array_literal_elements(&mut self, elements: &[HirExpr], span: Span) {
        let Some(expected) = elements
            .iter()
            .map(|element| element.ty.id)
            .find(|id| !self.is_unknown_type(*id))
        else {
            return;
        };

        for (idx, element) in elements.iter().enumerate() {
            if self.is_unknown_type(element.ty.id) {
                continue;
            }

            if !self.types_compatible(expected, element.ty.id) {
                self.push_error(
                    DiagnosticCode::TypeMismatch,
                    span,
                    format!(
                        "Ralat: Jenis elemen literal tatasusunan tidak sepadan pada elemen {}: dijangka {}, diterima {}",
                        idx + 1,
                        self.type_label(expected),
                        self.type_label(element.ty.id)
                    ),
                    format!(
                        "Error: Array literal element {} type mismatch: expected {}, got {}",
                        idx + 1,
                        self.type_label(expected),
                        self.type_label(element.ty.id)
                    ),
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
            format!(
                "Ralat: Sasaran tugasan tidak boleh ditulis: {}",
                self.assignment_target_label(target)
            ),
            format!(
                "Error: Assignment target is not writable: {}",
                self.assignment_target_label(target)
            ),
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
            if let HirExprKind::Literal(LiteralAst::Integer(0)) = &right.kind {
                self.push_error(
                    DiagnosticCode::DivisionByZero,
                    span,
                    "Ralat: Pembahagian dengan sifar".to_string(),
                    "Error: Division by zero".to_string(),
                );
            }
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
                if !(self.is_integer_type(left.ty.id) && self.is_integer_type(right.ty.id)) {
                    self.push_binary_operator_error(span, "integer", left.ty.id, right.ty.id);
                }
            }
            BinaryOpAst::Lt | BinaryOpAst::Lte | BinaryOpAst::Gt | BinaryOpAst::Gte => {
                if !(self.is_integer_type(left.ty.id) && self.is_integer_type(right.ty.id)) {
                    self.push_binary_operator_error(
                        span,
                        "integer comparison",
                        left.ty.id,
                        right.ty.id,
                    );
                }
            }
            BinaryOpAst::LogicalAnd | BinaryOpAst::LogicalOr => {
                if !(self.is_bool_type(left.ty.id) && self.is_bool_type(right.ty.id)) {
                    self.push_binary_operator_error(span, "Bool", left.ty.id, right.ty.id);
                }
            }
            BinaryOpAst::Eq | BinaryOpAst::NotEq => {
                if !self.types_compatible(left.ty.id, right.ty.id) {
                    self.push_binary_operator_error(span, "matching", left.ty.id, right.ty.id);
                }
            }
        }
    }

    fn check_unary_operator(&mut self, op: &crate::hir::UnaryOpAst, operand: &HirExpr, span: Span) {
        if self.is_unknown_type(operand.ty.id) {
            return;
        }

        match op {
            crate::hir::UnaryOpAst::Negate => {
                if !self.is_integer_type(operand.ty.id) {
                    self.push_unary_operator_error(span, "integer", operand.ty.id);
                }
            }
            crate::hir::UnaryOpAst::LogicalNot => {
                if !self.is_bool_type(operand.ty.id) {
                    self.push_unary_operator_error(span, "Bool", operand.ty.id);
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
            format!(
                "Ralat: Jenis operand operator binari tidak sah: dijangka {}, diterima {} dan {}",
                expected,
                self.type_label(left),
                self.type_label(right)
            ),
            format!(
                "Error: Invalid binary operator operand types: expected {}, got {} and {}",
                expected,
                self.type_label(left),
                self.type_label(right)
            ),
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
            format!(
                "Ralat: Jenis operand operator unari tidak sah: dijangka {}, diterima {}",
                expected,
                self.type_label(actual)
            ),
            format!(
                "Error: Invalid unary operator operand type: expected {}, got {}",
                expected,
                self.type_label(actual)
            ),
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
            format!(
                "Ralat: Jenis syarat {} tidak sepadan: dijangka Bool, diterima {}",
                context, label
            ),
            format!(
                "Error: {} condition type mismatch: expected Bool, got {}",
                context, label
            ),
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
            || (self.is_integer_type(expected) && self.is_integer_type(actual))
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
        message_ms: String,
        message_en: String,
    ) {
        self.diagnostics.push(Diagnostic {
            code,
            severity: Severity::Error,
            message_ms,
            message_en,
            primary_span: span,
            notes: Vec::new(),
        });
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
            .map(|d| format!("{} / {}", d.message_ms, d.message_en))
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
            .map(|d| format!("{} / {}", d.message_ms, d.message_en))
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
            .map(|d| format!("{} / {}", d.message_ms, d.message_en))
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
            .map(|d| format!("{} / {}", d.message_ms, d.message_en))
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
            .with_pipeline(CompilerPipeline::V130)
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
            "function main() -> I64 begin\n    let a: [I64; 2] = [1, 2];\n    let b: [I64; 2] = a;\n    a = [5, 6];\n    return a[0] + b[0];\nend\n",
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
        let prelude = format!("{bump}function pick() -> {ARR} begin\n    return [5, 6];\nend\n");
        affine_codes(
            &modes(&prelude, "    bump(pick());\n"),
            DiagnosticCode::InoutArgumentNotLocal,
            1,
        );
        affine_codes(
            &modes(&prelude, "    bump([7, 8]);\n"),
            DiagnosticCode::InoutArgumentNotLocal,
            1,
        );
        affine_codes(
            &format!(
                "{bump}function main() -> I64 begin\n    let g: [[I64; 2]; 1] = [[1, 2]];\n    bump(g[0]);\n    return 0;\nend\n"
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
    };
    ctx.check_module(module)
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
    let mut ctx = SemanticContext {
        types,
        symbols: SymbolTable::default(),
        callables,
        diagnostics: Vec::new(),
        loop_depth: 0,
        safety_context: SafetyContext::Safe,
        current_return_type: None,
        policy,
        extern_symbols: std::collections::HashSet::new(),
        affine_states: HashMap::new(),
    };
    ctx.check_lowered_module(lowered)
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
                eprintln!("  [{:?}] {}", d.severity, d.message_en);
            }
            false
        }
    }
}
