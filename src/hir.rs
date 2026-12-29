#![allow(dead_code)]
//! HIR coordinator: module wiring, re-exports and LoweringContext diagnostics helpers only. Logic lives in sealed children; semantic_gate stays the Meaning Authority. Public surface changes need an owner decision.

// =========================================================================
// HIR and lowering contracts.
//
// Active module: the HIR types and AST->HIR lowering used by the single engine.
// (continued)
// parser, semantic analyzer, or LLVM codegen path until the roadmap activates
// HIR lowering for the executable subset.
// =========================================================================

use crate::abi::SafetyContext;
use crate::ast;
use crate::span::{Diagnostic, DiagnosticCode, Severity, Span, Spanned};
use crate::types::{
    CallableId, Mutability, PrimitiveType, TypeId, TypeKind, TypeRef, TypeRegistry,
};
use std::collections::HashMap;

mod builtins;
pub(crate) mod const_eval;
mod context;
mod lowering;
mod model;
mod symbols;
mod walk;

pub(crate) use builtins::exchange_callable;
pub(crate) use builtins::IO_RESULT_INSTANCE;
pub(crate) use builtins::MATCH_PAYLOAD_PREFIX;
pub use context::LoweringContext;
pub use lowering::graph::GraphLoweringError;
pub(crate) use model::{param_mode, pass_mode};
pub use model::{
    AttributeAst, BinaryOpAst, BlockAst, EnumDeclAst, EnumPayloadAst, EnumVariantAst, ExprAst,
    ExternBlockAst, ExternFnAst, FieldAst, FunctionAst, HirBlock, HirCallableKind,
    HirCallableSignature, HirCallableValueUse, HirConst, HirControlOrigin, HirEnumDecl,
    HirEnumVariant, HirExpr, HirExprKind, HirExternFunction, HirField, HirFunction, HirItem,
    HirMatchArm, HirMatchPattern, HirMatchScrutinee, HirModule, HirParam, HirStmt, HirStructDecl,
    HirTestRecord, HirTryPlan, ItemAst, LiteralAst, LoweredModule, MatchArmAst, MatchPatternAst,
    ModuleAst, ParamAst, StmtAst, StructDeclAst, TestSelection, TryPlanAst, TypeAst, UnaryOpAst,
    VisibilityAst,
};
pub(crate) use symbols::SourceNames;
pub use symbols::{LocalId, SymbolId, SymbolTable};
pub use walk::monomorphize;

use builtins::*;
#[cfg(test)]
use lowering::expressions::lower_expr_ast;
use lowering::generics::{catalog_diagnostic, GenericEnumDef};
use model::TEST_CALLABLE_PREFIX;

impl<'a> LoweringContext<'a> {
    fn push_lowering_diagnostic(
        &mut self,
        code: DiagnosticCode,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.diagnostics
            .push(catalog_diagnostic(code, span, id, fields));
    }

    fn push_lowering_error(
        &mut self,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.push_lowering_diagnostic(DiagnosticCode::ParserUnsupportedFeature, span, id, fields);
    }
}

// AST -> HIR conversion helpers

// =========================================================================
// Stage B generics: monomorphization (RFC-B-GEN GN-4, GN-6).
//
// Runs at the start of HIR lowering. Every distinct (generic, concrete type
// arguments) pair becomes one ordinary AST item named `generic<Arg,...>`; the
// name cannot be spelled in source, so it never collides with user items.
// Generic enum instances become structs `{ tag, one field per payload
// variant }`; construction and `match` are rewritten onto those structs. No
// generic item survives this pass, so lowering, `semantic_gate` and codegen
// only ever see concrete items, and `semantic_gate` checks each instance.
// =========================================================================

#[cfg(test)]
mod tests;
