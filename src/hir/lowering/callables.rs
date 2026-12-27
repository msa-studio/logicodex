//! Lowering of callables: builtin callable registration, IO result returns and channel references. Registers signatures only; semantic_gate validates them. New builtin callables go here.
use super::expressions::{i64_ref, retype_to_expected};
use crate::ast;
use crate::hir::builtins::*;
use crate::hir::model::*;
use crate::hir::LoweringContext;
use crate::span::Span;
use crate::types::{CallableId, PrimitiveType, TypeId};

impl<'a> LoweringContext<'a> {
    pub(in crate::hir) fn register_builtin_callables(&mut self) {
        // Register built-in callables. `print` is always available; the runtime
        // ABI builtins below are backed by the std/runtime profile assembly
        // (logicodex_sleep -> nanosleep, logicodex_yield -> sched_yield).
        let unit = self.types.primitive(PrimitiveType::Unit);
        let i64_type = self.types.primitive(PrimitiveType::I64);
        for (name, params, is_variadic) in [
            ("print", Vec::new(), true),
            ("logicodex_sleep", vec![i64_type], false),
            ("logicodex_yield", Vec::new(), false),
        ] {
            let callable = self.symbols.define_callable(name.to_string());
            self.symbols.set_callable_params(callable, params.clone());
            self.symbols
                .set_callable_param_enums(callable, vec![None; params.len()]);
            self.symbols.set_callable_return(callable, unit);
            self.symbols.set_callable_return_enum(callable, None);
            self.symbols.set_callable_policy(
                callable,
                HirCallableKind::Builtin,
                is_variadic,
                HirCallableValueUse::StatementOnly,
            );
        }

        // M13 D8 owned-text intrinsics and AR-3 `array_len`. They are monomorphic per call site, so
        // they carry no fixed parameter types (like `print`); `semantic_gate`
        // types each call. Only the canonical English names exist here.
        let bool_type = self.types.primitive(PrimitiveType::Bool);
        for (name, return_type, value_use, modes) in [
            ("text_len", i64_type, HirCallableValueUse::Value, Vec::new()),
            (
                "text_append",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![ast::ParamMode::Inout, ast::ParamMode::Let],
            ),
            ("text_eq", bool_type, HirCallableValueUse::Value, Vec::new()),
            (
                "text_copy",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![ast::ParamMode::Inout, ast::ParamMode::Let],
            ),
            (
                "text_clear",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![ast::ParamMode::Inout],
            ),
            (
                "text_slice",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![
                    ast::ParamMode::Inout,
                    ast::ParamMode::Let,
                    ast::ParamMode::Let,
                    ast::ParamMode::Let,
                ],
            ),
            (
                "text_byte_at",
                i64_type,
                HirCallableValueUse::Value,
                Vec::new(),
            ),
            (
                "text_push_byte",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![ast::ParamMode::Inout, ast::ParamMode::Let],
            ),
            (
                "text_append_i64",
                unit,
                HirCallableValueUse::StatementOnly,
                vec![ast::ParamMode::Inout, ast::ParamMode::Let],
            ),
            (
                "text_scalar_count",
                i64_type,
                HirCallableValueUse::Value,
                Vec::new(),
            ),
            // AR-3 `core.array` Stage 1: compile-time length of a fixed array.
            // Same call-site typing as the text intrinsics above.
            (
                "array_len",
                i64_type,
                HirCallableValueUse::Value,
                Vec::new(),
            ),
        ] {
            let callable = self.symbols.define_callable(name.to_string());
            self.symbols.set_callable_params(callable, Vec::new());
            self.symbols.set_callable_param_enums(callable, Vec::new());
            self.symbols.set_callable_param_modes(callable, modes);
            self.symbols.set_callable_return(callable, return_type);
            self.symbols.set_callable_return_enum(callable, None);
            self.symbols
                .set_callable_policy(callable, HirCallableKind::Builtin, true, value_use);
        }

        // Stage B PR-17 I/O intrinsics (RFC-B-IO IO-4). Call-site typed like the
        // text intrinsics. The `Result<I64, IoError>` return type is only known
        // once the monomorphizer's instance struct is interned, so it is set by
        // `set_io_result_returns`; `file_exists` returns `Bool`.
        for (name, return_type, modes) in [
            (
                "file_read_text",
                i64_type,
                vec![ast::ParamMode::Let, ast::ParamMode::Inout],
            ),
            (
                "file_read_at",
                i64_type,
                vec![
                    ast::ParamMode::Let,
                    ast::ParamMode::Let,
                    ast::ParamMode::Inout,
                ],
            ),
            (
                "file_write_text",
                i64_type,
                vec![ast::ParamMode::Let, ast::ParamMode::Let],
            ),
            ("file_exists", bool_type, vec![ast::ParamMode::Let]),
            ("stdin_read_line", i64_type, vec![ast::ParamMode::Inout]),
            ("stdout_write", i64_type, vec![ast::ParamMode::Let]),
            ("stderr_write", i64_type, vec![ast::ParamMode::Let]),
        ] {
            let callable = self.symbols.define_callable(name.to_string());
            self.symbols.set_callable_params(callable, Vec::new());
            self.symbols.set_callable_param_enums(callable, Vec::new());
            self.symbols.set_callable_param_modes(callable, modes);
            self.symbols.set_callable_return(callable, return_type);
            self.symbols.set_callable_return_enum(callable, None);
            self.symbols.set_callable_policy(
                callable,
                HirCallableKind::Builtin,
                true,
                HirCallableValueUse::Value,
            );
        }
    }

