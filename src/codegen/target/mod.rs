//! Target policy dispatch: selects behaviour per compilation target by enum match. All platform specifics live under target/; add a new target as a variant plus one file.
use super::*;

mod freestanding;
pub(super) mod linux_x86_64;
mod wasm;

/// Target behaviour selected for codegen. Enum dispatch, no trait object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetPolicy {
    LinuxX86_64,
    Freestanding,
    Wasm,
    UnsupportedHosted,
}

/// Hosted syscalls that generic I/O lowering names without knowing numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostedSyscall {
    Read,
    Write,
    Open,
    Close,
    Pread,
}

impl TargetPolicy {
    pub(super) fn select(target: CompilationTarget, native_triple: &str) -> TargetPolicy {
        match target {
            CompilationTarget::Freestanding { .. } => TargetPolicy::Freestanding,
            CompilationTarget::Native => {
                let mut parts = native_triple.split('-');
                let arch = parts.next().unwrap_or("");
                let linux = parts.any(|p| p == "linux");
                if arch == "x86_64" && linux {
                    TargetPolicy::LinuxX86_64
                } else {
                    TargetPolicy::UnsupportedHosted
                }
            }
            CompilationTarget::Wasm => TargetPolicy::Wasm,
        }
    }

    pub(super) fn host(target: CompilationTarget) -> TargetPolicy {
        let triple = inkwell::targets::TargetMachine::get_default_triple();
        let triple = triple.as_str().to_string_lossy().into_owned();
        TargetPolicy::select(target, &triple)
    }

    pub(super) fn has_hosted_write(self) -> bool {
        self == TargetPolicy::LinuxX86_64
    }

    pub(super) fn syscall_nr(self, call: HostedSyscall) -> u64 {
        match self {
            // Non-Linux arms are unreachable: `semantic_gate` and the `Native` check reject them first.
            TargetPolicy::LinuxX86_64
            | TargetPolicy::Freestanding
            | TargetPolicy::Wasm
            | TargetPolicy::UnsupportedHosted => linux_x86_64::syscall_nr(call),
        }
    }

    pub(super) fn emit_failure_body<'ctx>(
        self,
        c: &mut LlvmCompiler<'ctx>,
        failure: RuntimeFailure,
    ) -> Result<()> {
        match self {
            TargetPolicy::Freestanding => freestanding::emit_failure_body(c),
            TargetPolicy::LinuxX86_64 => linux_x86_64::emit_failure_body(c, failure),
            // Only the integer failures get here (S-5); the others were already
            // rejected by `runtime_failure_action`.
            TargetPolicy::Wasm | TargetPolicy::UnsupportedHosted => {
                freestanding::emit_failure_body(c)
            }
        }
    }

    pub(super) fn emit_syscall_helper_body<'ctx>(
        self,
        c: &mut LlvmCompiler<'ctx>,
        function: FunctionValue<'ctx>,
        param_count: usize,
    ) -> Result<()> {
        match self {
            // Non-Linux arms are unreachable: I/O intrinsics are gated by `semantic_gate` and the `Native` check.
            TargetPolicy::LinuxX86_64
            | TargetPolicy::Freestanding
            | TargetPolicy::Wasm
            | TargetPolicy::UnsupportedHosted => {
                linux_x86_64::emit_syscall_helper_body(c, function, param_count)
            }
        }
    }

    pub(super) fn emit_print_write<'ctx>(
        self,
        c: &mut LlvmCompiler<'ctx>,
        buffer: IntValue<'ctx>,
        total: IntValue<'ctx>,
    ) -> Result<()> {
        match self {
            // Non-Linux arms are unreachable: callers check `has_hosted_write()` first.
            TargetPolicy::LinuxX86_64
            | TargetPolicy::Freestanding
            | TargetPolicy::Wasm
            | TargetPolicy::UnsupportedHosted => linux_x86_64::emit_print_write(c, buffer, total),
        }
    }
}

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
    let hosted_linux = TargetPolicy::select(target, native_triple) == TargetPolicy::LinuxX86_64;
    let traps_elsewhere = matches!(
        failure,
        RuntimeFailure::IntegerDivideByZero
            | RuntimeFailure::ShiftCountNegative
            | RuntimeFailure::ActorRuntime
    );
    // S-5: programs that divide or shift stay accepted everywhere, so these trap.
    if traps_elsewhere && !hosted_linux {
        return Ok(IndexFailureAction::Trap);
    }
    match target {
        CompilationTarget::Freestanding { .. } => Ok(IndexFailureAction::Trap),
        CompilationTarget::Native => {
            if hosted_linux {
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
