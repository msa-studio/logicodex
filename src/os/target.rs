// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
use anyhow::{anyhow, Result};
use inkwell::module::Module;
use inkwell::targets::{
    CodeModel, InitializationConfig, RelocMode, Target, TargetMachine, TargetTriple,
};
use inkwell::OptimizationLevel;

/// Owner-approved LLVM 23 target contract.
///
/// Declaration and selection only: these are the frozen values LLVM 23
/// derives for the target machines selected below. Nothing here computes or
/// overrides layout; target-sensitive size, alignment, and offset decisions
/// remain owned by `LayoutEngine`.
pub mod llvm23_contract {
    /// Data layout LLVM 23 derives for x86_64 (native and freestanding).
    pub const X86_64_DATA_LAYOUT: &str =
        "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128";

    /// Data layout LLVM 23 derives for `wasm32-unknown-unknown`.
    pub const WASM32_DATA_LAYOUT: &str =
        "e-m:e-p:32:32-p10:8:8-p20:8:8-i64:64-i128:128-n32:64-S128-ni:1:10:20";

    /// Feature request passed to the WASM target machine.
    pub const WASM32_REQUESTED_FEATURES: &str = "+bulk-memory,+mutable-globals,+sign-ext";

    /// `target-features` attribute LLVM 23 emits for `WASM32_REQUESTED_FEATURES`.
    pub const WASM32_TARGET_FEATURES: &str = "-atomics,+bulk-memory,+bulk-memory-opt,\
+call-indirect-overlong,-exception-handling,-extended-const,-fp16,-gc,-multimemory,\
+multivalue,+mutable-globals,+nontrapping-fptoint,+reference-types,-relaxed-atomics,\
-relaxed-simd,+sign-ext,-simd128,-tail-call,-wide-arithmetic";
}

/// CPU architecture for freestanding targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetArch {
    X86_64,
    Aarch64,
    Riscv64,
}

impl TargetArch {
    pub fn llvm_triple(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64-unknown-none",
            Self::Aarch64 => "aarch64-unknown-none",
            Self::Riscv64 => "riscv64gc-unknown-none-elf",
        }
    }

    pub fn llvm_features(self) -> &'static str {
        match self {
            // x86_64 has SSE2 — no need for soft-float
            Self::X86_64 => "+sse2",
            // aarch64: default features include NEON
            Self::Aarch64 => "",
            // riscv64gc: includes IMAFD (integer, mult, atomics, float, double)
            Self::Riscv64 => "",
        }
    }

    pub fn code_model(self) -> CodeModel {
        match self {
            Self::X86_64 => CodeModel::Kernel,
            Self::Aarch64 => CodeModel::Small,
            Self::Riscv64 => CodeModel::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilationTarget {
    Native,
    /// Freestanding with architecture selection
    Freestanding {
        arch: TargetArch,
    },
    /// WebAssembly target — generates .wasm via LLVM WASM backend
    Wasm,
}

impl CompilationTarget {
    pub fn parse(value: &str) -> Result<Self> {
        // Support freestanding-<arch> syntax
        if value.starts_with("freestanding-") {
            let arch_str = &value["freestanding-".len()..];
            let arch = match arch_str {
                "x86_64" | "x64" => TargetArch::X86_64,
                "aarch64" | "arm64" => TargetArch::Aarch64,
                "riscv64" | "riscv" | "rv64" => TargetArch::Riscv64,
                other => {
                    return Err(anyhow!(
                        "unsupported freestanding architecture `{other}`; \
                     expected `x86_64`, `aarch64`, or `riscv64`"
                    ))
                }
            };
            return Ok(Self::Freestanding { arch });
        }

        match value {
            "native" | "host" => Ok(Self::Native),
            "freestanding" => Ok(Self::Freestanding {
                arch: TargetArch::X86_64,
            }),
            "wasm" | "wasm32" => Ok(Self::Wasm),
            other => Err(anyhow!(
                "unsupported Logicodex target `{other}`; \
                 expected `native`, `host`, `freestanding`, `freestanding-x86_64`, \
                 `freestanding-aarch64`, `freestanding-riscv64`, or `wasm`"
            )),
        }
    }

    pub fn entry_symbol(self) -> &'static str {
        match self {
            Self::Native => "main",
            Self::Freestanding { .. } => "_start",
            Self::Wasm => "_start",
        }
    }

    pub fn is_freestanding(self) -> bool {
        matches!(self, Self::Freestanding { .. })
    }

    /// Check if this target is WebAssembly.
    pub fn is_wasm(self) -> bool {
        matches!(self, Self::Wasm)
    }

    /// LLVM target triple string.
    pub fn llvm_triple(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Freestanding { arch } => arch.llvm_triple(),
            Self::Wasm => "wasm32-unknown-unknown",
        }
    }

    /// Get the target architecture (for freestanding targets).
    pub fn arch(self) -> Option<TargetArch> {
        match self {
            Self::Freestanding { arch } => Some(arch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OutputKind {
    Object,
    FreestandingObject,
    /// WebAssembly module — .wasm output
    WasmModule,
}

pub fn build_target_machine(kind: OutputKind) -> Result<TargetMachine> {
    build_target_machine_with_arch(kind, TargetArch::X86_64)
}

/// Give `module` the triple and data layout of `machine`, so that LLVM passes
/// see the layout the backend uses, not the LLVM default.
pub fn set_module_target_facts(module: &Module<'_>, machine: &TargetMachine) {
    module.set_triple(&machine.get_triple());
    module.set_data_layout(&machine.get_target_data().get_data_layout());
}

/// Build target machine with architecture selection.
/// Supports x86_64 (default), aarch64, and riscv64 for freestanding targets.
pub fn build_target_machine_with_arch(kind: OutputKind, arch: TargetArch) -> Result<TargetMachine> {
    Target::initialize_all(&InitializationConfig::default());

    let (triple, cpu, features, reloc, code_model, opt_level) = match kind {
        OutputKind::Object => (
            TargetMachine::get_default_triple(),
            "generic",
            "",
            RelocMode::PIC,
            CodeModel::Default,
            OptimizationLevel::Aggressive,
        ),
        OutputKind::FreestandingObject => (
            TargetTriple::create(arch.llvm_triple()),
            match arch {
                TargetArch::X86_64 => "x86-64",
                TargetArch::Aarch64 => "generic",
                TargetArch::Riscv64 => "generic-rv64",
            },
            // Architecture-specific features (not +soft-float for x86_64)
            arch.llvm_features(),
            RelocMode::Static,
            arch.code_model(),
            OptimizationLevel::Aggressive,
        ),
        OutputKind::WasmModule => (
            TargetTriple::create("wasm32-unknown-unknown"),
            "generic",
            // WASM features — bulk-memory for memcpy, mutable-globals
            llvm23_contract::WASM32_REQUESTED_FEATURES,
            RelocMode::Static,
            CodeModel::Default,
            OptimizationLevel::Default,
        ),
    };

    let target = Target::from_triple(&triple).map_err(|e| {
        anyhow!(
            "failed to load LLVM target for {}: {e}",
            triple.as_str().to_string_lossy()
        )
    })?;
    target
        .create_target_machine(&triple, cpu, features, opt_level, reloc, code_model)
        .ok_or_else(|| {
            anyhow!(
                "failed to create LLVM target machine for {}",
                triple.as_str().to_string_lossy()
            )
        })
}
