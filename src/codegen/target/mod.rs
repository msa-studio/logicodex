use super::*;

pub(super) mod linux_x86_64;

/// D1 failure action selected for a codegen target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::codegen) enum IndexFailureAction {
    /// Freestanding: `llvm.trap`.
    Trap,
    /// Hosted Linux x86_64: block SIGPIPE, raw `write(2, ..)`, `exit_group(70)`.
    LinuxX86_64Syscall,
}

/// Route the D1 failure action from the codegen target. `native_triple` is
/// the LLVM triple of the hosted `Native` target; it, not Rust `cfg`, decides
/// hosted support. Only Linux x86_64 is defined; every other hosted triple and
/// wasm fail closed. This does not imply cross-compilation support.
pub(in crate::codegen) fn index_failure_action(
    target: CompilationTarget,
    native_triple: &str,
) -> Result<IndexFailureAction> {
    runtime_failure_action(target, native_triple, RuntimeFailure::IndexOutOfBounds)
}

pub(in crate::codegen) fn runtime_failure_action(
    target: CompilationTarget,
    native_triple: &str,
    failure: RuntimeFailure,
) -> Result<IndexFailureAction> {
    let (what, feature) = failure.unsupported_subject();
    match target {
        CompilationTarget::Freestanding { .. } => Ok(IndexFailureAction::Trap),
        CompilationTarget::Native => {
            let mut parts = native_triple.split('-');
            let arch = parts.next().unwrap_or("");
            let linux = parts.any(|p| p == "linux");
            if arch == "x86_64" && linux {
                Ok(IndexFailureAction::LinuxX86_64Syscall)
            } else {
                // Class I (PR-26b-2a): `semantic_gate` rejects every source form
                // that needs a failure action on this target (LG-006).
                Err(anyhow!(
                    "runtime {what} failure action requested for hosted target `{native_triple}` \
                     (only Linux x86_64 is defined): {feature} reached LLVM lowering without \
                     passing the semantic gate for this target"
                ))
            }
        }
        CompilationTarget::Wasm => Err(anyhow!(
            "runtime {what} failure action requested for the wasm target: {feature} reached \
             LLVM lowering without passing the semantic gate for this target"
        )),
    }
}
