// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
//! Codegen coordinator: lowers ValidatedHir to LLVM IR and objects via the public compile entry points. No semantic policy; sealed children extend LlvmCompiler by concern.

use crate::ffi::{CallableRegistry, CallableSignature};
use crate::os::target::{
    build_target_machine, build_target_machine_with_arch, set_module_target_facts,
    CompilationTarget, OutputKind,
};
use crate::types::layout::LayoutEngine;
use crate::types::{PrimitiveType, StructLayout, StructLayoutId, TypeId, TypeKind, TypeRegistry};
use anyhow::{anyhow, Context as AnyhowContext, Result};
use inkwell::basic_block::BasicBlock;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::Module;
use inkwell::passes::PassBuilderOptions;
use inkwell::types::{BasicType, BasicTypeEnum, IntType, StructType};
use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue, IntValue, PointerValue};
use inkwell::AddressSpace;
use inkwell::IntPredicate;
use std::collections::HashMap;
use std::path::Path;

mod abi;
mod aggregates;
mod calls;
mod context;
mod control_flow;
mod expressions;
mod failure;
mod functions;
mod io;
mod memory;
mod numerics;
mod question;
mod statements;
mod target;
mod text;
mod types;

use abi::StructFields;
pub use context::LlvmCompiler;
use failure::RuntimeFailure;
pub use failure::{index_oob_emergency_record, runtime_emergency_record};
#[cfg(test)]
use io::{
    io_code, IO_EINTR_RETRIES, IO_OPEN_WRITE_FLAGS, IO_OPEN_WRITE_MODE, IO_TAG_INTERRUPTED,
    IO_TAG_NOT_FOUND, IO_TAG_OTHER, IO_TAG_PERMISSION_DENIED,
};
pub use memory::{MemoryIntegrityPlan, PhysicalMemoryAccessPlan};
#[cfg(test)]
use target::linux_x86_64::*;
#[cfg(test)]
use target::{index_failure_action, IndexFailureAction};
use target::{runtime_failure_action, HostedSyscall, TargetPolicy};
pub use types::basic_type_fn_type;
pub use types::wrap_width_int_type;

pub struct CodegenOptions {
    pub module_name: String,
    pub emit_ir: bool,
    pub secure: bool,
    pub target: CompilationTarget,
    /// The object becomes a native program at once: no other object may see its
    /// functions, so one named `malloc` does not replace the C function.
    pub linked: bool,
    /// Keep the pre-O2 native object path; freestanding and wasm ignore it.
    pub no_optimize: bool,
    /// Measure the time of the passes for `--timings`.
    pub timed: bool,
}

pub struct CodegenArtifact {
    pub object_path: std::path::PathBuf,
    pub ir_path: Option<std::path::PathBuf>,
    /// The passes ran. The time is zero unless it was asked for.
    pub passes: Option<std::time::Duration>,
}

/// Process status of the D1 hosted failure action (Linux x86_64).
pub const HOSTED_RUNTIME_FAILURE_STATUS: i64 = 70;

/// Name of the per-module noreturn function every array bounds guard calls.
pub const INDEX_OOB_FAILURE_FN: &str = "__logicodex_index_oob";

/// Name of the per-module noreturn function every text capacity guard calls.
pub const TEXT_CAPACITY_FAILURE_FN: &str = "__logicodex_text_capacity";

/// Backend trait for HIR-based codegen (the single compilation engine).
pub trait CodegenBackend {
    fn compile_hir_module(
        &mut self,
        module: &crate::hir::HirModule,
        options: &CodegenOptions,
    ) -> Result<CodegenArtifact>;
}

/// Canonical entry point for HIR-to-object compilation (.ldx -> object file).
/// The frozen callable metadata, FFI registry, and capability policy are
/// defensively validated before LLVM construction; LLVM consumes the resulting
/// `ValidatedHir` artifact.
pub fn compile_lowered(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
) -> Result<CodegenArtifact> {
    compile_lowered_with_gate(
        lowered,
        object_path,
        options,
        callables,
        types,
        policy,
        crate::semantic_gate::IoGate::deny_all(),
    )
}

