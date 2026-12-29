//! Callable metadata integrity checks: signatures of builtins and canonical constructors. Sealed child of semantic_gate. Add new builtin signature rules here.
use super::context::SemanticContext;
use super::io::io_intrinsic_capability;
use super::text::text_intrinsic_spec;
use crate::hir::exchange_callable;
use crate::hir::{
    HirCallableKind, HirCallableSignature, HirCallableValueUse, HirItem, LoweredModule,
};
use crate::span::{DiagnosticCode, Span};
use crate::types::{CallableId, TypeId};
use std::collections::HashMap;

/// Frozen language-level callable metadata carried by `LoweredModule`.
pub(super) type CallableSignatures = HashMap<CallableId, HirCallableSignature>;

impl SemanticContext {
    /// Fail closed on missing, duplicate, stale, inconsistent, or
    /// provenance-invalid frozen callable metadata before any other semantic
    /// check (and therefore before any LLVM construction) runs.
    pub(super) fn check_callable_metadata_integrity(&mut self, lowered: &LoweredModule) {
        let signatures = &lowered.callable_signatures;

        let mut declarations: HashMap<&str, Vec<HirCallableKind>> = HashMap::new();
        for item in &lowered.module.items {
            let declared = match &item.node {
                HirItem::Function(function) => {
                    Some((function.name.as_str(), HirCallableKind::Function))
                }
                HirItem::Struct(decl) => Some((decl.name.as_str(), HirCallableKind::Constructor)),
                HirItem::ExternFunction(ext) => {
                    Some((ext.name.as_str(), HirCallableKind::UserExtern))
                }
                HirItem::Enum(_) | HirItem::Const(_) => None,
            };
            if let Some((name, kind)) = declared {
                declarations.entry(name).or_default().push(kind);
            }
        }

        // Table-level integrity: exact identity keys, unique names, coherent
        // shapes, canonical builtins, and no metadata without a declaration.
        let mut by_name: HashMap<&str, CallableId> = HashMap::new();
        let mut keys: Vec<&CallableId> = signatures.keys().collect();
        keys.sort_by_key(|id| id.0);
        for key in keys {
            let signature = &signatures[key];
            if *key != signature.callable {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_key_mismatch",
                    &[
                        ("key", format!("{key:?}")),
                        ("identity", format!("{:?}", signature.callable)),
                    ],
                );
            }
            if signature.params.len() != signature.param_enums.len() {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_param_enum_count",
                    &[
                        ("name", signature.name.to_string()),
                        ("param_count", signature.params.len().to_string()),
                        ("enum_count", signature.param_enums.len().to_string()),
                    ],
                );
            }
            // A missing mode reads as `Let`; only user functions may declare others.
            if signature.kind != HirCallableKind::Function
                && !(signature.kind == HirCallableKind::Builtin
                    && (text_intrinsic_spec(&signature.name).is_some()
                        || io_intrinsic_capability(&signature.name).is_some()
                        || signature.name == "array_len"))
                && signature
                    .param_modes
                    .iter()
                    .any(|mode| *mode != crate::ast::ParamMode::Let)
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_param_modes_inconsistent",
                    &[("name", signature.name.to_string())],
                );
            }
            if let Some(previous) = by_name.insert(signature.name.as_str(), *key) {
                if previous != *key {
                    self.push_callable_metadata_error(
                        Span::unknown(),
                        "semantic_gate.callable_metadata_duplicate_identity",
                        &[("name", signature.name.to_string())],
                    );
                }
            }
            if signature.kind == HirCallableKind::Builtin {
                let provenance_matches = lowered
                    .builtin_provenance
                    .get(&signature.name)
                    .is_some_and(|callable| callable == key);
                if !provenance_matches || !self.is_canonical_builtin_signature(signature) {
                    self.push_callable_metadata_error(
                        Span::unknown(),
                        "semantic_gate.callable_builtin_invalid_shape",
                        &[("name", signature.name.to_string())],
                    );
                }
            } else if !declarations
                .get(signature.name.as_str())
                .is_some_and(|kinds| kinds.contains(&signature.kind))
            {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_metadata_without_declaration",
                    &[("name", signature.name.to_string())],
                );
            }
        }
        let mut provenance: Vec<(&String, &CallableId)> =
            lowered.builtin_provenance.iter().collect();
        provenance.sort_by_key(|(name, _)| *name);
        for (name, callable) in provenance {
            if !matches!(
                signatures.get(callable),
                Some(signature)
                    if signature.kind == HirCallableKind::Builtin && signature.name == *name
            ) {
                self.push_callable_metadata_error(
                    Span::unknown(),
                    "semantic_gate.callable_builtin_provenance_invalid",
                    &[("name", name.to_string())],
                );
            }
        }

        // Declaration-level integrity: every callable declaration is bound to
        // exactly one frozen signature of the same kind, name, and shape.
        // Functions and user externs carry their exact CallableId and are
        // indexed by it; struct declarations carry none, so their constructor
        // is verified through the unique-name table established above. Names
        // that are declared more than once are reported as DuplicateDefinition.
        for item in &lowered.module.items {
            let (name, kind, exact_id) = match &item.node {
                HirItem::Function(function) => (
                    function.name.as_str(),
                    HirCallableKind::Function,
                    Some(function.callable),
                ),
                HirItem::Struct(decl) => (decl.name.as_str(), HirCallableKind::Constructor, None),
                HirItem::ExternFunction(ext) => (
                    ext.name.as_str(),
                    HirCallableKind::UserExtern,
                    Some(ext.callable),
                ),
                HirItem::Enum(_) | HirItem::Const(_) => continue,
            };
            let indexed = match exact_id {
                Some(callable) => signatures.get(&callable),
                None => by_name
                    .get(name)
                    .and_then(|callable| signatures.get(callable)),
            };
            let signature = indexed.filter(|signature| {
                signature.kind == kind
                    && signature.name == name
                    && exact_id.is_none_or(|id| id == signature.callable)
            });
            let Some(signature) = signature else {
                self.push_callable_metadata_error(
                    item.span,
                    "semantic_gate.callable_metadata_missing_or_inconsistent",
                    &[("name", name.to_string())],
                );
                continue;
            };
            if declarations.get(name).is_some_and(|kinds| kinds.len() > 1) {
                continue;
            }
            // Frozen enum annotations must equal the declaration-side
            // annotations carried by HIR (read from the AST, independently of
            // the frozen metadata). Parameters/fields are compared before the
            // return; both precede the shape check below.
            match &item.node {
                HirItem::Function(function) => {
                    if signature.param_enums != function.declaration_param_enums {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_param_enums_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    let declared: Vec<_> = function.params.iter().map(|param| param.mode).collect();
                    let width = signature.param_modes.len().max(declared.len());
                    if (0..width).any(|idx| {
                        signature.param_modes.get(idx).copied().unwrap_or_default()
                            != declared.get(idx).copied().unwrap_or_default()
                    }) {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_param_modes_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    if signature.return_enum != function.declaration_return_enum {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_function_return_enum_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                }
                HirItem::Struct(decl) => {
                    if signature.param_enums != decl.declaration_field_enums {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_constructor_field_enums_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                    // A constructor returns its struct, never an enum.
                    if signature.return_enum.is_some() {
                        self.push_callable_metadata_error(
                            Span::unknown(),
                            "semantic_gate.callable_constructor_return_enum_inconsistent",
                            &[("name", name.to_string())],
                        );
                    }
                }
                HirItem::ExternFunction(_) | HirItem::Enum(_) | HirItem::Const(_) => {}
            }
            let expected_value_use = |return_type| {
                if self.is_unit_type(return_type) {
                    HirCallableValueUse::StatementOnly
                } else {
                    HirCallableValueUse::Value
                }
            };
            let shape_matches = match &item.node {
                HirItem::Function(function) => {
                    signature.params
                        == function
                            .params
                            .iter()
                            .map(|param| param.ty.id)
                            .collect::<Vec<_>>()
                        && signature.return_type == function.return_type.id
                        && !signature.is_variadic
                        && signature.value_use == expected_value_use(function.return_type.id)
                }
                HirItem::Struct(decl) => {
                    signature.params
                        == decl
                            .fields
                            .iter()
                            .map(|field| field.ty.id)
                            .collect::<Vec<_>>()
                        && self.is_canonical_constructor_return(&decl.name, signature.return_type)
                        && !signature.is_variadic
                        && signature.value_use == HirCallableValueUse::Value
                }
                HirItem::ExternFunction(ext) => {
                    signature.params == ext.params
                        && signature.return_type == ext.return_type
                        && signature.is_variadic == ext.is_variadic
                        && signature.value_use == expected_value_use(ext.return_type)
                }
                HirItem::Enum(_) | HirItem::Const(_) => true,
            };
            if !shape_matches {
                self.push_callable_metadata_error(
                    item.span,
                    "semantic_gate.callable_shape_mismatch",
                    &[("name", name.to_string())],
                );
            }
            // Struct-by-value FFI signatures have no supported foreign ABI;
            // reject them here rather than failing inside LLVM construction.
            if signature.kind == HirCallableKind::UserExtern {
                let struct_typed = signature
                    .params
                    .iter()
                    .chain(std::iter::once(&signature.return_type))
                    .any(|ty| {
                        matches!(self.types.get(*ty), Some(crate::types::TypeKind::Struct(_)))
                    });
                let uses_text = signature
                    .params
                    .iter()
                    .chain(std::iter::once(&signature.return_type))
                    .any(|ty| self.text_capacity(*ty).is_some());
                // Q26B2-9 precedence: owned text is reported first, by
                // `check_owned_text_declarations`.
                if struct_typed && !uses_text {
                    self.push_error(
                        DiagnosticCode::FfiBoundaryViolation,
                        item.span,
                        "semantic_gate.extern_struct_by_value",
                        &[("name", name.to_string())],
                    );
                }
            }
        }

        // Reference-level integrity: every call and spawn target resolves to
        // frozen metadata, and call result stamps are not stale.
        for item in &lowered.module.items {
            if let HirItem::Function(function) = &item.node {
                self.check_callable_references_in_block(&function.body, signatures);
            }
        }
    }

    /// A struct constructor returns exactly the struct type of its own
    /// declaration: the interned `Struct` kind of the layout registered under
    /// that name (the identity lowering assigned). Unknown or out-of-range
    /// type ids never match.
    fn is_canonical_constructor_return(&self, struct_name: &str, return_type: TypeId) -> bool {
        let Some((layout, _)) = self.types.find_struct_by_name(struct_name) else {
            return false;
        };
        matches!(
            self.types.get(return_type),
            Some(crate::types::TypeKind::Struct(id)) if *id == layout
        )
    }

    fn is_canonical_builtin_signature(&self, signature: &HirCallableSignature) -> bool {
        let ids = self.types.primitive_ids();
        let shape = |return_type, value_use| {
            signature.return_type == return_type
                && signature.return_enum.is_none()
                && signature.value_use == value_use
                && signature.param_enums.iter().all(Option::is_none)
        };
        let common = shape(ids.unit, HirCallableValueUse::StatementOnly);
        let text_intrinsic = |modes: &[crate::ast::ParamMode]| {
            signature.params.is_empty()
                && signature.is_variadic
                && signature.param_modes.as_slice() == modes
        };
        use crate::ast::ParamMode;
        if let Some((_, swap)) = exchange_callable(&signature.name) {
            let shaped = if swap {
                common
            } else {
                shape(signature.return_type, HirCallableValueUse::Value)
            };
            return shaped && text_intrinsic(&[]);
        }
        match signature.name.as_str() {
            "text_len" | "array_len" => {
                return shape(ids.i64_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_eq" => {
                return shape(ids.bool_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_byte_at" | "text_scalar_count" => {
                return shape(ids.i64_, HirCallableValueUse::Value) && text_intrinsic(&[])
            }
            "text_append" | "text_copy" | "text_push_byte" | "text_append_i64" => {
                return common && text_intrinsic(&[ParamMode::Inout, ParamMode::Let])
            }
            "text_clear" => return common && text_intrinsic(&[ParamMode::Inout]),
            "text_slice" => {
                return common
                    && text_intrinsic(&[
                        ParamMode::Inout,
                        ParamMode::Let,
                        ParamMode::Let,
                        ParamMode::Let,
                    ])
            }
            "file_exists" => {
                return shape(ids.bool_, HirCallableValueUse::Value)
                    && text_intrinsic(&[ParamMode::Let])
            }
            "file_read_text" | "file_read_at" | "file_write_text" | "stdin_read_line"
            | "stdout_write" | "stderr_write" => {
                let modes: &[ParamMode] = match signature.name.as_str() {
                    "file_read_text" => &[ParamMode::Let, ParamMode::Inout],
                    "file_read_at" => &[ParamMode::Let, ParamMode::Let, ParamMode::Inout],
                    "file_write_text" => &[ParamMode::Let, ParamMode::Let],
                    "stdin_read_line" => &[ParamMode::Inout],
                    _ => &[ParamMode::Let],
                };
                // The return type is the built-in `Result<I64, IoError>` instance.
                // A program without an I/O call has no instance; the callable
                // then keeps its `I64` placeholder, which nothing can reference.
                let returns_result = match self
                    .types
                    .find_struct_by_name(crate::hir::IO_RESULT_INSTANCE)
                {
                    Some((layout, _)) => matches!(
                        self.types.get(signature.return_type),
                        Some(crate::types::TypeKind::Struct(id)) if *id == layout
                    ),
                    None => signature.return_type == ids.i64_,
                };
                return returns_result
                    && signature.return_enum.is_none()
                    && signature.value_use == HirCallableValueUse::Value
                    && signature.param_enums.iter().all(Option::is_none)
                    && text_intrinsic(modes);
            }
            _ => {}
        }
        common
            && match signature.name.as_str() {
                "print" => signature.params.is_empty() && signature.is_variadic,
                "logicodex_sleep" => signature.params == [ids.i64_] && !signature.is_variadic,
                "logicodex_yield" => signature.params.is_empty() && !signature.is_variadic,
                _ => false,
            }
    }

    pub(super) fn push_missing_callable_metadata(&mut self, callee: CallableId, span: Span) {
        self.push_callable_metadata_error(
            span,
            "semantic_gate.callable_metadata_missing_reference",
            &[("callee", format!("{callee:?}"))],
        );
    }

    pub(super) fn push_callable_metadata_error(
        &mut self,
        span: Span,
        id: &'static str,
        fields: &[(&'static str, String)],
    ) {
        self.push_error(DiagnosticCode::CallableMetadataIntegrity, span, id, fields);
    }
}
