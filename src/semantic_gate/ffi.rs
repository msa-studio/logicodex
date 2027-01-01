//! Extern call checks: frozen extern signature types and call safety through the FFI gatekeeper. Sealed child of semantic_gate. Add FFI rules here.
use super::context::SemanticContext;
use crate::ffi::FfiGatekeeper;
use crate::hir::{HirCallableSignature, HirExpr};
use crate::span::{DiagnosticCode, Span};

impl SemanticContext {
    /// Types an extern signature may use: exactly what `type_id_to_llvm` lowers.
    pub(super) fn is_extern_signature_type(&self, id: crate::types::TypeId) -> bool {
        use crate::types::PrimitiveType as P;
        match self.types.resolve(id) {
            crate::types::TypeKind::Primitive(primitive) => {
                primitive.int_bits().is_some()
                    || matches!(primitive, P::Bool | P::F32 | P::F64 | P::Unit)
            }
            crate::types::TypeKind::Pointer { .. } => true,
            // A plain enum argument is passed as its `I64` tag. An enum result
            // is rejected where the signature is checked.
            crate::types::TypeKind::Enum(_) => true,
            _ => false,
        }
    }

    /// Apply the frozen UserExtern policy to a foreign call. Frozen language
    /// metadata is authoritative for safety (UnsafeRequired), arity, argument
    /// types, and capability. A same-named FFI registry entry is binding
    /// information only: it must agree with the frozen declaration or the call
    /// is rejected, and its own safety/arity/policy never replaces the frozen
    /// policy.
    pub(super) fn check_frozen_extern_call(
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
}
