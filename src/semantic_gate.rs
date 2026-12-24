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
//! Semantic gate coordinator: the sole Meaning Authority. Validation entry points live here; concern checks live in sealed children. Never duplicate semantic decisions in codegen or HIR.

use crate::ffi::{CallableRegistry, SafetyContext};
use crate::hir::{HirExpr, HirModule, LoweredModule, SymbolTable};
use crate::span::{Diagnostic, DiagnosticCode, Span, Spanned};
use crate::types::TypeRegistry;
use std::collections::HashMap;

mod arrays;
mod callables;
mod context;
mod control_flow;
mod ffi;
mod generics;
mod io;
mod metadata;
mod numerics;
mod ownership;
mod text;
mod types;
mod validated;
pub use context::SemanticContext;
pub use io::IoGate;
pub use io::{io_intrinsic_capability, IoCapability, IoGateViolation, IoGrants, TargetClass};
pub use numerics::LpeTypeObservation;
pub use ownership::AffineState;
pub use validated::ValidatedHir;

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

#[cfg(test)]
mod tests;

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
        constant_values: HashMap::new(),
        constant_types: HashMap::new(),
    };
    ctx.check_module(module)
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