/// `compile_lowered` with the I/O gate the production check used (A17-1).
/// The gate is only forwarded to defensive validation; codegen decides nothing
/// about I/O availability.
pub fn compile_lowered_with_gate(
    lowered: &crate::hir::LoweredModule,
    object_path: &Path,
    options: &CodegenOptions,
    callables: CallableRegistry,
    types: TypeRegistry,
    policy: crate::ffi::CapabilityPolicy,
    io_gate: crate::semantic_gate::IoGate,
) -> Result<CodegenArtifact> {
    let validated = crate::semantic_gate::validate_lowered_module_for_codegen(
        lowered.clone(),
        types,
        callables,
        policy,
        io_gate,
    )
    .map_err(|diagnostics| {
        anyhow!(
            "semantic gate rejected lowered codegen input:\n{}",
            diagnostics
                .iter()
                .map(|d| {
                    format!(
                        "[{:?}] {}",
                        d.code,
                        crate::messages::data(d.template(), d.fields())
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        )
    })?;
    compile_validated(validated, object_path, options)
}

/// Compile an artifact that has already passed the semantic gate.
///
/// This entry point cannot be called with plain HIR: only `semantic_gate` can
/// construct the `ValidatedHir` value it consumes.
///
/// ```compile_fail
/// use logicodex::codegen;
/// use logicodex::hir::LoweredModule;
/// # let lowered: LoweredModule = todo!();
/// # let path = std::path::Path::new("out.o");
/// # let options = todo!();
/// codegen::compile_validated(lowered, path, &options);
/// ```
///
/// ```compile_fail
/// use logicodex::semantic_gate::ValidatedHir;
/// let _ = ValidatedHir::new(todo!(), todo!(), todo!(), todo!());
/// ```
pub fn compile_validated(
    validated: crate::semantic_gate::ValidatedHir,
    object_path: &Path,
    options: &CodegenOptions,
) -> Result<CodegenArtifact> {
    let (lowered, types, callables, _policy) = validated.into_codegen_parts();
    let hir_module = &lowered.module;

    let context = Context::create();
    let mut compiler = LlvmCompiler::new(&context, &options.module_name)
        .with_callables(callables, types)
        .with_callable_signatures(lowered.callable_signatures.clone())
        .with_target(options.target);

    // Phase 1: register every HIR struct type before any callable
    // predeclaration or declaration, so struct-bearing parameters/returns
    // never depend on source order. Struct layouts come from the TypeRegistry
    // produced upstream; codegen computes no layout of its own. A failed
    // registration is fatal.
    for item in &hir_module.items {
        if let crate::hir::HirItem::Struct(struct_decl) = &item.node {
            compiler.register_hir_struct(struct_decl)?;
        }
    }

    // Pre-declare all callable functions so they're available during HIR
    // codegen. A predeclaration failure is fatal, never a warning.
    compiler.predeclare_callables()?;

    // Phase 2: declare every user function and user extern (in source order)
    // under its exact frozen identity before emitting bodies, so forward calls
    // resolve.
    for item in &hir_module.items {
        match &item.node {
            crate::hir::HirItem::Function(function) => {
                compiler.declare_hir_function(function)?;
            }
            crate::hir::HirItem::ExternFunction(extern_fn) => {
                compiler.emit_hir_extern_function(extern_fn)?;
            }
            crate::hir::HirItem::Struct(_)
            | crate::hir::HirItem::Enum(_)
            | crate::hir::HirItem::Const(_) => {}
        }
    }

    // Phase 3: emit function bodies.
    for item in &hir_module.items {
        match &item.node {
            crate::hir::HirItem::Function(function) => {
                compiler.emit_hir_function(function, options.target)?;
            }
            // Registered in phase 1 / declared in phase 2.
            crate::hir::HirItem::Enum(_)
            | crate::hir::HirItem::Struct(_)
            | crate::hir::HirItem::ExternFunction(_)
            | crate::hir::HirItem::Const(_) => {}
        }
    }

    let hosted = matches!(options.target, CompilationTarget::Native);
    let freestanding = options.target.is_freestanding();
    if hosted {
        // C reads an `int` from `main`; a kernel runtime reads 64 bits.
        compiler.wrap_entry_point(context.i32_type())?;
        if options.linked {
            compiler.hide_own_functions();
        }
    } else if freestanding {
        compiler.wrap_entry_point(context.i64_type())?;
        if let Some(body) = compiler.module.get_function("__ldx_user_main") {
            body.set_linkage(inkwell::module::Linkage::Internal);
        }
    }

    // Class I (A19-2 1.3): invalid IR for a checked program is a compiler defect,
    // reported under the ICE header. Known reproducer: LG-001.
    compiler
        .module
        .verify()
        .map_err(|e| anyhow!("LLVM module verification failed:\n{e}"))?;

    let output_kind = if options.target.is_freestanding() {
        OutputKind::FreestandingObject
    } else if options.target.is_wasm() {
        OutputKind::WasmModule
    } else {
        OutputKind::Object
    };
    // Use architecture-specific target machine for freestanding
    let target_machine = if let Some(arch) = options.target.arch() {
        build_target_machine_with_arch(output_kind, arch)?
    } else {
        build_target_machine(output_kind)?
    };
    let emit_key = if options.target.is_wasm() {
        "codegen.emit_wasm_failed"
    } else {
        "codegen.emit_object_failed"
    };
    // Hosted native and freestanding: the passes and the rules for the stack are
    // applied to a clone, so that `--emit-ir` still prints the module that had none.
    let optimize = !options.no_optimize
        && (freestanding
            || hosted && (options.linked || !has_llvm_helper_collision(&compiler.module)));
    let prepared = (hosted || freestanding).then(|| compiler.module.clone());
    if let Some(clone) = prepared.as_ref().filter(|_| freestanding) {
        keep_to_kernel_rules(&context, clone);
    }
    let mut passes = None;
    if let Some(clone) = prepared.as_ref().filter(|_| optimize) {
        let start = options.timed.then(std::time::Instant::now);
        set_module_target_facts(clone, &target_machine);
        if options.linked {
            rename_internal_functions_for_optimization(clone);
        }
        clone
            .run_passes("default<O2>", &target_machine, PassBuilderOptions::create())
            .and_then(|()| clone.verify())
            .map_err(|e| anyhow!("LLVM optimization passes failed:\n{e}"))?;
        passes = Some(start.map_or_else(Default::default, |start| start.elapsed()));
    }
    if let Some(clone) = prepared.as_ref().filter(|_| hosted) {
        touch_each_stack_page(&context, clone);
    }
    target_machine
        .write_to_file(
            prepared.as_ref().unwrap_or(&compiler.module),
            inkwell::targets::FileType::Object,
            object_path,
        )
        .map_err(|e| output_write_error(emit_key, object_path, &e.to_string()))?;

    let ir_path = if options.emit_ir {
        let mut ir_path = object_path.to_path_buf();
        ir_path.set_extension("ll");
        // The printed text is the module after the backend ran on it.
        if prepared.is_some() {
            target_machine
                .write_to_memory_buffer(&compiler.module, inkwell::targets::FileType::Object)
                .map_err(|e| output_write_error(emit_key, object_path, &e.to_string()))?;
        }
        compiler
            .module
            .print_to_file(&ir_path)
            .map_err(|e| output_write_error("codegen.write_ir_failed", &ir_path, &e.to_string()))?;
        Some(ir_path)
    } else {
        None
    };

    Ok(CodegenArtifact {
        object_path: object_path.to_path_buf(),
        ir_path,
        passes,
    })
}

/// Class U (A19-2 1.3): an output file the environment would not let us write
/// (read-only or missing directory, full disk). The OS error text is passed
/// as a field and is not translated.
fn output_write_error(key: &str, path: &Path, os_error: &str) -> anyhow::Error {
    anyhow::Error::new(crate::messages::CatalogError::new(
        key,
        &[
            ("path", path.display().to_string()),
            ("os_error", os_error.to_string()),
        ],
    ))
}

/// LLVM may add calls to these C helpers by name during optimization.
const LLVM_HELPER_NAMES: &[&str] = &["memcpy", "memmove", "memset", "memcmp", "bcmp", "strlen"];

fn rename_internal_functions_for_optimization(module: &Module<'_>) {
    let names: Vec<String> = module
        .get_functions()
        .filter(|function| function.get_linkage() == inkwell::module::Linkage::Internal)
        .map(|function| String::from_utf8_lossy(function.get_name().to_bytes()).into_owned())
        .collect();
    for name in names {
        if let Some(function) = module.get_function(&name) {
            function.as_global_value().set_name(&format!("{name}.ldx"));
        }
    }
}

/// Two rules for code that runs without an operating system. An interrupt uses the
/// stack of the code that it stops, so no function keeps data below its stack
/// pointer. And no C library is there, so LLVM makes no call to `memcpy` or `memset`.
fn keep_to_kernel_rules(context: &Context, module: &Module<'_>) {
    use inkwell::attributes::{Attribute, AttributeLoc};
    let no_red_zone = Attribute::get_named_enum_kind_id("noredzone");
    let no_red_zone = context.create_enum_attribute(no_red_zone, 0);
    let no_helpers = context.create_string_attribute("no-builtins", "");
    for function in module.get_functions() {
        if function.count_basic_blocks() > 0 {
            function.add_attribute(AttributeLoc::Function, no_red_zone);
            function.add_attribute(AttributeLoc::Function, no_helpers);
        }
    }
}

/// A function with a large frame writes to each new page of the stack in order.
/// So a full stack is met at its end, where the runtime reports error 1009, and
/// a large frame never steps over the guard page into other memory.
fn touch_each_stack_page(context: &Context, module: &Module<'_>) {
    let probes = context.create_string_attribute("probe-stack", "inline-asm");
    for function in module.get_functions() {
        if function.count_basic_blocks() > 0 {
            function.add_attribute(inkwell::attributes::AttributeLoc::Function, probes);
        }
    }
}

fn has_llvm_helper_collision(module: &Module<'_>) -> bool {
    LLVM_HELPER_NAMES.iter().any(|name| {
        module
            .get_function(name)
            .is_some_and(|function| function.count_basic_blocks() > 0)
    })
}

#[cfg(test)]
mod tests;
