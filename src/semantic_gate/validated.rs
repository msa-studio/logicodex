//! ValidatedHir: proof artifact that a module passed the gate. Constructed only inside semantic_gate; codegen consumes it. Never add a public constructor.
use crate::ffi::{CallableRegistry, CapabilityPolicy};
use crate::hir::LoweredModule;
use crate::types::TypeRegistry;

/// The semantically validated lowering artifact consumed by codegen.
///
/// A value can only be constructed inside `semantic_gate`, after the complete
/// semantic check has passed. Its private fields prevent callers from bypassing
/// the Meaning Authority or mutating the checked inputs. Codegen consumes this
/// value through `codegen::compile_validated`.
pub struct ValidatedHir {
    lowered: LoweredModule,
    types: TypeRegistry,
    callables: CallableRegistry,
    policy: CapabilityPolicy,
}

impl ValidatedHir {
    pub(super) fn new(
        lowered: LoweredModule,
        types: TypeRegistry,
        callables: CallableRegistry,
        policy: CapabilityPolicy,
    ) -> Self {
        Self {
            lowered,
            types,
            callables,
            policy,
        }
    }

    pub(crate) fn lowered(&self) -> &LoweredModule {
        &self.lowered
    }

    pub(crate) fn into_codegen_parts(
        self,
    ) -> (
        LoweredModule,
        TypeRegistry,
        CallableRegistry,
        CapabilityPolicy,
    ) {
        (self.lowered, self.types, self.callables, self.policy)
    }
}