    /// Point the `Result<I64, IoError>`-returning I/O intrinsics at the
    /// instance struct the monomorphizer forced (A17-1 / AUD-1 extension). A
    /// program that calls no I/O intrinsic has no such instance and keeps the
    /// placeholder, which nothing can reference.
    pub(in crate::hir) fn set_io_result_returns(&mut self) {
        let Some((layout, _)) = self.types.find_struct_by_name(IO_RESULT_INSTANCE) else {
            return;
        };
        let result_type = self.types.intern(crate::types::TypeKind::Struct(layout));
        for name in IO_RESULT_INTRINSICS {
            if let Some(callable) = self.symbols.lookup_callable(name) {
                self.symbols.set_callable_return(callable, result_type);
            }
        }
    }

    /// The fields a variant's constructor fills; `None` for every other callee.
    pub(in crate::hir) fn tagged_fields(
        &self,
        callee: CallableId,
        tag: Option<i64>,
    ) -> Option<Vec<usize>> {
        let kind = self.symbols.callable_policies.get(&callee)?.0;
        if kind != HirCallableKind::Constructor {
            return None;
        }
        let result = self.symbols.callable_return(callee)?;
        let crate::types::TypeKind::Struct(id) = self.types.resolve(result) else {
            return None;
        };
        let layout = self.types.get_struct_layout(*id)?;
        crate::types::layout::LayoutEngine::is_tagged(layout).then(|| {
            crate::types::layout::LayoutEngine::constructor_fields(layout, tag.unwrap_or(-1))
        })
    }

    /// Resolve a channel variable name to an expression that evaluates to its
    /// i64 handle. The channel was bound by `BINA ch = Channel::baru(N)`, so it
    /// is an ordinary local holding the handle. ABI-1 by-handle: the HIR carries
    /// the handle value, never a name. If the name is unknown (shouldn't happen
    /// after type-check), we emit a 0 handle so the runtime reports
    /// INVALID_HANDLE rather than producing UB.
    ///
    /// TODO(type-check): verify the resolved local has type Channel<_, _, I64>
    /// (or handle-compatible). The semantic pass does not yet enforce this.
    /// Arguments flow into the callee's frozen parameter types (A26b3-2).
    pub(in crate::hir) fn retype_call_arguments(
        &mut self,
        callee: CallableId,
        args: &mut [HirExpr],
    ) {
        let Some(params) = self.symbols.callable_params(callee).map(<[TypeId]>::to_vec) else {
            return;
        };
        let tag = match args.first().map(|arg| &arg.kind) {
            Some(HirExprKind::Literal(LiteralAst::Integer(tag))) => Some(*tag),
            _ => None,
        };
        let fields = self.tagged_fields(callee, tag);
        for (index, arg) in args.iter_mut().enumerate() {
            let field = fields.as_ref().map_or(Some(&index), |f| f.get(index));
            if let Some(param) = field.and_then(|field| params.get(*field)) {
                retype_to_expected(self.types, arg, *param);
            }
        }
    }

    pub(in crate::hir) fn lower_channel_ref(&mut self, name: &str, span: Span) -> HirExpr {
        if let Some((local, ty)) = self.symbols.lookup_local(name) {
            HirExpr {
                kind: HirExprKind::Local(local),
                ty,
                span,
            }
        } else {
            // The channel name is not in scope here. The common cause is a
            // cross-actor channel: a channel declared in main (or another
            // scope) used inside an actor body, which is lowered to a separate
            // function with its own scope. Capturing an outer channel handle
            // into an actor is NOT implemented yet (that is Channel B.1b —
            // actor capture). Rather than silently lowering to handle 0 (which
            // would deadlock at runtime), we fail honestly at compile time.
            self.push_lowering_error(
                span,
                "hir.cross_actor_channel_capture",
                &[("name", name.to_string())],
            );
            // Emit handle 0 so the rest of lowering proceeds; the diagnostic
            // above makes the build fail, so this never reaches runtime.
            HirExpr {
                kind: HirExprKind::Literal(LiteralAst::Integer(0)),
                ty: i64_ref(self.types),
                span,
            }
        }
    }
}
