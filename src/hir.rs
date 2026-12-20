#![allow(dead_code)]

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
mod context;
mod model;
mod symbols;

pub(crate) use builtins::IO_RESULT_INSTANCE;
pub use builtins::MATCH_PAYLOAD_PREFIX;
pub use context::LoweringContext;
pub use model::{
    AttributeAst, BinaryOpAst, BlockAst, EnumDeclAst, EnumPayloadAst, EnumVariantAst, ExprAst,
    ExternBlockAst, ExternFnAst, FieldAst, FunctionAst, HirBlock, HirCallableKind,
    HirCallableSignature, HirCallableValueUse, HirControlOrigin, HirEnumDecl, HirEnumVariant,
    HirExpr, HirExprKind, HirExternFunction, HirField, HirFunction, HirItem, HirModule, HirParam,
    HirStmt, HirStructDecl, HirTestRecord, ItemAst, LiteralAst, LoweredModule, ModuleAst, ParamAst,
    StmtAst, StructDeclAst, TestSelection, TypeAst, UnaryOpAst, VisibilityAst,
};
pub use symbols::{LocalId, SymbolId, SymbolTable};

use builtins::*;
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

/// The existing reserved-prefix diagnostic (`__ldx_`), shared by functions
/// (module lowering) and by locals, parameters and match bindings (A12-2.3).
fn reserved_prefix_diagnostic(name: &str, span: Span) -> Diagnostic {
    catalog_diagnostic(
        DiagnosticCode::ParserUnsupportedFeature,
        span,
        "hir.reserved_prefix",
        &[("name", name.to_string())],
    )
}

/// An error diagnostic whose bilingual message comes from the NR-3 catalog.
fn catalog_diagnostic(
    code: DiagnosticCode,
    span: Span,
    id: &'static str,
    fields: &[(&'static str, String)],
) -> Diagnostic {
    Diagnostic::from_catalog(code, Severity::Error, id, fields.to_vec(), span)
}

#[cfg(test)]
mod tests;
