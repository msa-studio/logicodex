//! IO gate: capabilities, grants, target classes and IO intrinsic argument checks. Sealed child of semantic_gate; public types re-exported by the parent. Add intrinsics here.
use super::context::SemanticContext;
use crate::hir::{HirExpr, HirExprKind};
use crate::span::{DiagnosticCode, Span};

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
    fn grant_name(self) -> &'static str {
        match self {
            IoCapability::Console => "console",
            IoCapability::StorageRead => "storage.read",
            IoCapability::StorageWrite => "storage.write",
        }
    }

    /// Key inside the manifest `[capabilities]` table.
    fn manifest_key(self) -> &'static str {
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
    pub(super) fn label(self) -> &'static str {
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
    pub(super) fn check(&self, name: &str) -> Option<IoGateViolation> {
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
    /// Argument typing of the I/O intrinsics (RFC-B-IO IO-4, D15): a path or
    /// text argument is a string literal or owned text; `buf` is owned text
    /// (the D7 `UBAH` mode checks make it a mutable whole local).
    pub(super) fn check_io_arguments(&mut self, name: &str, args: &[HirExpr], span: Span) {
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
    pub(super) fn check_io_gate(&mut self, name: &str, span: Span) {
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

    /// LG-006: target classes with no defined runtime failure action. Hosted
    /// Linux x86_64 (syscall) and freestanding (`llvm.trap`) define one;
    /// `Unspecified` has no lowering, so nothing target-dependent is rejected.
    fn target_lacks_runtime_failure_action(&self) -> bool {
        matches!(
            self.io_gate.target,
            TargetClass::Wasm | TargetClass::HostedOther
        )
    }

    pub(super) fn check_target_runtime_failure(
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
}
