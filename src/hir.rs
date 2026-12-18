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

#[derive(Debug, Clone, PartialEq)]
pub struct ModuleAst {
    pub items: Vec<Spanned<ItemAst>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemAst {
    Function(FunctionAst),
    Struct(StructDeclAst),
    Enum(EnumDeclAst),
    ExternBlock(ExternBlockAst),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionAst {
    pub name: String,
    pub params: Vec<ParamAst>,
    pub return_type: Option<TypeAst>,
    pub body: BlockAst,
    pub is_unsafe: bool,
    /// `true` if declared `public` (exported across module boundaries). Only
    /// consulted for module functions: a qualified call `module.fn` is allowed
    /// only when the target is public. Root/same-module calls ignore this.
    pub is_public: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamAst {
    pub name: String,
    pub ty: TypeAst,
    pub mode: ast::ParamMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockAst {
    pub statements: Vec<Spanned<StmtAst>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtAst {
    Let {
        name: String,
        ty: Option<TypeAst>,
        value: Option<ExprAst>,
        initializer_span: Span,
    },
    Assign {
        target: ExprAst,
        value: ExprAst,
        target_span: Span,
        value_span: Span,
    },
    If {
        condition: ExprAst,
        condition_span: Span,
        then_branch: BlockAst,
        else_branch: Option<BlockAst>,
        control_origin: HirControlOrigin,
    },
    While {
        condition: ExprAst,
        body: BlockAst,
    },
    Loop {
        body: BlockAst,
    },
    Break,
    Continue,
    UnsafeBlock(BlockAst),
    HardwareZone(BlockAst),
    HardwareDecl {
        name: String,
        ty: Option<TypeAst>,
        address: i64,
    },
    Expr(ExprAst),
    Return(Option<ExprAst>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprAst {
    Literal(LiteralAst),
    Variable(String),
    Binary {
        left: Box<ExprAst>,
        op: BinaryOpAst,
        right: Box<ExprAst>,
    },
    Unary {
        op: UnaryOpAst,
        expr: Box<ExprAst>,
    },
    Call {
        callee: Box<ExprAst>,
        args: Vec<ExprAst>,
        span: Span,
        arg_spans: Vec<Span>,
    },
    /// A module-qualified call, e.g. `math.add(2, 3)`. Kept distinct from Call
    /// rather than pre-resolved into a Variable callee, so the target module
    /// is explicit data on the node (truth travels with the node) instead of
    /// being re-derived from a bare name through the same-module/contextual
    /// resolution that plain Call uses. Resolved in lower_expr, which has
    /// access to the symbol table.
    QualifiedCall {
        module: String,
        function: String,
        args: Vec<ExprAst>,
    },
    Field {
        base: Box<ExprAst>,
        field: String,
    },
    /// Collections Foundation Stage 0: index expression, e.g. xs[0].
    Index {
        base: Box<ExprAst>,
        index: Box<ExprAst>,
    },
    /// Collections Foundation Stage 0: fixed array literal, e.g. [1, 2, 3].
    ArrayLiteral {
        elements: Vec<ExprAst>,
        element_spans: Vec<Span>,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
    },
    /// Semantic Result constructor. Codegen currently uses scalar ABI, but the
    /// constructor identity is preserved for diagnostics and match lowering.
    ResultOk {
        value: Box<ExprAst>,
    },
    /// Semantic Result error constructor.
    ResultErr {
        value: Box<ExprAst>,
    },
    /// Semantic Option Some constructor.
    OptionSome {
        value: Box<ExprAst>,
    },
    /// Semantic Option None constructor.
    OptionNone,
    Cast {
        expr: Box<ExprAst>,
        target: TypeAst,
    },
    // ─── Threading Expressions (A3) ───
    Spawn {
        actor_name: String,
        args: Vec<ExprAst>,
    },
    Join {
        actor_name: String,
    },
    ChannelCreate {
        capacity: Box<ExprAst>,
    },
    ChannelSend {
        channel_name: String,
        value: Box<ExprAst>,
    },
    ChannelRecv {
        channel_name: String,
    },
    /// Non-blocking channel send — returns bool
    ChannelTrySend {
        channel_name: String,
        value: Box<ExprAst>,
    },
    /// Non-blocking channel recv — returns Option<T>
    ChannelTryRecv {
        channel_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiteralAst {
    Integer(i64),
    /// Suffixed integer literal (`10i32`); range-checked by `semantic_gate`.
    TypedInteger {
        value: i128,
        ty: PrimitiveType,
    },
    /// Decimal literal as its IEEE-754 bit pattern (`F32` in the low 32 bits);
    /// finiteness is checked by `semantic_gate`.
    Float {
        bits: u64,
        ty: PrimitiveType,
    },
    Boolean(bool),
    String(String),
    Unit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeAst {
    Named(String),
    Pointer(Box<TypeAst>),
    Array {
        element: Box<TypeAst>,
        len: usize,
    },
    /// M13 D8: owned fixed-capacity text `STR[N]`.
    OwnedText {
        capacity: u32,
    },
    /// Semantic Result identity. Codegen may still lower this to i64 ABI, but
    /// HIR keeps the meaning for match lowering and diagnostics.
    Result {
        ok: Box<TypeAst>,
        err: Box<TypeAst>,
    },
    /// Semantic Option identity. Codegen may still lower this to i64 ABI.
    Option {
        some: Box<TypeAst>,
    },
    Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOpAst {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    NotEq,
    Lt,
    Lte,
    Gt,
    Gte,
    LogicalAnd,
    LogicalOr,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOpAst {
    Negate,
    LogicalNot,
    AddressOf,
    Deref,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructDeclAst {
    pub name: String,
    pub fields: Vec<FieldAst>,
    pub attributes: Vec<AttributeAst>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldAst {
    pub name: String,
    pub ty: TypeAst,
    pub visibility: VisibilityAst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisibilityAst {
    Private,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeAst {
    pub name: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDeclAst {
    pub name: String,
    pub variants: Vec<EnumVariantAst>,
    pub repr: Option<crate::types::layout::EnumReprAst>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariantAst {
    pub name: String,
    pub payload: EnumPayloadAst,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EnumPayloadAst {
    Unit,
    Tuple(Vec<TypeAst>),
    Struct(Vec<FieldAst>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExternBlockAst {
    pub abi: crate::abi::CallingConvention,
    pub functions: Vec<ExternFnAst>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExternFnAst {
    pub name: String,
    pub params: Vec<ParamAst>,
    pub return_type: TypeAst,
    pub is_variadic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirModule {
    pub items: Vec<Spanned<HirItem>>,
}

/// Durable language-level callable metadata produced by HIR lowering.
///
/// This identity space is independent from the FFI `CallableRegistry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirCallableKind {
    Function,
    Constructor,
    Builtin,
    UserExtern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirCallableValueUse {
    Value,
    StatementOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HirCallableSignature {
    pub callable: CallableId,
    pub name: String,
    pub kind: HirCallableKind,
    pub params: Vec<TypeId>,
    pub param_enums: Vec<Option<String>>,
    /// Passing mode of each parameter; `Let` for builtin, extern and
    /// constructor callables.
    pub param_modes: Vec<ast::ParamMode>,
    pub return_type: TypeId,
    pub return_enum: Option<String>,
    pub is_variadic: bool,
    pub value_use: HirCallableValueUse,
}

/// Additive lowering artifact that preserves the existing `HirModule`
/// contract while carrying language callable metadata beyond lowering.
#[derive(Debug, Clone, PartialEq)]
pub struct LoweredModule {
    pub module: HirModule,
    pub callable_signatures: HashMap<CallableId, HirCallableSignature>,
    /// Lowering-origin identity for canonical builtins. Complete callable
    /// shape and policy remain authoritative in `callable_signatures`.
    pub builtin_provenance: HashMap<String, CallableId>,
    /// PR-23 TF-1 test metadata, in source order. Only root-module tests are
    /// recorded; imported-module tests are dropped at lowering.
    pub tests: Vec<HirTestRecord>,
}

/// One native test (PR-23 TF-1, A23-2 H1). The test body is lowered to the
/// ordinary private HIR function `synthesized_callable`; the source name never
/// enters the callable namespace.
#[derive(Debug, Clone, PartialEq)]
pub struct HirTestRecord {
    pub source_name: String,
    pub synthesized_callable: CallableId,
    pub source_span: Span,
    /// Set by root lowering only (the module loader hands the root program to
    /// `lower_program_*`); never derived from a name or a span.
    pub root_module: bool,
}

/// Which test functions a root lowering keeps (PR-23 TF-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestSelection {
    /// Every test becomes a private `__ldx_test_<n>` function (check, compile).
    All,
    /// Only test `index` (0-based, source order) plus a synthesized `main` that
    /// returns literal `0` when it returns `0` and literal `1` otherwise.
    Entry(usize),
}

/// Prefix of the compiler-generated test callables (A23-2 H1).
const TEST_CALLABLE_PREFIX: &str = "__ldx_test_";

#[derive(Debug, Clone, PartialEq)]
pub enum HirItem {
    Function(HirFunction),
    Struct(HirStructDecl),
    Enum(HirEnumDecl),
    ExternFunction(HirExternFunction),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirFunction {
    /// Exact language callable identity assigned by `SymbolTable::define_callable`
    /// in the lowering pre-pass; equal to the key of this function's entry in
    /// `LoweredModule::callable_signatures`.
    pub callable: CallableId,
    pub name: String,
    pub symbol: SymbolId,
    pub params: Vec<HirParam>,
    pub return_type: TypeRef,
    pub body: HirBlock,
    pub safety: SafetyContext,
    /// Declared enum annotation of each parameter (`None` for non-enum
    /// types), read directly from the declaration's `TypeAst` before enum
    /// erasure in `lower_type`. Observational metadata for `semantic_gate`
    /// integrity only; never copied from frozen callable metadata and never
    /// consulted for typing, ABI, layout, or codegen.
    pub declaration_param_enums: Vec<Option<String>>,
    /// Declared enum annotation of the return type, read the same way.
    pub declaration_return_enum: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirParam {
    pub local: LocalId,
    pub ty: TypeRef,
    /// Passing mode (M13 D7). A calling convention, never a type.
    pub mode: ast::ParamMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirStructDecl {
    pub name: String,
    pub symbol: SymbolId,
    pub fields: Vec<HirField>,
    /// Declared enum annotation of each field (`None` for non-enum types),
    /// read directly from the declaration's `TypeAst` before enum erasure.
    /// Observational metadata for `semantic_gate` integrity only.
    pub declaration_field_enums: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirEnumDecl {
    pub symbol: SymbolId,
    pub variants: Vec<HirEnumVariant>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirExternFunction {
    pub callable: CallableId,
    /// The extern's own name and signature, captured at lowering time. Codegen
    /// declares the LLVM function directly from these, NOT by looking the
    /// CallableId up in the FFI CallableRegistry (whose id-space is independent
    /// of the SymbolTable and would alias an unrelated registered fn like a
    /// Raylib symbol). User externs live in the SymbolTable, so their truth
    /// travels with the HIR node.
    pub name: String,
    pub params: Vec<crate::types::TypeId>,
    pub return_type: crate::types::TypeId,
    pub is_variadic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirField {
    pub name: String,
    pub ty: TypeRef,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirEnumVariant {
    pub name: String,
    pub payload: Vec<TypeRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirBlock {
    pub statements: Vec<Spanned<HirStmt>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirControlOrigin {
    Plain,
    LoweredExhaustiveMatch,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HirStmt {
    Let {
        local: LocalId,
        ty: TypeRef,
        value: Option<HirExpr>,
    },
    Assign {
        target: HirExpr,
        value: HirExpr,
    },
    If {
        condition: HirExpr,
        then_branch: HirBlock,
        else_branch: Option<HirBlock>,
        control_origin: HirControlOrigin,
    },
    While {
        condition: HirExpr,
        body: HirBlock,
    },
    Loop {
        body: HirBlock,
    },
    Break {
        target_depth: u32,
    },
    Continue {
        target_depth: u32,
    },
    UnsafeBlock(HirBlock),
    HardwareZone(HirBlock),
    HardwareDecl {
        local: LocalId,
        ty: TypeRef,
        address: i64,
    },
    Expr(HirExpr),
    Return(Option<HirExpr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TypeRef,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HirExprKind {
    Literal(LiteralAst),
    Local(LocalId),
    Global(SymbolId),
    Binary {
        left: Box<HirExpr>,
        op: BinaryOpAst,
        right: Box<HirExpr>,
    },
    Unary {
        op: UnaryOpAst,
        expr: Box<HirExpr>,
    },
    Call {
        callee: CallableId,
        args: Vec<HirExpr>,
    },
    Field {
        base: Box<HirExpr>,
        field_index: usize,
        field_name: String,
    },
    /// Collections Foundation Stage 0: index expression over a local fixed array.
    Index {
        base: Box<HirExpr>,
        index: Box<HirExpr>,
    },
    /// Collections Foundation Stage 0: fixed array literal.
    ArrayLiteral {
        elements: Vec<HirExpr>,
    },
    Cast {
        expr: Box<HirExpr>,
        target: TypeRef,
    },
    /// Semantic Result Ok constructor. ABI lowering is currently scalar i64.
    ResultOk {
        value: Box<HirExpr>,
    },
    /// Semantic Result Err constructor. ABI lowering is currently scalar i64.
    ResultErr {
        value: Box<HirExpr>,
    },
    /// Semantic Option Some constructor. ABI lowering is currently scalar i64.
    OptionSome {
        value: Box<HirExpr>,
    },
    /// Semantic Option None constructor. ABI lowering is currently scalar i64.
    OptionNone,
    // ─── Threading Expressions (A3) ───
    /// Spawn an actor instance: `spawn ActorName(args)`
    Spawn {
        actor_name: String,
        /// Exact callable identity of the lowered actor function, copied from
        /// the lowering-time `SymbolTable` entry assigned in the pre-pass.
        actor_callable: CallableId,
        args: Vec<HirExpr>,
    },
    /// Wait for actor completion: `join ActorName`
    Join {
        actor_name: String,
    },
    /// Create a channel: `Channel::baru(capacity)` -> handle (ABI-1 by-handle).
    ChannelCreate {
        capacity: Box<HirExpr>,
    },
    /// Send through channel (blocking): `channel.send(value)`. ABI-1 by-handle:
    /// `channel` is an expression evaluating to the i64 channel handle.
    ChannelSend {
        channel: Box<HirExpr>,
        value: Box<HirExpr>,
    },
    /// Receive from channel (blocking): `channel.recv()`. `channel` evaluates to
    /// the i64 channel handle.
    ChannelRecv {
        channel: Box<HirExpr>,
    },
    /// Non-blocking send (backpressure): `channel.try_send(value)` → bool
    ChannelTrySend {
        channel_name: String,
        value: Box<HirExpr>,
    },
    /// Non-blocking receive (backpressure): `channel.try_recv()` → Option<T>
    ChannelTryRecv {
        channel_name: String,
    },
    /// Yield control to scheduler: `yield()`
    Yield,
    /// Sleep for milliseconds: `sleep(duration)`
    Sleep {
        duration_ms: Box<HirExpr>,
    },
    /// Receive with timeout: `channel.timeout_recv(timeout_ms)` → Result<T, Timeout>
    ChannelTimeoutRecv {
        channel_name: String,
        timeout_ms: Box<HirExpr>,
    },
}

#[derive(Debug, Default)]
pub struct SymbolTable {
    next_symbol: u32,
    next_local: u32,
    symbols: HashMap<String, SymbolId>,
    locals: Vec<HashMap<String, LocalBinding>>,
    callables: HashMap<String, CallableId>,
    callable_returns: HashMap<CallableId, TypeId>,
    callable_params: HashMap<CallableId, Vec<TypeId>>,
    callable_return_enums: HashMap<CallableId, Option<String>>,
    callable_param_enums: HashMap<CallableId, Vec<Option<String>>>,
    callable_param_modes: HashMap<CallableId, Vec<ast::ParamMode>>,
    callable_policies: HashMap<CallableId, (HirCallableKind, bool, HirCallableValueUse)>,
    /// Mangled names of callables declared `public`. A qualified cross-module
    /// call is permitted only if its resolved (mangled) target is in this set.
    public_callables: std::collections::HashSet<String>,
    /// One-shot provenance tokens for callables created by lowering itself
    /// (PR-23 test callables). A token is minted by root lowering immediately
    /// before the compiler-created items are lowered, is consumed by the first
    /// matching item and is cleared afterwards; it is never a standing
    /// name-based exemption.
    generated_callables: std::collections::HashSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalBinding {
    id: LocalId,
    ty: TypeRef,
}

impl SymbolTable {
    /// Grant one-shot provenance for a callable that lowering itself is about to
    /// create (PR-23 test callables).
    pub fn mark_generated_callable(&mut self, name: String) {
        self.generated_callables.insert(name);
    }

    /// Consume the provenance token for `name`. It is valid for exactly one
    /// item: the compiler-created one. A second item with the same spelling
    /// (user-origin, in this or any later module) finds no token and is rejected.
    pub fn take_generated_callable(&mut self, name: &str) -> bool {
        self.generated_callables.remove(name)
    }

    /// Drop every unconsumed token once the module that owned them is lowered.
    pub fn clear_generated_callables(&mut self) {
        self.generated_callables.clear();
    }

    pub fn enter_scope(&mut self) {
        self.locals.push(HashMap::new());
    }

    pub fn exit_scope(&mut self) {
        self.locals.pop();
    }

    pub fn define_symbol(&mut self, name: impl Into<String>) -> SymbolId {
        let name = name.into();
        if let Some(existing) = self.symbols.get(&name) {
            return *existing;
        }
        let id = SymbolId(self.next_symbol);
        self.next_symbol += 1;
        self.symbols.insert(name, id);
        id
    }

    pub fn lookup_symbol(&self, name: &str) -> Option<SymbolId> {
        self.symbols.get(name).copied()
    }

    pub fn define_local(&mut self, name: impl Into<String>, ty: TypeRef) -> LocalId {
        if self.locals.is_empty() {
            self.enter_scope();
        }
        let id = LocalId(self.next_local);
        self.next_local += 1;
        if let Some(scope) = self.locals.last_mut() {
            scope.insert(name.into(), LocalBinding { id, ty });
        }
        id
    }

    pub fn lookup_local(&self, name: &str) -> Option<(LocalId, TypeRef)> {
        self.locals
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).map(|binding| (binding.id, binding.ty)))
    }

    pub fn define_callable(&mut self, name: impl Into<String>) -> CallableId {
        let name = name.into();
        if let Some(existing) = self.callables.get(&name) {
            return *existing;
        }
        let id = CallableId(self.callables.len() as u32);
        self.callables.insert(name, id);
        id
    }

    pub fn lookup_callable(&self, name: &str) -> Option<CallableId> {
        self.callables.get(name).copied()
    }

    /// Record that the (mangled) callable name is exported `public`.
    pub fn mark_public(&mut self, name: impl Into<String>) {
        self.public_callables.insert(name.into());
    }

    /// Whether the (mangled) callable name was declared `public`.
    pub fn is_public_callable(&self, name: &str) -> bool {
        self.public_callables.contains(name)
    }

    /// Reverse lookup: find the name a CallableId was defined under.
    pub fn callable_name(&self, id: CallableId) -> Option<&str> {
        self.callables
            .iter()
            .find(|(_, cid)| **cid == id)
            .map(|(name, _)| name.as_str())
    }

    /// Snapshot of all callables as an id->name map (for codegen routing).
    pub fn callables_map(&self) -> HashMap<u32, String> {
        self.callables
            .iter()
            .map(|(name, id)| (id.0, name.clone()))
            .collect()
    }

    pub fn set_callable_return(&mut self, id: CallableId, ty: TypeId) {
        self.callable_returns.insert(id, ty);
    }

    pub fn callable_return(&self, id: CallableId) -> Option<TypeId> {
        self.callable_returns.get(&id).copied()
    }

    pub fn set_callable_params(&mut self, id: CallableId, params: Vec<TypeId>) {
        self.callable_params.insert(id, params);
    }

    pub fn callable_params(&self, id: CallableId) -> Option<&[TypeId]> {
        // PR 1.1 freezes complete builtin metadata for the richer lowering
        // artifact, but legacy semantic consumers interpret `Some(params)` as
        // exact arity. Preserve their pre-artifact behavior for variadic
        // builtins until PR 1.2 consumes `HirCallableSignature::is_variadic`.
        if matches!(
            self.callable_policies.get(&id),
            Some((HirCallableKind::Builtin, true, _))
        ) {
            return None;
        }
        self.callable_params.get(&id).map(Vec::as_slice)
    }

    fn set_callable_policy(
        &mut self,
        id: CallableId,
        kind: HirCallableKind,
        is_variadic: bool,
        value_use: HirCallableValueUse,
    ) {
        self.callable_policies
            .insert(id, (kind, is_variadic, value_use));
    }

    fn callable_signatures_snapshot(
        &self,
    ) -> Result<HashMap<CallableId, HirCallableSignature>, String> {
        let mut signatures = HashMap::with_capacity(self.callables.len());
        for (name, callable) in &self.callables {
            let missing = |field: &str| {
                format!(
                    "incomplete internal callable metadata for `{name}` ({callable:?}): missing {field}"
                )
            };
            let params = self
                .callable_params
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("parameter types"))?;
            let param_enums = self
                .callable_param_enums
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("parameter enum annotations"))?;
            if params.len() != param_enums.len() {
                return Err(format!(
                    "incomplete internal callable metadata for `{name}` ({callable:?}): {} parameter types but {} enum annotations",
                    params.len(),
                    param_enums.len()
                ));
            }
            // Only user functions record modes; every other callable is `Let`.
            let param_modes = self
                .callable_param_modes
                .get(callable)
                .cloned()
                .unwrap_or_else(|| vec![ast::ParamMode::Let; params.len()]);
            let return_type = self
                .callable_returns
                .get(callable)
                .copied()
                .ok_or_else(|| missing("return type"))?;
            let return_enum = self
                .callable_return_enums
                .get(callable)
                .cloned()
                .ok_or_else(|| missing("return enum annotation"))?;
            let (kind, is_variadic, value_use) = self
                .callable_policies
                .get(callable)
                .copied()
                .ok_or_else(|| missing("callable policy"))?;
            if signatures
                .insert(
                    *callable,
                    HirCallableSignature {
                        callable: *callable,
                        name: name.clone(),
                        kind,
                        params,
                        param_enums,
                        param_modes,
                        return_type,
                        return_enum,
                        is_variadic,
                        value_use,
                    },
                )
                .is_some()
            {
                return Err(format!(
                    "incomplete internal callable metadata: duplicate identity {callable:?}"
                ));
            }
        }
        Ok(signatures)
    }

    pub fn set_callable_return_enum(&mut self, id: CallableId, enum_name: Option<String>) {
        self.callable_return_enums.insert(id, enum_name);
    }

    pub fn callable_return_enum(&self, id: CallableId) -> Option<&str> {
        self.callable_return_enums
            .get(&id)
            .and_then(|name| name.as_deref())
    }

    pub fn set_callable_param_enums(&mut self, id: CallableId, params: Vec<Option<String>>) {
        self.callable_param_enums.insert(id, params);
    }

    pub fn set_callable_param_modes(&mut self, id: CallableId, modes: Vec<ast::ParamMode>) {
        self.callable_param_modes.insert(id, modes);
    }

    pub fn callable_param_enums(&self, id: CallableId) -> Option<&[Option<String>]> {
        self.callable_param_enums.get(&id).map(Vec::as_slice)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

pub struct LoweringContext<'a> {
    pub symbols: &'a mut SymbolTable,
    pub types: &'a mut TypeRegistry,
    pub diagnostics: Vec<Diagnostic>,
    /// The module currently being lowered. Empty for the root module (whose
    /// symbols stay raw for backward compatibility); a dotted name like "math"
    /// for an imported module (whose Logicodex function names are mangled into
    /// the reserved __ldx_mod_* namespace). Set by lower_module_as before each
    /// module is lowered.
    pub current_module: String,
    /// Expected enum annotation for the function currently being lowered.
    ///
    /// P0 keeps enum ABI as scalar I64, so this preserves just enough source
    /// enum identity to reject `return Other::Ready` from `-> Status`.
    pub current_return_enum: Option<String>,
}

impl<'a> LoweringContext<'a> {
    /// Mangle a Logicodex function name for the current module. Root ("")
    /// returns the name raw; a named module returns the reserved mangled form.
    /// Used at definition sites and for same-module unqualified call resolution
    /// so the two always agree.
    fn module_fn_name(&self, name: &str) -> String {
        crate::module_loader::mangle_symbol(&self.current_module, name)
    }

    /// Resolve an unqualified call target by name. Inside a non-root module, a
    /// bare name first resolves to the same-module mangled symbol (so a public
    /// function can call a private same-module helper); failing that, it falls
    /// back to a raw lookup (builtins like print, runtime ABI). Returns None if
    /// neither exists -- the caller emits a clear error, never a silent Unit.
    fn resolve_unqualified_callable(&self, name: &str) -> Option<CallableId> {
        if !self.current_module.is_empty() {
            let mangled = self.module_fn_name(name);
            if let Some(id) = self.symbols.lookup_callable(&mangled) {
                return Some(id);
            }
        }
        self.symbols.lookup_callable(name)
    }

    fn enum_annotation_name(&self, ty: &TypeAst) -> Option<String> {
        match ty {
            TypeAst::Named(name) if self.types.has_enum(name) => Some(name.clone()),
            _ => None,
        }
    }

    fn callable_return_enum_for_expr(&self, expr: &ExprAst) -> Option<String> {
        match expr {
            ExprAst::Call { callee, .. } => match callee.as_ref() {
                ExprAst::Variable(name) => self
                    .resolve_unqualified_callable(name)
                    .and_then(|callee| self.symbols.callable_return_enum(callee))
                    .map(str::to_string),
                _ => None,
            },
            ExprAst::QualifiedCall {
                module, function, ..
            } => {
                let mangled = crate::module_loader::mangle_symbol(module, function);
                self.symbols
                    .lookup_callable(&mangled)
                    .and_then(|callee| self.symbols.callable_return_enum(callee))
                    .map(str::to_string)
            }
            _ => None,
        }
    }

    fn check_expr_matches_expected_enum(
        &mut self,
        expected: &str,
        expr: &ExprAst,
        span: Span,
        context: &str,
    ) {
        match expr {
            ExprAst::EnumVariant { enum_name, variant } if enum_name != expected => {
                self.push_lowering_diagnostic(
                    DiagnosticCode::EnumTypeMismatch,
                    span,
                    "hir.enum_variant_mismatch",
                    &[
                        ("enum_name", enum_name.to_string()),
                        ("variant", variant.to_string()),
                        ("expected", expected.to_string()),
                        ("context", context.to_string()),
                    ],
                );
            }
            ExprAst::Call { .. } | ExprAst::QualifiedCall { .. } => {
                if let Some(actual) = self.callable_return_enum_for_expr(expr) {
                    if actual != expected {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::EnumTypeMismatch,
                            span,
                            "hir.call_returns_wrong_enum",
                            &[
                                ("actual", actual.to_string()),
                                ("expected", expected.to_string()),
                                ("context", context.to_string()),
                            ],
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn check_call_argument_enum_qualifiers(
        &mut self,
        callee: CallableId,
        args: &[ExprAst],
        span: Span,
    ) {
        let expected_params = self
            .symbols
            .callable_param_enums(callee)
            .map(|p| p.to_vec());

        let Some(expected_params) = expected_params else {
            return;
        };

        for (idx, arg) in args.iter().enumerate() {
            let Some(Some(expected)) = expected_params.get(idx) else {
                continue;
            };

            self.check_expr_matches_expected_enum(expected, arg, span, "argument");
        }
    }
}

impl<'a> LoweringContext<'a> {
    fn register_builtin_callables(&mut self) {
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
    fn set_io_result_returns(&mut self) {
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

    /// Convert an AST Program to HIR ModuleAst and lower it.
    pub fn lower_program(&mut self, program: ast::Program) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_program_with_metadata(program)
            .map(|artifact| artifact.module)
    }

    pub fn lower_program_with_metadata(
        &mut self,
        program: ast::Program,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        self.lower_program_with_tests(program, TestSelection::All)
    }

    /// Root-program lowering with an explicit test selection (PR-23 TF-1).
    pub fn lower_program_with_tests(
        &mut self,
        program: ast::Program,
        selection: TestSelection,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        use ast::Stmt;
        let (program, test_sources, generated) = self.prepare_tests(program, selection)?;
        let program = monomorphize(program)?;
        self.diagnostics
            .extend(channel_message_type_diagnostics(&program.statements));
        self.register_builtin_callables();
        let mut functions: Vec<Spanned<ItemAst>> = Vec::new();
        let mut top_level_stmts: Vec<Spanned<StmtAst>> = Vec::new();

        for stmt in program.statements {
            match stmt {
                Stmt::Function {
                    name,
                    params,
                    return_type,
                    body,
                    span,
                    is_public,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name,
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: return_type.map(lower_type_ast),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public,
                        }),
                        span,
                    });
                }
                Stmt::StructDecl { name, fields, span } => {
                    functions.push(Spanned {
                        node: ItemAst::Struct(StructDeclAst {
                            name,
                            fields: fields
                                .into_iter()
                                .map(|p| FieldAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    visibility: VisibilityAst::Private,
                                })
                                .collect(),
                            attributes: Vec::new(),
                        }),
                        span,
                    });
                }
                Stmt::EnumDecl { name, variants } => {
                    functions.push(Spanned {
                        node: ItemAst::Enum(EnumDeclAst {
                            name: name.clone(),
                            variants: variants
                                .into_iter()
                                .map(|v| EnumVariantAst {
                                    name: v,
                                    payload: EnumPayloadAst::Unit,
                                })
                                .collect(),
                            repr: None,
                        }),
                        span: Span::unknown(),
                    });
                }
                Stmt::ExternBlock {
                    abi,
                    functions: decls,
                    span,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::ExternBlock(ExternBlockAst {
                            abi: match abi.as_str() {
                                "stdcall" | "StdCall" => crate::abi::CallingConvention::StdCall,
                                "syscall" | "SysCall" => crate::abi::CallingConvention::SysCall,
                                "fastcall" | "FastCall" => crate::abi::CallingConvention::FastCall,
                                _ => crate::abi::CallingConvention::C,
                            },
                            functions: decls
                                .into_iter()
                                .map(|f| ExternFnAst {
                                    name: f.name,
                                    params: f
                                        .params
                                        .into_iter()
                                        .map(|p| ParamAst {
                                            name: p.name,
                                            ty: lower_type_ast(p.ty),
                                            mode: p.mode,
                                        })
                                        .collect(),
                                    return_type: f
                                        .return_type
                                        .map(lower_type_ast)
                                        .unwrap_or(TypeAst::Unit),
                                    is_variadic: false,
                                })
                                .collect(),
                        }),
                        span,
                    });
                }
                // Actor declaration: lower the body into a callable function named
                // `__actor_<name>`. The actor's body becomes an ordinary HIR
                // function (no params, unit return) so it exists as real,
                // type-checked, code-generated code. Spawning/threading is a
                // separate concern handled by the runtime; the *semantics* of
                // the actor (ownership, capability, lifetime) remain
                // Logicodex-owned and are layered on top of this lowering.
                Stmt::Actor {
                    name, params, body, ..
                } => {
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name: format!("__actor_{name}"),
                            // B.1b: captured parameters become real function
                            // params, so `ch` is in the actor body's scope and
                            // resolves to a local (the cross-actor guard no
                            // longer fires; send/recv find the handle).
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: Some(TypeAst::Unit),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public: false,
                        }),
                        span: Span::unknown(),
                    });
                }
                Stmt::Use { .. } => {}
                other => {
                    let span = ast_stmt_span(&other);
                    top_level_stmts.push(Spanned {
                        node: lower_stmt_ast(other),
                        span,
                    });
                }
            }
        }
        // Wrap remaining top-level statements into a main function
        if !top_level_stmts.is_empty() {
            functions.push(Spanned {
                node: ItemAst::Function(FunctionAst {
                    name: "main".to_string(),
                    params: Vec::new(),
                    return_type: Some(TypeAst::Unit),
                    body: BlockAst {
                        statements: top_level_stmts,
                    },
                    is_unsafe: false,
                    is_public: false,
                }),
                span: Span::unknown(),
            });
        }

        for name in &generated {
            self.symbols.mark_generated_callable(name.clone());
        }
        let lowered = self.lower_module_with_metadata(ModuleAst { items: functions });
        self.symbols.clear_generated_callables();
        let mut lowered = lowered?;
        for (source_name, callable_name, source_span) in test_sources {
            if let Some(callable) = self.symbols.lookup_callable(&callable_name) {
                lowered.tests.push(HirTestRecord {
                    source_name,
                    synthesized_callable: callable,
                    source_span,
                    root_module: true,
                });
            }
        }
        Ok(lowered)
    }

    /// Rewrite the root program's test functions into ordinary private
    /// functions before callable resolution (A23-2 H1/R1).
    ///
    /// Source test names are unique across all root top-level function and test
    /// names, enforced here with the existing duplicate-definition condition.
    /// User names (including test names) are checked against the reserved
    /// prefix before any generated name exists; generated callables are exempt
    /// only because this lowering creates them, and are returned so the module
    /// pass can recognise them by provenance rather than by name pattern.
    #[allow(clippy::type_complexity)]
    fn prepare_tests(
        &mut self,
        program: ast::Program,
        selection: TestSelection,
    ) -> Result<(ast::Program, Vec<(String, String, Span)>, Vec<String>), Vec<Diagnostic>> {
        use ast::Stmt;
        if !program
            .statements
            .iter()
            .any(|stmt| matches!(stmt, Stmt::TestFunction { .. }))
        {
            return Ok((program, Vec::new(), Vec::new()));
        }
        let mut errors = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for stmt in &program.statements {
            let (name, span) = match stmt {
                Stmt::Function { name, span, .. }
                | Stmt::GenericFunction { name, span, .. }
                | Stmt::TestFunction { name, span, .. } => (name, *span),
                _ => continue,
            };
            if crate::module_loader::is_reserved_symbol(name) {
                errors.push(reserved_prefix_diagnostic(name, span));
            }
            if !seen.insert(name.clone()) {
                errors.push(catalog_diagnostic(
                    DiagnosticCode::DuplicateDefinition,
                    span,
                    "semantic_gate.duplicate_function_definition",
                    &[("name", name.clone())],
                ));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut statements = Vec::new();
        let mut sources = Vec::new();
        let mut generated = Vec::new();
        let mut entry_callable = None;
        for stmt in program.statements {
            let Stmt::TestFunction { name, body, span } = stmt else {
                // The module loader already resolved the import graph. A loose
                // `Use` would otherwise be wrapped into a second `main`, which a
                // test file (tests plus helpers, optionally `main`) cannot have.
                if !matches!(stmt, Stmt::Use { .. }) {
                    statements.push(stmt);
                }
                continue;
            };
            let index = sources.len();
            let callable = format!("{TEST_CALLABLE_PREFIX}{}", index + 1);
            sources.push((name, callable.clone(), span));
            if matches!(selection, TestSelection::Entry(wanted) if wanted != index) {
                // Dropped from this artifact; still counted for numbering.
                continue;
            }
            generated.push(callable.clone());
            entry_callable = Some(callable.clone());
            statements.push(Stmt::Function {
                name: callable,
                params: Vec::new(),
                return_type: Some(ast::Type::I64),
                body,
                span,
                is_public: false,
            });
        }
        if let (TestSelection::Entry(_), Some(callable)) = (selection, entry_callable) {
            statements.push(test_entry_main(&callable));
            sources.retain(|(_, name, _)| *name == callable);
        }
        Ok((ast::Program::new(statements), sources, generated))
    }

    /// Lower an IMPORTED module's AST (a non-root module loaded by the module
    /// loader) under its module name. Unlike lower_program, this does NOT wrap
    /// loose statements into a `main` -- an imported module is a library of
    /// function definitions, not an entry point, and only the root program may
    /// own `main`.
    ///
    /// Stage 0 is FUNCTION-ONLY across module boundaries: an imported module may
    /// contain `function` definitions and `import` statements (the latter are a
    /// no-op here -- the loader already resolved the graph). Any other top-level
    /// construct (struct, enum, extern block, actor, or a loose executable
    /// statement) is rejected with a clear bilingual diagnostic, because
    /// cross-module structs/enums/externs are deliberately deferred past Stage 0
    /// and a loose statement in a library module has no `main` to live in.
    pub fn lower_module_program(
        &mut self,
        module_name: &str,
        program: ast::Program,
    ) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_program_with_metadata(module_name, program)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_program_with_metadata(
        &mut self,
        module_name: &str,
        program: ast::Program,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        use ast::Stmt;
        self.register_builtin_callables();
        let mut functions: Vec<Spanned<ItemAst>> = Vec::new();
        let mut errors: Vec<Diagnostic> = channel_message_type_diagnostics(&program.statements);
        for stmt in program.statements {
            match stmt {
                Stmt::Function {
                    name,
                    params,
                    return_type,
                    body,
                    span,
                    is_public,
                } => {
                    functions.push(Spanned {
                        node: ItemAst::Function(FunctionAst {
                            name,
                            params: params
                                .into_iter()
                                .map(|p| ParamAst {
                                    name: p.name,
                                    ty: lower_type_ast(p.ty),
                                    mode: p.mode,
                                })
                                .collect(),
                            return_type: return_type.map(lower_type_ast),
                            body: BlockAst {
                                statements: body.into_iter().map(lower_spanned_stmt).collect(),
                            },
                            is_unsafe: false,
                            is_public,
                        }),
                        span,
                    });
                }
                // The loader already walked the import graph; a nested import in
                // a library module is just a no-op at lowering time.
                Stmt::Use { .. } => {}
                // PR-23 TF-1: tests of imported modules are not executable.
                Stmt::TestFunction { .. } => {}
                // Everything else is not part of Stage 0's cross-module surface.
                _ => {
                    errors.push(catalog_diagnostic(
                        DiagnosticCode::ParserUnsupportedFeature,
                        Span::unknown(),
                        "hir.module_unsupported_construct",
                        &[("module_name", module_name.to_string())],
                    ));
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        self.lower_module_as_with_metadata(module_name, ModuleAst { items: functions })
    }

    /// Lower a module's AST under a given module name. The name sets the
    /// mangling context: "" leaves symbols raw (root / single-file), a dotted
    /// name like "math" mangles this module's Logicodex functions into the
    /// reserved namespace. Restores the previous module name afterwards so a
    /// shared LoweringContext can lower several modules in sequence.
    pub fn lower_module_as(
        &mut self,
        module_name: &str,
        module: ModuleAst,
    ) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_as_with_metadata(module_name, module)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_as_with_metadata(
        &mut self,
        module_name: &str,
        module: ModuleAst,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        let previous = std::mem::replace(&mut self.current_module, module_name.to_string());
        let result = self.lower_module_with_metadata(module);
        self.current_module = previous;
        result
    }

    pub fn lower_module(&mut self, module: ModuleAst) -> Result<HirModule, Vec<Diagnostic>> {
        self.lower_module_with_metadata(module)
            .map(|artifact| artifact.module)
    }

    pub fn lower_module_with_metadata(
        &mut self,
        module: ModuleAst,
    ) -> Result<LoweredModule, Vec<Diagnostic>> {
        for item in &module.items {
            match &item.node {
                ItemAst::Function(function) => {
                    // Reserved-namespace guard: user source may not define a
                    // symbol in the mangling namespace, which is what keeps a
                    // user name and a mangled module name from ever colliding.
                    if crate::module_loader::is_reserved_symbol(&function.name)
                        && !self.symbols.take_generated_callable(&function.name)
                    {
                        self.diagnostics
                            .push(reserved_prefix_diagnostic(&function.name, item.span));
                    }
                    // Define the function under its module-mangled name (root
                    // modules mangle to the raw name, so this is a no-op there).
                    let defined = self.module_fn_name(&function.name);
                    self.symbols.define_symbol(defined.clone());
                    // Record exported visibility so a qualified cross-module
                    // call can be denied when the target is not `public`.
                    if function.is_public {
                        self.symbols.mark_public(defined.clone());
                    }
                    self.symbols.define_callable(defined);
                }
                ItemAst::Struct(decl) => {
                    self.symbols.define_symbol(decl.name.clone());
                    self.symbols.define_callable(decl.name.clone());
                    // Intern a struct layout so the name resolves as a type and
                    // find_struct_by_name works for construction + field access.
                    let mut field_layouts = Vec::new();
                    for f in &decl.fields {
                        let ty = self.lower_type(f.ty.clone()).id;
                        field_layouts.push(crate::types::StructFieldLayout {
                            name: f.name.clone(),
                            ty,
                            offset_bytes: 0,
                            size_bytes: 8,
                            alignment_bytes: 8,
                        });
                    }
                    let field_count = field_layouts.len();
                    if self.types.find_struct_by_name(&decl.name).is_none() {
                        self.types.intern_struct(crate::types::StructLayout {
                            name: decl.name.clone(),
                            fields: field_layouts,
                            total_size_bytes: field_count * 8,
                            alignment_bytes: 8,
                            is_packed: false,
                        });
                    }
                }
                ItemAst::Enum(decl) => {
                    self.symbols.define_symbol(decl.name.clone());
                    let variant_names: Vec<String> =
                        decl.variants.iter().map(|v| v.name.clone()).collect();
                    self.types.register_enum_variants(&decl.name, variant_names);
                }
                ItemAst::ExternBlock(block) => {
                    for function in &block.functions {
                        self.symbols.define_callable(function.name.clone());
                    }
                }
            }
        }

        // Second pre-pass: all types interned + callables defined; resolve each
        // callable's return type so Call expressions can be typed precisely.
        for item in &module.items {
            match &item.node {
                ItemAst::Function(function) => {
                    let defined = self.module_fn_name(&function.name);
                    if let Some(cid) = self.symbols.lookup_callable(&defined) {
                        let params = function
                            .params
                            .iter()
                            .map(|p| self.lower_type(p.ty.clone()).id)
                            .collect();
                        let param_enums = function
                            .params
                            .iter()
                            .map(|p| self.enum_annotation_name(&p.ty))
                            .collect();
                        let return_enum = function
                            .return_type
                            .as_ref()
                            .and_then(|ty| self.enum_annotation_name(ty));
                        let ret = match function.return_type.clone() {
                            Some(t) => self.lower_type(t).id,
                            None => self.types.primitive(PrimitiveType::Unit),
                        };
                        let param_modes = function.params.iter().map(|p| p.mode).collect();
                        self.symbols.set_callable_params(cid, params);
                        self.symbols.set_callable_param_enums(cid, param_enums);
                        self.symbols.set_callable_param_modes(cid, param_modes);
                        self.symbols.set_callable_return(cid, ret);
                        self.symbols.set_callable_return_enum(cid, return_enum);
                        let value_use = if ret == self.types.primitive(PrimitiveType::Unit) {
                            HirCallableValueUse::StatementOnly
                        } else {
                            HirCallableValueUse::Value
                        };
                        self.symbols.set_callable_policy(
                            cid,
                            HirCallableKind::Function,
                            false,
                            value_use,
                        );
                    }
                }
                ItemAst::Struct(decl) => {
                    if let Some(cid) = self.symbols.lookup_callable(&decl.name) {
                        let ty = named_type_id(self.types, &decl.name);
                        let params = decl
                            .fields
                            .iter()
                            .map(|field| self.lower_type(field.ty.clone()).id)
                            .collect();
                        let param_enums = decl
                            .fields
                            .iter()
                            .map(|field| self.enum_annotation_name(&field.ty))
                            .collect();
                        self.symbols.set_callable_params(cid, params);
                        self.symbols.set_callable_param_enums(cid, param_enums);
                        self.symbols.set_callable_return(cid, ty);
                        self.symbols.set_callable_return_enum(cid, None);
                        self.symbols.set_callable_policy(
                            cid,
                            HirCallableKind::Constructor,
                            false,
                            HirCallableValueUse::Value,
                        );
                    }
                }
                ItemAst::ExternBlock(block) => {
                    for function in &block.functions {
                        if let Some(cid) = self.symbols.lookup_callable(&function.name) {
                            let params = function
                                .params
                                .iter()
                                .map(|p| self.lower_type(p.ty.clone()).id)
                                .collect();
                            let param_enums = function
                                .params
                                .iter()
                                .map(|p| self.enum_annotation_name(&p.ty))
                                .collect();
                            let return_enum = self.enum_annotation_name(&function.return_type);
                            let ret = self.lower_type(function.return_type.clone()).id;
                            self.symbols.set_callable_params(cid, params);
                            self.symbols.set_callable_param_enums(cid, param_enums);
                            self.symbols.set_callable_return(cid, ret);
                            self.symbols.set_callable_return_enum(cid, return_enum);
                            let value_use = if ret == self.types.primitive(PrimitiveType::Unit) {
                                HirCallableValueUse::StatementOnly
                            } else {
                                HirCallableValueUse::Value
                            };
                            self.symbols.set_callable_policy(
                                cid,
                                HirCallableKind::UserExtern,
                                function.is_variadic,
                                value_use,
                            );
                        }
                    }
                }
                ItemAst::Enum(_) => {}
            }
        }

        self.set_io_result_returns();

        let mut items = Vec::with_capacity(module.items.len());
        for item in module.items {
            let span = item.span;
            match item.node {
                ItemAst::ExternBlock(block) => {
                    for function in block.functions {
                        let single = Spanned {
                            node: ItemAst::ExternBlock(ExternBlockAst {
                                abi: block.abi,
                                functions: vec![function],
                            }),
                            span,
                        };
                        if let Some(lowered) = self.lower_item(single) {
                            items.push(lowered);
                        }
                    }
                }
                node => {
                    if let Some(lowered) = self.lower_item(Spanned { node, span }) {
                        items.push(lowered);
                    }
                }
            }
        }

        if !self.diagnostics.is_empty() {
            return Err(std::mem::take(&mut self.diagnostics));
        }

        let callable_signatures = match self.symbols.callable_signatures_snapshot() {
            Ok(signatures) => signatures,
            Err(details) => {
                self.diagnostics.push(catalog_diagnostic(
                    DiagnosticCode::TypeMismatch,
                    Span::unknown(),
                    "hir.callable_metadata_incomplete",
                    &[("details", details)],
                ));
                return Err(std::mem::take(&mut self.diagnostics));
            }
        };
        let builtin_provenance = callable_signatures
            .values()
            .filter(|signature| signature.kind == HirCallableKind::Builtin)
            .map(|signature| (signature.name.clone(), signature.callable))
            .collect();
        Ok(LoweredModule {
            module: HirModule { items },
            callable_signatures,
            builtin_provenance,
            tests: Vec::new(),
        })
    }

    fn lower_item(&mut self, item: Spanned<ItemAst>) -> Option<Spanned<HirItem>> {
        let span = item.span;
        let node = match item.node {
            ItemAst::Function(function) => {
                // Copy the exact CallableId the pre-pass assigned to this
                // function's module-mangled name; never allocate one here.
                let name = self.module_fn_name(&function.name);
                let callable = self.symbols.lookup_callable(&name).unwrap_or_else(|| {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::CallableMetadataIntegrity,
                        span,
                        "hir.callable_prepass_identity_missing",
                        &[("name", name.clone())],
                    );
                    CallableId(u32::MAX)
                });
                let symbol = self.symbols.define_symbol(function.name.clone());
                self.symbols.enter_scope();
                let return_type_ast = function.return_type.clone();
                // Declaration-side enum annotations, read straight from the AST
                // before `lower_type` erases enums.
                let declaration_param_enums: Vec<Option<String>> = function
                    .params
                    .iter()
                    .map(|param| self.enum_annotation_name(&param.ty))
                    .collect();
                let declaration_return_enum = return_type_ast
                    .as_ref()
                    .and_then(|ty| self.enum_annotation_name(ty));
                let params = function
                    .params
                    .into_iter()
                    .map(|param| {
                        let ty = self.lower_type(param.ty);
                        let local = self.symbols.define_local(param.name, ty);
                        HirParam {
                            local,
                            ty,
                            mode: param.mode,
                        }
                    })
                    .collect();
                let previous_return_enum = self.current_return_enum.clone();
                self.current_return_enum = return_type_ast
                    .as_ref()
                    .and_then(|ty| self.enum_annotation_name(ty));
                let mut body = self.lower_block(function.body);
                self.current_return_enum = previous_return_enum;
                self.symbols.exit_scope();
                let return_type = return_type_ast
                    .map(|ty| self.lower_type(ty))
                    .unwrap_or_else(|| unit_ref(self.types));
                retype_block_returns(self.types, &mut body, return_type.id);
                HirItem::Function(HirFunction {
                    callable,
                    name,
                    symbol,
                    params,
                    return_type,
                    body,
                    safety: if function.is_unsafe {
                        SafetyContext::Unsafe
                    } else {
                        SafetyContext::Safe
                    },
                    declaration_param_enums,
                    declaration_return_enum,
                })
            }
            ItemAst::Struct(decl) => {
                // Declaration-side enum annotations, read straight from the
                // AST before `lower_type` erases enums.
                let declaration_field_enums: Vec<Option<String>> = decl
                    .fields
                    .iter()
                    .map(|field| self.enum_annotation_name(&field.ty))
                    .collect();
                HirItem::Struct(HirStructDecl {
                    name: decl.name.clone(),
                    symbol: self.symbols.define_symbol(decl.name),
                    fields: decl
                        .fields
                        .into_iter()
                        .map(|field| HirField {
                            name: field.name,
                            ty: self.lower_type(field.ty),
                        })
                        .collect(),
                    declaration_field_enums,
                })
            }
            ItemAst::Enum(decl) => HirItem::Enum(HirEnumDecl {
                symbol: self.symbols.define_symbol(decl.name),
                variants: decl
                    .variants
                    .into_iter()
                    .map(|variant| HirEnumVariant {
                        name: variant.name,
                        payload: lower_enum_payload(self, variant.payload),
                    })
                    .collect(),
            }),
            ItemAst::ExternBlock(block) => {
                let mut extern_items = Vec::new();
                for function in block.functions {
                    // Capture the extern's real signature BEFORE moving fields.
                    let name = function.name.clone();
                    let params: Vec<crate::types::TypeId> = function
                        .params
                        .into_iter()
                        .map(|p| self.lower_type(p.ty).id)
                        .collect();
                    let return_type = self.lower_type(function.return_type).id;
                    let is_variadic = function.is_variadic;
                    let callable = self.symbols.define_callable(name.clone());
                    extern_items.push(HirItem::ExternFunction(HirExternFunction {
                        callable,
                        name,
                        params,
                        return_type,
                        is_variadic,
                    }));
                }
                // Return first item; remaining items are stored in a side vector
                // This preserves all extern function declarations in the HIR
                extern_items.into_iter().next()?
            }
        };
        Some(Spanned { node, span })
    }

    fn lower_statement(&mut self, stmt: Spanned<StmtAst>) -> Option<Spanned<HirStmt>> {
        let span = stmt.span;
        let node = match stmt.node {
            StmtAst::Let {
                name,
                ty,
                value,
                initializer_span,
            } => {
                let expected_enum = ty.as_ref().and_then(|ty| self.enum_annotation_name(ty));
                if let (Some(expected), Some(expr)) = (expected_enum.as_deref(), value.as_ref()) {
                    self.check_expr_matches_expected_enum(expected, expr, span, "binding");
                }

                let mut value = value.map(|expr| self.lower_expr(expr, initializer_span));
                let declared = ty.map(|ty| self.lower_type(ty));
                if let (Some(declared), Some(value)) = (declared, value.as_mut()) {
                    retype_to_expected(self.types, value, declared.id);
                }
                let ty = declared
                    .or_else(|| value.as_ref().map(|expr| expr.ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::Let { local, ty, value }
            }
            StmtAst::Assign {
                target,
                value,
                target_span,
                value_span,
            } => {
                let target = self.lower_expr(target, target_span);
                let mut value = self.lower_expr(value, value_span);
                retype_to_expected(self.types, &mut value, target.ty.id);
                HirStmt::Assign { target, value }
            }
            StmtAst::If {
                condition,
                condition_span,
                then_branch,
                else_branch,
                control_origin,
            } => HirStmt::If {
                control_origin,
                condition: self.lower_expr(condition, condition_span),
                then_branch: self.lower_block(then_branch),
                else_branch: else_branch.map(|b| self.lower_block(b)),
            },
            StmtAst::While { condition, body } => HirStmt::While {
                condition: self.lower_expr(condition, span),
                body: self.lower_block(body),
            },
            StmtAst::Loop { body } => HirStmt::Loop {
                body: self.lower_block(body),
            },
            StmtAst::Break => HirStmt::Break { target_depth: 0 },
            StmtAst::Continue => HirStmt::Continue { target_depth: 0 },
            StmtAst::UnsafeBlock(block) => HirStmt::UnsafeBlock(self.lower_block(block)),
            StmtAst::HardwareZone(block) => HirStmt::HardwareZone(self.lower_block(block)),
            StmtAst::HardwareDecl { name, ty, address } => {
                let ty = ty
                    .map(|ty| self.lower_type(ty))
                    .unwrap_or_else(|| unknown_ref(self.types));
                let local = self.symbols.define_local(name, ty);
                HirStmt::HardwareDecl { local, ty, address }
            }
            StmtAst::Expr(expr) => HirStmt::Expr(self.lower_expr(expr, span)),
            StmtAst::Return(expr) => {
                if let (Some(expected), Some(expr)) =
                    (self.current_return_enum.clone(), expr.as_ref())
                {
                    self.check_expr_matches_expected_enum(&expected, expr, span, "return");
                }

                HirStmt::Return(expr.map(|expr| self.lower_expr(expr, span)))
            }
        };
        Some(Spanned { node, span })
    }

    fn lower_block(&mut self, block: BlockAst) -> HirBlock {
        self.symbols.enter_scope();
        let statements = block
            .statements
            .into_iter()
            .filter_map(|stmt| self.lower_statement(stmt))
            .collect();
        self.symbols.exit_scope();
        HirBlock { statements }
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
    fn retype_call_arguments(&mut self, callee: CallableId, args: &mut [HirExpr]) {
        let Some(params) = self.symbols.callable_params(callee).map(<[TypeId]>::to_vec) else {
            return;
        };
        for (arg, param) in args.iter_mut().zip(params) {
            retype_to_expected(self.types, arg, param);
        }
    }

    fn lower_channel_ref(&mut self, name: &str, span: Span) -> HirExpr {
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

    fn lower_expr(&mut self, expr: ExprAst, span: Span) -> HirExpr {
        match expr {
            ExprAst::Literal(literal) => HirExpr {
                ty: literal_type(self.types, &literal),
                kind: HirExprKind::Literal(literal),
                span,
            },
            ExprAst::Variable(name) => {
                if let Some((local, ty)) = self.symbols.lookup_local(&name) {
                    HirExpr {
                        kind: HirExprKind::Local(local),
                        ty,
                        span,
                    }
                } else if let Some(symbol) = self.symbols.lookup_symbol(&name) {
                    HirExpr {
                        kind: HirExprKind::Global(symbol),
                        ty: unknown_ref(self.types),
                        span,
                    }
                } else {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::UnknownName,
                        span,
                        "hir.name_not_found",
                        &[("name", name.to_string())],
                    );
                    HirExpr {
                        kind: HirExprKind::Global(SymbolId(u32::MAX)),
                        ty: unknown_ref(self.types),
                        span,
                    }
                }
            }
            ExprAst::Binary { left, op, right } => {
                let mut left = self.lower_expr(*left, span);
                let mut right = self.lower_expr(*right, span);
                retype_lpe_operand(self.types, &mut left, &mut right);
                let ty = binary_type(self.types, op, left.ty, right.ty);
                HirExpr {
                    kind: HirExprKind::Binary {
                        left: Box::new(left),
                        op,
                        right: Box::new(right),
                    },
                    ty,
                    span,
                }
            }
            ExprAst::Unary { op, expr } => {
                let lowered = self.lower_expr(*expr, span);
                let ty = match op {
                    UnaryOpAst::LogicalNot => bool_ref(self.types),
                    UnaryOpAst::AddressOf => {
                        let ptr_kind = TypeKind::Pointer {
                            pointee: lowered.ty.id,
                            mutability: Mutability::Immutable,
                        };
                        TypeRef {
                            id: self.types.intern(ptr_kind),
                        }
                    }
                    UnaryOpAst::Deref | UnaryOpAst::Negate => lowered.ty,
                };
                HirExpr {
                    kind: HirExprKind::Unary {
                        op,
                        expr: Box::new(lowered),
                    },
                    ty,
                    span,
                }
            }
            ExprAst::Call {
                callee,
                args,
                span: call_span,
                arg_spans,
            } => {
                let raw_args = args.clone();
                let mut lowered_args: Vec<_> = args
                    .into_iter()
                    .enumerate()
                    .map(|(index, arg)| {
                        self.lower_expr(arg, arg_spans.get(index).copied().unwrap_or(call_span))
                    })
                    .collect();
                let callee_id = match *callee {
                    ExprAst::Variable(name) => {
                        self.resolve_unqualified_callable(&name).unwrap_or_else(|| {
                            self.push_lowering_diagnostic(
                                DiagnosticCode::UnknownFunction,
                                call_span,
                                "hir.function_not_found",
                                &[("name", name.to_string())],
                            );
                            CallableId(u32::MAX)
                        })
                    }
                    other => {
                        let _ = self.lower_expr(other, call_span);
                        self.push_lowering_error(call_span, "hir.dynamic_callee_unsupported", &[]);
                        CallableId(u32::MAX)
                    }
                };
                self.check_call_argument_enum_qualifiers(callee_id, &raw_args, call_span);
                self.retype_call_arguments(callee_id, &mut lowered_args);
                HirExpr {
                    kind: HirExprKind::Call {
                        callee: callee_id,
                        args: lowered_args,
                    },
                    ty: self
                        .symbols
                        .callable_return(callee_id)
                        .map(|id| TypeRef { id })
                        .unwrap_or_else(|| unknown_ref(self.types)),
                    span: call_span,
                }
            }
            ExprAst::QualifiedCall {
                module,
                function,
                args,
            } => {
                let raw_args = args.clone();
                let mut lowered_args: Vec<_> = args
                    .into_iter()
                    .map(|arg| self.lower_expr(arg, span))
                    .collect();
                // The module is explicit data on the node, not inferred from a
                // bare name, so resolution mangles directly and looks the
                // mangled name up -- it does not go through
                // resolve_unqualified_callable, which is for the contextual
                // same-module case plain Call uses.
                let mangled = crate::module_loader::mangle_symbol(&module, &function);
                let callee_id = self.symbols.lookup_callable(&mangled).unwrap_or_else(|| {
                    self.push_lowering_diagnostic(
                        DiagnosticCode::UnknownFunction,
                        span,
                        "hir.qualified_function_not_found",
                        &[
                            ("module", module.to_string()),
                            ("function", function.to_string()),
                        ],
                    );
                    CallableId(u32::MAX)
                });
                // Visibility: a qualified cross-module call may target only a
                // `public` function. The symbol resolved (mangling makes every
                // module function findable), but privacy is enforced here: a
                // non-public target is denied with a clear bilingual error
                // rather than silently allowed.
                if callee_id != CallableId(u32::MAX) && !self.symbols.is_public_callable(&mangled) {
                    self.push_lowering_error(
                        span,
                        "hir.qualified_function_private",
                        &[
                            ("module", module.to_string()),
                            ("function", function.to_string()),
                        ],
                    );
                }
                self.check_call_argument_enum_qualifiers(callee_id, &raw_args, span);
                self.retype_call_arguments(callee_id, &mut lowered_args);
                HirExpr {
                    kind: HirExprKind::Call {
                        callee: callee_id,
                        args: lowered_args,
                    },
                    ty: self
                        .symbols
                        .callable_return(callee_id)
                        .map(|id| TypeRef { id })
                        .unwrap_or_else(|| unknown_ref(self.types)),
                    span,
                }
            }
            ExprAst::Index { base, index } => {
                let base = self.lower_expr(*base, span);
                let index = self.lower_expr(*index, span);
                let element_ty = match self.types.resolve(base.ty.id) {
                    TypeKind::Array { element, .. } => TypeRef { id: *element },
                    _ => i64_ref(self.types),
                };
                HirExpr {
                    kind: HirExprKind::Index {
                        base: Box::new(base),
                        index: Box::new(index),
                    },
                    ty: element_ty,
                    span,
                }
            }
            ExprAst::ArrayLiteral {
                elements,
                element_spans,
            } => {
                let mut lowered: Vec<HirExpr> = elements
                    .into_iter()
                    .enumerate()
                    .map(|(index, element)| {
                        self.lower_expr(element, element_spans.get(index).copied().unwrap_or(span))
                    })
                    .collect();
                let len = lowered.len();
                // Rule A: a literal-polymorphic element takes the type of the
                // others, so a leading one defers to the first non-literal
                // integer element (the selection `semantic_gate` makes).
                let element_id = match lowered.first() {
                    Some(first) if is_lpe(self.types, first) => {
                        lowered
                            .iter()
                            .find(|e| !is_lpe(self.types, e) && is_integer_ty(self.types, e.ty.id))
                            .unwrap_or(first)
                            .ty
                            .id
                    }
                    Some(first) => first.ty.id,
                    None => self.types.primitive(PrimitiveType::I64),
                };
                for element in lowered.iter_mut() {
                    retype_to_expected(self.types, element, element_id);
                }
                let array_id = self.types.intern(TypeKind::Array {
                    element: element_id,
                    len,
                });
                HirExpr {
                    kind: HirExprKind::ArrayLiteral { elements: lowered },
                    ty: TypeRef { id: array_id },
                    span,
                }
            }
            ExprAst::EnumVariant { enum_name, variant } => {
                let tag = self.types.enum_variant_tag(&enum_name, &variant);

                let tag = match tag {
                    Some(tag) => tag,
                    None => {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::UnknownEnumVariant,
                            span,
                            "hir.enum_variant_not_found",
                            &[
                                ("enum_name", enum_name.to_string()),
                                ("variant", variant.to_string()),
                            ],
                        );
                        0
                    }
                };

                let i64_id = self.types.primitive(PrimitiveType::I64);
                HirExpr {
                    kind: HirExprKind::Literal(LiteralAst::Integer(tag)),
                    ty: TypeRef { id: i64_id },
                    span,
                }
            }
            ExprAst::ResultOk { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ResultOk {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::ResultErr { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ResultErr {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::OptionSome { value } => {
                let value = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::OptionSome {
                        value: Box::new(value),
                    },
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::OptionNone => HirExpr {
                kind: HirExprKind::OptionNone,
                ty: i64_ref(self.types),
                span,
            },
            ExprAst::Field { base, field } => {
                let base = self.lower_expr(*base, span);
                let struct_layout_id = match self.types.resolve(base.ty.id) {
                    TypeKind::Struct(lid) => Some(*lid),
                    _ => None,
                };
                let (field_index, field_ty) = if let Some(lid) = struct_layout_id {
                    match self.types.get_struct_layout(lid) {
                        Some(layout) => match layout.fields.iter().position(|f| f.name == field) {
                            Some(idx) => (
                                idx,
                                TypeRef {
                                    id: layout.fields[idx].ty,
                                },
                            ),
                            None => (0usize, unknown_ref(self.types)),
                        },
                        None => (0usize, unknown_ref(self.types)),
                    }
                } else {
                    (0usize, unknown_ref(self.types))
                };
                HirExpr {
                    kind: HirExprKind::Field {
                        base: Box::new(base),
                        field_index,
                        field_name: field,
                    },
                    ty: field_ty,
                    span,
                }
            }
            ExprAst::Cast { expr, target } => {
                let lowered = self.lower_expr(*expr, span);
                let target = self.lower_type(target);
                HirExpr {
                    kind: HirExprKind::Cast {
                        expr: Box::new(lowered),
                        target,
                    },
                    ty: target,
                    span,
                }
            }
            // ─── Threading (A3) — lowered to HIR ───
            ExprAst::Spawn { actor_name, args } => {
                // Copy the exact CallableId the pre-pass assigned to the actor's
                // lowered function `__actor_<name>`; never allocate one here.
                let actor_symbol = format!("__actor_{actor_name}");
                let actor_callable = self
                    .resolve_unqualified_callable(&actor_symbol)
                    .unwrap_or_else(|| {
                        self.push_lowering_diagnostic(
                            DiagnosticCode::UnknownFunction,
                            span,
                            "hir.actor_not_defined",
                            &[("actor_name", actor_name.to_string())],
                        );
                        CallableId(u32::MAX)
                    });
                let lowered_args: Vec<_> = args
                    .into_iter()
                    .map(|arg| self.lower_expr(arg, span))
                    .collect();
                HirExpr {
                    kind: HirExprKind::Spawn {
                        actor_name,
                        actor_callable,
                        args: lowered_args,
                    },
                    ty: unit_ref(self.types),
                    span,
                }
            }
            ExprAst::Join { actor_name } => HirExpr {
                kind: HirExprKind::Join { actor_name },
                ty: unit_ref(self.types),
                span,
            },
            ExprAst::ChannelCreate { capacity } => {
                let lowered = self.lower_expr(*capacity, span);
                HirExpr {
                    kind: HirExprKind::ChannelCreate {
                        capacity: Box::new(lowered),
                    },
                    // Channel::baru returns an i64 handle.
                    ty: i64_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelSend {
                channel_name,
                value,
            } => {
                // Resolve the channel variable to its handle (a Local), so the
                // HIR carries a value/handle, not a name. ABI-1 by-handle.
                let channel = self.lower_channel_ref(&channel_name, span);
                let lowered = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ChannelSend {
                        channel: Box::new(channel),
                        value: Box::new(lowered),
                    },
                    ty: unit_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelRecv { channel_name } => HirExpr {
                kind: HirExprKind::ChannelRecv {
                    channel: Box::new(self.lower_channel_ref(&channel_name, span)),
                },
                // ABI-1 channels currently carry i64 payloads.
                ty: i64_ref(self.types),
                span,
            },
            // ─── Phase 3: Backpressure + Scheduler (A4) ───
            ExprAst::ChannelTrySend {
                channel_name,
                value,
            } => {
                let lowered = self.lower_expr(*value, span);
                HirExpr {
                    kind: HirExprKind::ChannelTrySend {
                        channel_name,
                        value: Box::new(lowered),
                    },
                    ty: bool_ref(self.types),
                    span,
                }
            }
            ExprAst::ChannelTryRecv { channel_name } => HirExpr {
                kind: HirExprKind::ChannelTryRecv { channel_name },
                ty: i64_ref(self.types), // Option<T> represented as i64 (0=None, else=Some)
                span,
            },
        }
    }

    fn lower_type(&mut self, ty: TypeAst) -> TypeRef {
        let id = match ty {
            TypeAst::Named(name) => {
                if name == "Unit" {
                    unit_ref(self.types).id
                } else if self.types.has_enum(&name) {
                    // P0 transitional enum ABI: known enum annotations carry
                    // scalar tag values until full TypeKind::Enum identity is
                    // enforced end-to-end.
                    i64_ref(self.types).id
                } else {
                    let lowered_id = named_type_id(self.types, &name);
                    if matches!(
                        self.types.resolve(lowered_id),
                        crate::types::TypeKind::Unknown
                    ) {
                        self.diagnostics.push(catalog_diagnostic(
                            DiagnosticCode::UnknownType,
                            Span::unknown(),
                            "hir.type_not_found",
                            &[("name", name.to_string())],
                        ));
                    }
                    lowered_id
                }
            }
            TypeAst::Pointer(inner) => {
                let pointee = self.lower_type(*inner);
                self.types.intern(TypeKind::Pointer {
                    pointee: pointee.id,
                    mutability: Mutability::Immutable,
                })
            }
            TypeAst::Array { element, len } => {
                let elem = self.lower_type(*element);
                self.types.intern(TypeKind::Array {
                    element: elem.id,
                    len,
                })
            }
            TypeAst::OwnedText { capacity } => self.types.intern(TypeKind::OwnedText { capacity }),
            TypeAst::Result { ok, err } => {
                let ok = self.lower_type(*ok);
                let err = self.lower_type(*err);
                self.types.intern(TypeKind::Result {
                    ok: ok.id,
                    err: err.id,
                })
            }
            TypeAst::Option { some } => {
                let some = self.lower_type(*some);
                self.types.intern(TypeKind::Option { some: some.id })
            }
            TypeAst::Unit => self.types.primitive(PrimitiveType::Unit),
        };
        TypeRef { id }
    }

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

fn lower_enum_payload(ctx: &mut LoweringContext<'_>, payload: EnumPayloadAst) -> Vec<TypeRef> {
    match payload {
        EnumPayloadAst::Unit => Vec::new(),
        EnumPayloadAst::Tuple(types) => types.into_iter().map(|ty| ctx.lower_type(ty)).collect(),
        EnumPayloadAst::Struct(fields) => fields
            .into_iter()
            .map(|field| ctx.lower_type(field.ty))
            .collect(),
    }
}

fn named_type_id(registry: &mut TypeRegistry, name: &str) -> TypeId {
    match name {
        "bool" | "Boolean" | "BooleanAst" => registry.primitive(PrimitiveType::Bool),
        "i8" | "I8" => registry.primitive(PrimitiveType::I8),
        "i16" | "I16" => registry.primitive(PrimitiveType::I16),
        "i32" | "I32" => registry.primitive(PrimitiveType::I32),
        "i64" | "I64" | "int" => registry.primitive(PrimitiveType::I64),
        "u8" | "U8" => registry.primitive(PrimitiveType::U8),
        "u16" | "U16" => registry.primitive(PrimitiveType::U16),
        "u32" | "U32" => registry.primitive(PrimitiveType::U32),
        "u64" | "U64" => registry.primitive(PrimitiveType::U64),
        "f32" => registry.primitive(PrimitiveType::F32),
        "f64" | "float" => registry.primitive(PrimitiveType::F64),
        "string" | "String" => registry.primitive(PrimitiveType::String),
        "unit" | "()" => registry.primitive(PrimitiveType::Unit),
        _ => {
            // User-defined struct, interned during the lowering pre-pass.
            let layout_id = registry.find_struct_by_name(name).map(|(id, _)| id);
            match layout_id {
                Some(lid) => registry.intern(crate::types::TypeKind::Struct(lid)),
                None => registry.unknown(),
            }
        }
    }
}

fn literal_type(registry: &TypeRegistry, literal: &LiteralAst) -> TypeRef {
    match literal {
        LiteralAst::Integer(_) => TypeRef {
            id: registry.primitive(PrimitiveType::I64),
        },
        LiteralAst::TypedInteger { ty, .. } | LiteralAst::Float { ty, .. } => TypeRef {
            id: registry.primitive(*ty),
        },
        LiteralAst::Boolean(_) => bool_ref(registry),
        LiteralAst::String(_) => TypeRef {
            id: registry.primitive(PrimitiveType::String),
        },
        LiteralAst::Unit => unit_ref(registry),
    }
}

fn binary_type(registry: &TypeRegistry, op: BinaryOpAst, left: TypeRef, right: TypeRef) -> TypeRef {
    match op {
        BinaryOpAst::Eq
        | BinaryOpAst::NotEq
        | BinaryOpAst::Lt
        | BinaryOpAst::Lte
        | BinaryOpAst::Gt
        | BinaryOpAst::Gte
        | BinaryOpAst::LogicalAnd
        | BinaryOpAst::LogicalOr => bool_ref(registry),
        _ if left == right => left,
        _ => right,
    }
}

fn is_integer_ty(registry: &TypeRegistry, id: TypeId) -> bool {
    matches!(
        registry.resolve(id),
        TypeKind::Primitive(
            PrimitiveType::I8
                | PrimitiveType::I16
                | PrimitiveType::I32
                | PrimitiveType::I64
                | PrimitiveType::U8
                | PrimitiveType::U16
                | PrimitiveType::U32
                | PrimitiveType::U64
        )
    )
}

/// Literal-polymorphic expression (A26b3-1 Q26B3-1): an unsuffixed integer
/// literal, a negation of one, or an integer arithmetic/bitwise/shift operator
/// over two of them. Mirrors the gate's `is_literal_polymorphic`.
fn is_lpe(registry: &TypeRegistry, expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Literal(LiteralAst::Integer(_)) => is_integer_ty(registry, expr.ty.id),
        HirExprKind::Unary {
            op: UnaryOpAst::Negate,
            expr: inner,
        } => is_lpe(registry, inner),
        HirExprKind::Binary { left, op, right } => {
            is_lpe_arithmetic_op(*op) && is_lpe(registry, left) && is_lpe(registry, right)
        }
        _ => false,
    }
}

fn is_lpe_arithmetic_op(op: BinaryOpAst) -> bool {
    matches!(
        op,
        BinaryOpAst::Add
            | BinaryOpAst::Sub
            | BinaryOpAst::Mul
            | BinaryOpAst::Div
            | BinaryOpAst::Mod
            | BinaryOpAst::BitAnd
            | BinaryOpAst::BitOr
            | BinaryOpAst::BitXor
            | BinaryOpAst::ShiftLeft
            | BinaryOpAst::ShiftRight
    )
}

/// Give every node of an LPE subtree the integer type `id` (A26b3-2).
fn retype_lpe(expr: &mut HirExpr, id: TypeId) {
    expr.ty = TypeRef { id };
    match &mut expr.kind {
        HirExprKind::Unary { expr: inner, .. } => retype_lpe(inner, id),
        HirExprKind::Binary { left, right, .. } => {
            retype_lpe(left, id);
            retype_lpe(right, id);
        }
        _ => {}
    }
}

/// Rule A item 2: an LPE operand opposite a non-LPE integer operand takes that
/// operand's type, so the binary expression is typed the same either way round.
fn retype_lpe_operand(registry: &TypeRegistry, left: &mut HirExpr, right: &mut HirExpr) {
    match (is_lpe(registry, left), is_lpe(registry, right)) {
        (true, false) if is_integer_ty(registry, right.ty.id) => retype_lpe(left, right.ty.id),
        (false, true) if is_integer_ty(registry, left.ty.id) => retype_lpe(right, left.ty.id),
        _ => {}
    }
}

/// Rule A item 1: an LPE flowing into a place of integer type takes that type.
/// Array elements and `Some`/`Ok`/`Err` payloads are reached through the
/// expected aggregate type.
fn retype_to_expected(registry: &TypeRegistry, expr: &mut HirExpr, expected: TypeId) {
    if registry.get(expected).is_none() {
        return;
    }
    if is_integer_ty(registry, expected) {
        if is_lpe(registry, expr) {
            retype_lpe(expr, expected);
        }
        return;
    }
    match (&mut expr.kind, registry.resolve(expected)) {
        (HirExprKind::ArrayLiteral { elements }, TypeKind::Array { element, len })
            if elements.len() == *len =>
        {
            let element = *element;
            for item in elements.iter_mut() {
                retype_to_expected(registry, item, element);
            }
            if elements.iter().all(|item| item.ty.id == element) {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::OptionSome { value }, TypeKind::Option { some }) => {
            let some = *some;
            retype_to_expected(registry, value, some);
            if value.ty.id == some {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::ResultOk { value }, TypeKind::Result { ok, .. }) => {
            let ok = *ok;
            retype_to_expected(registry, value, ok);
            if value.ty.id == ok {
                expr.ty = TypeRef { id: expected };
            }
        }
        (HirExprKind::ResultErr { value }, TypeKind::Result { err, .. }) => {
            let err = *err;
            retype_to_expected(registry, value, err);
            if value.ty.id == err {
                expr.ty = TypeRef { id: expected };
            }
        }
        _ => {}
    }
}

/// `return` values flow into the function's declared return type.
fn retype_block_returns(registry: &TypeRegistry, block: &mut HirBlock, expected: TypeId) {
    for stmt in &mut block.statements {
        match &mut stmt.node {
            HirStmt::Return(Some(value)) => retype_to_expected(registry, value, expected),
            HirStmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                retype_block_returns(registry, then_branch, expected);
                if let Some(else_branch) = else_branch {
                    retype_block_returns(registry, else_branch, expected);
                }
            }
            HirStmt::While { body, .. } | HirStmt::Loop { body } => {
                retype_block_returns(registry, body, expected);
            }
            HirStmt::UnsafeBlock(body) | HirStmt::HardwareZone(body) => {
                retype_block_returns(registry, body, expected);
            }
            _ => {}
        }
    }
}

fn bool_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::Bool),
    }
}
fn unit_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::Unit),
    }
}
fn i64_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.primitive(PrimitiveType::I64),
    }
}
fn unknown_ref(registry: &TypeRegistry) -> TypeRef {
    TypeRef {
        id: registry.unknown(),
    }
}

// AST -> HIR conversion helpers

/// A26b4-1: Stage B channels carry `I64` messages only (the runtime ABI is
/// `int64`). `lower_type_ast` erases `Msg`, so annotations are checked here,
/// on the AST, before erasure: `let` annotations and function/actor parameters.
fn channel_message_type_diagnostics(stmts: &[ast::Stmt]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    collect_channel_message_diagnostics(stmts, Span::unknown(), &mut out);
    out
}

fn check_channel_annotation(ty: &ast::Type, span: Span, out: &mut Vec<Diagnostic>) {
    if let ast::Type::Channel { message_type, .. } = ty {
        if !message_type.eq_ignore_ascii_case("i64") {
            out.push(catalog_diagnostic(
                DiagnosticCode::UnsupportedConstruct,
                span,
                "hir.channel_message_type_unsupported",
                &[("type", message_type.clone())],
            ));
        }
    }
}

fn collect_channel_message_diagnostics(
    stmts: &[ast::Stmt],
    enclosing: Span,
    out: &mut Vec<Diagnostic>,
) {
    use ast::Stmt;
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                declared_type: Some(ty),
                span,
                ..
            } => check_channel_annotation(ty, *span, out),
            Stmt::Function {
                params, body, span, ..
            }
            | Stmt::GenericFunction {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, *span, out);
            }
            // A26b4-3: the whole actor declaration span (`Param` carries none).
            Stmt::Actor {
                params, body, span, ..
            } => {
                for param in params {
                    check_channel_annotation(&param.ty, *span, out);
                }
                collect_channel_message_diagnostics(body, enclosing, out);
            }
            Stmt::TestFunction { body, span, .. } => {
                collect_channel_message_diagnostics(body, *span, out)
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_channel_message_diagnostics(then_branch, enclosing, out);
                collect_channel_message_diagnostics(else_branch, enclosing, out);
            }
            Stmt::While { body, .. }
            | Stmt::Loop { body }
            | Stmt::For { body, .. }
            | Stmt::UnsafeBlock { body }
            | Stmt::HardwareZone { body } => {
                collect_channel_message_diagnostics(body, enclosing, out)
            }
            Stmt::Block(body) => collect_channel_message_diagnostics(body, enclosing, out),
            Stmt::Match { arms, .. } => {
                for arm in arms {
                    collect_channel_message_diagnostics(&arm.body, enclosing, out);
                }
            }
            _ => {}
        }
    }
}

fn lower_type_ast(ty: ast::Type) -> TypeAst {
    match ty {
        ast::Type::I32 => TypeAst::Named("i32".to_string()),
        ast::Type::I64 => TypeAst::Named("i64".to_string()),
        ast::Type::U16 => TypeAst::Named("u16".to_string()),
        ast::Type::U32 => TypeAst::Named("u32".to_string()),
        ast::Type::I8 => TypeAst::Named("i8".to_string()),
        ast::Type::I16 => TypeAst::Named("i16".to_string()),
        ast::Type::U8 => TypeAst::Named("u8".to_string()),
        ast::Type::U64 => TypeAst::Named("u64".to_string()),
        ast::Type::F32 => TypeAst::Named("f32".to_string()),
        ast::Type::F64 => TypeAst::Named("f64".to_string()),
        ast::Type::Bool => TypeAst::Named("bool".to_string()),
        ast::Type::Pointer(inner) => TypeAst::Pointer(Box::new(lower_type_ast(*inner))),
        ast::Type::String => TypeAst::Named("String".to_string()),
        ast::Type::Named(n) => TypeAst::Named(n),
        // Preserve semantic Result identity for diagnostics and future
        // match destructuring. Codegen currently maps this to scalar i64 ABI.
        ast::Type::OwnedText { capacity } => TypeAst::OwnedText { capacity },
        ast::Type::Array { element, len } => TypeAst::Array {
            element: Box::new(lower_type_ast(*element)),
            len,
        },
        ast::Type::Result { ok, err } => TypeAst::Result {
            ok: Box::new(lower_type_ast(*ok)),
            err: Box::new(lower_type_ast(*err)),
        },
        ast::Type::Option { some } => TypeAst::Option {
            some: Box::new(lower_type_ast(*some)),
        },
        // A Channel<From, To, Msg> handle is an i64 (ABI-1 by-handle). As an
        // actor capture parameter type it lowers to i64 so the param matches the
        // handle value flowing through ctx. The From/To/Msg type-level metadata
        // is not represented at this layer yet (B.1b captures the handle only).
        ast::Type::Channel { .. } => TypeAst::Named("i64".to_string()),
        // Monomorphization replaces every generic application; one that
        // survives names no declared generic, so it stays an unknown type.
        generic @ ast::Type::Generic { .. } => TypeAst::Named(generic.to_string()),
        _ => TypeAst::Unit,
    }
}

/// Lower a `MATCH value { pat => body, ... }` into a nested if/else chain.
///
/// Integer/enum patterns become equality tests. Result patterns are lowered
/// through the transitional scalar ABI:
///
/// - `Ok(v)`  = `(payload << 1) | 1`
/// - `Err(e)` = `(payload << 1)`
///
/// Match destructuring uses `(value & 1)` as the branch tag and `(value >> 1)`
/// as the payload binding. This is not the final ADT layout; it is a compiler
/// foundation step that preserves Ok/Err meaning instead of silently dropping
/// arms.
fn lower_match_to_if(value: ast::Expr, arms: Vec<ast::MatchArm>) -> StmtAst {
    fn int_lit(value: i64) -> ExprAst {
        ExprAst::Literal(LiteralAst::Integer(value))
    }

    fn bin(left: ExprAst, op: BinaryOpAst, right: ExprAst) -> ExprAst {
        ExprAst::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        }
    }

    fn eq(left: ExprAst, right: ExprAst) -> ExprAst {
        bin(left, BinaryOpAst::Eq, right)
    }

    fn result_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn result_tag(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn result_payload(value: ExprAst) -> ExprAst {
        bin(result_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    fn mk_body_block(body: Vec<ast::Stmt>) -> BlockAst {
        BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }
    }

    fn option_abi_value(value: ExprAst) -> ExprAst {
        ExprAst::Cast {
            expr: Box::new(value),
            target: TypeAst::Named("i64".to_string()),
        }
    }

    fn option_tag(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::BitAnd, int_lit(1))
    }

    fn option_payload(value: ExprAst) -> ExprAst {
        bin(option_abi_value(value), BinaryOpAst::ShiftRight, int_lit(1))
    }

    fn mk_bound_block(binding: String, payload: ExprAst, body: Vec<ast::Stmt>) -> BlockAst {
        let mut statements = Vec::with_capacity(body.len() + 1);
        statements.push(Spanned {
            node: StmtAst::Let {
                name: binding,
                ty: Some(TypeAst::Named("i64".to_string())),
                value: Some(payload),
                initializer_span: Span::unknown(),
            },
            span: Span::unknown(),
        });
        statements.extend(body.into_iter().map(|s| Spanned {
            node: lower_stmt_ast(s),
            span: Span::unknown(),
        }));
        BlockAst { statements }
    }

    let value_ast = lower_expr_ast(value);
    let mut else_branch: Option<BlockAst> = None;
    let mut conditional: Vec<(ExprAst, BlockAst)> = Vec::new();
    let mut has_wildcard = false;
    let mut has_ok = false;
    let mut has_err = false;
    let mut has_some = false;
    let mut has_none = false;

    for arm in arms {
        match arm.pattern {
            ast::MatchPattern::Wildcard => {
                has_wildcard = true;
                else_branch = Some(mk_body_block(arm.body));
            }
            ast::MatchPattern::Ok { binding } => {
                has_ok = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Err { binding } => {
                has_err = true;
                let condition = eq(result_tag(value_ast.clone()), int_lit(0));
                let body = mk_bound_block(binding, result_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::Some { binding } => {
                has_some = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(1));
                let body = mk_bound_block(binding, option_payload(value_ast.clone()), arm.body);
                conditional.push((condition, body));
            }
            ast::MatchPattern::None => {
                has_none = true;
                let condition = eq(option_tag(value_ast.clone()), int_lit(0));
                conditional.push((condition, mk_body_block(arm.body)));
            }
            ast::MatchPattern::Identifier(name) => {
                let pat = ExprAst::EnumVariant {
                    enum_name: String::new(),
                    variant: name,
                };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Literal(expr) => {
                conditional.push((
                    eq(value_ast.clone(), lower_expr_ast(expr)),
                    mk_body_block(arm.body),
                ));
            }
            // A12-2.5: a payload-less `Enum::Variant` arm of a plain enum
            // (user enums and the built-in `IoError`) is an i64 tag test.
            ast::MatchPattern::Variant {
                enum_name,
                variant,
                binding: None,
            } => {
                let pat = ExprAst::EnumVariant { enum_name, variant };
                conditional.push((eq(value_ast.clone(), pat), mk_body_block(arm.body)));
            }
            ast::MatchPattern::Tuple(_) | ast::MatchPattern::Variant { .. } => {}
        }
    }

    let match_origin = if has_wildcard || (has_ok && has_err) || (has_some && has_none) {
        HirControlOrigin::LoweredExhaustiveMatch
    } else {
        HirControlOrigin::Plain
    };

    let mut acc: Option<BlockAst> = else_branch;
    for (condition, body) in conditional.into_iter().rev() {
        let if_stmt = StmtAst::If {
            condition,
            condition_span: Span::unknown(),
            then_branch: body,
            else_branch: acc.take(),
            control_origin: match_origin,
        };
        acc = Some(BlockAst {
            statements: vec![Spanned {
                node: if_stmt,
                span: Span::unknown(),
            }],
        });
    }

    match acc {
        Some(mut block) => {
            if block.statements.len() == 1 {
                block.statements.pop().unwrap().node
            } else {
                StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
            }
        }
        None => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
    }
}

/// The synthesized per-test entry (A23-2 R1): computes the full `I64` result
/// of the test callable and returns literal `0` or `1` through a branch.
fn test_entry_main(callable: &str) -> ast::Stmt {
    use ast::{BinaryOp, Expr, Stmt, Type};
    let span = Span::unknown();
    Stmt::Function {
        name: "main".to_string(),
        params: Vec::new(),
        return_type: Some(Type::I64),
        body: vec![Stmt::If {
            condition: Expr::Binary {
                left: Box::new(Expr::Call {
                    callee: Box::new(Expr::Variable(callable.to_string())),
                    args: Vec::new(),
                    span,
                    arg_spans: Vec::new(),
                }),
                op: BinaryOp::Equal,
                right: Box::new(Expr::Integer(0)),
            },
            condition_span: span,
            then_branch: vec![Stmt::Return {
                value: Expr::Integer(0),
                span,
            }],
            else_branch: vec![Stmt::Return {
                value: Expr::Integer(1),
                span,
            }],
        }],
        span,
        is_public: false,
    }
}

fn ast_stmt_span(stmt: &ast::Stmt) -> Span {
    match stmt {
        ast::Stmt::Function { span, .. }
        | ast::Stmt::TestFunction { span, .. }
        | ast::Stmt::Let { span, .. }
        | ast::Stmt::Assign { span, .. }
        | ast::Stmt::Return { span, .. }
        | ast::Stmt::Print { span, .. }
        | ast::Stmt::Break { span }
        | ast::Stmt::Continue { span } => *span,
        _ => Span::unknown(),
    }
}

fn lower_spanned_stmt(stmt: ast::Stmt) -> Spanned<StmtAst> {
    let span = ast_stmt_span(&stmt);
    Spanned {
        node: lower_stmt_ast(stmt),
        span,
    }
}
fn lower_stmt_ast(stmt: ast::Stmt) -> StmtAst {
    use ast::Stmt;
    match stmt {
        Stmt::Let {
            name,
            declared_type,
            value,
            initializer_span,
            ..
        } => StmtAst::Let {
            name,
            ty: declared_type.map(lower_type_ast),
            value: Some(lower_expr_ast(value)),
            initializer_span,
        },
        Stmt::Print { value, span } => StmtAst::Expr(ExprAst::Call {
            callee: Box::new(ExprAst::Variable("print".to_string())),
            args: vec![lower_expr_ast(value)],
            span,
            arg_spans: vec![span],
        }),
        Stmt::Return { value, .. } => StmtAst::Return(Some(lower_expr_ast(value))),
        Stmt::ExprStmt { value } => StmtAst::Expr(lower_expr_ast(value)),
        Stmt::Assign {
            target,
            value,
            target_span,
            value_span,
            ..
        } => StmtAst::Assign {
            target: lower_expr_ast(target),
            value: lower_expr_ast(value),
            target_span,
            value_span,
        },
        Stmt::If {
            condition,
            condition_span,
            then_branch,
            else_branch,
        } => StmtAst::If {
            condition: lower_expr_ast(condition),
            condition_span,
            control_origin: HirControlOrigin::Plain,
            then_branch: BlockAst {
                statements: then_branch.into_iter().map(lower_spanned_stmt).collect(),
            },
            else_branch: Some(BlockAst {
                statements: else_branch.into_iter().map(lower_spanned_stmt).collect(),
            }),
        },
        Stmt::While { condition, body } => StmtAst::While {
            condition: lower_expr_ast(condition),
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Loop { body } => StmtAst::Loop {
            body: BlockAst {
                statements: body.into_iter().map(lower_spanned_stmt).collect(),
            },
        },
        Stmt::Break { .. } => StmtAst::Break,
        Stmt::Continue { .. } => StmtAst::Continue,
        Stmt::UnsafeBlock { body } => StmtAst::UnsafeBlock(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware zone preserved; codegen emits its memory ops as
        // volatile MMIO (see emit_hardware_zone). Body is lowered like a block.
        Stmt::HardwareZone { body } => StmtAst::HardwareZone(BlockAst {
            statements: body.into_iter().map(lower_spanned_stmt).collect(),
        }),
        // hardware register decl binds `name` to a fixed
        // MMIO address; codegen resolves it via inttoptr (not an alloca).
        Stmt::HardwareDecl { name, ty, address } => StmtAst::HardwareDecl {
            name,
            ty: Some(lower_type_ast(ty)),
            address: match address {
                ast::Expr::AddressOfLiteral(v) => v,
                _ => 0,
            },
        },
        Stmt::Use { .. } => {
            // Use imports are not yet HIR-lowered.
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Function { .. }
        | Stmt::TestFunction { .. }
        | Stmt::StructDecl { .. }
        | Stmt::EnumDecl { .. }
        | Stmt::GenericFunction { .. }
        | Stmt::GenericEnumDecl { .. }
        | Stmt::ExternBlock { .. } => {
            // These should have been extracted at the item level, not statements
            StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit))
        }
        Stmt::Match { value, arms } => lower_match_to_if(value, arms),
        _ => StmtAst::Expr(ExprAst::Literal(LiteralAst::Unit)),
    }
}

fn lower_expr_ast(expr: ast::Expr) -> ExprAst {
    match expr {
        ast::Expr::Integer(v) => ExprAst::Literal(LiteralAst::Integer(v)),
        ast::Expr::TypedInteger { value, ty } => ExprAst::Literal(LiteralAst::TypedInteger {
            value,
            ty: match ty {
                ast::Type::I8 => PrimitiveType::I8,
                ast::Type::I16 => PrimitiveType::I16,
                ast::Type::I32 => PrimitiveType::I32,
                ast::Type::U8 => PrimitiveType::U8,
                ast::Type::U16 => PrimitiveType::U16,
                ast::Type::U32 => PrimitiveType::U32,
                ast::Type::U64 => PrimitiveType::U64,
                // The parser only builds suffixes for the eight integer widths.
                _ => PrimitiveType::I64,
            },
        }),
        ast::Expr::Float { bits, ty } => ExprAst::Literal(LiteralAst::Float {
            bits,
            ty: match ty {
                ast::Type::F32 => PrimitiveType::F32,
                _ => PrimitiveType::F64,
            },
        }),
        ast::Expr::Cast { expr, target } => ExprAst::Cast {
            expr: Box::new(lower_expr_ast(*expr)),
            target: lower_type_ast(target),
        },
        ast::Expr::Boolean(v) => ExprAst::Literal(LiteralAst::Boolean(v)),
        ast::Expr::StringLiteral(s) => ExprAst::Literal(LiteralAst::String(s)),
        ast::Expr::Variable(name) => ExprAst::Variable(name),
        ast::Expr::AddressOfLiteral(v) => ExprAst::Literal(LiteralAst::Integer(v)),
        ast::Expr::Call {
            callee,
            args,
            span,
            arg_spans,
        } => ExprAst::Call {
            callee: Box::new(lower_expr_ast(*callee)),
            args: args.into_iter().map(lower_expr_ast).collect(),
            span,
            arg_spans,
        },
        ast::Expr::QualifiedCall {
            module,
            function,
            args,
        } => ExprAst::QualifiedCall {
            module,
            function,
            args: args.into_iter().map(lower_expr_ast).collect(),
        },
        ast::Expr::Binary { left, op, right } => ExprAst::Binary {
            left: Box::new(lower_expr_ast(*left)),
            op: lower_binary_op(op),
            right: Box::new(lower_expr_ast(*right)),
        },
        ast::Expr::Index { base, index } => ExprAst::Index {
            base: Box::new(lower_expr_ast(*base)),
            index: Box::new(lower_expr_ast(*index)),
        },
        ast::Expr::ArrayLiteral {
            elements,
            element_spans,
        } => ExprAst::ArrayLiteral {
            elements: elements.into_iter().map(lower_expr_ast).collect(),
            element_spans,
        },
        ast::Expr::Grouped(inner) => lower_expr_ast(*inner),
        // ─── Threading (A3) — lowered to ExprAst ───
        ast::Expr::Spawn { actor_name, args } => ExprAst::Spawn {
            actor_name,
            args: args.into_iter().map(lower_expr_ast).collect(),
        },
        ast::Expr::Join { actor_name } => ExprAst::Join { actor_name },
        ast::Expr::Send {
            channel_name,
            value,
        } => ExprAst::ChannelSend {
            channel_name,
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Recv { channel_name } => ExprAst::ChannelRecv { channel_name },
        ast::Expr::ChannelCreate { capacity } => ExprAst::ChannelCreate {
            capacity: Box::new(lower_expr_ast(*capacity)),
        },
        // ─── Phase 3: Backpressure + Scheduler (A4) ───
        ast::Expr::TrySend {
            channel_name,
            value,
        } => ExprAst::ChannelTrySend {
            channel_name,
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::TryRecv { channel_name } => ExprAst::ChannelTryRecv { channel_name },
        ast::Expr::Yield => ExprAst::Call {
            callee: Box::new(ExprAst::Variable("logicodex_yield".to_string())),
            args: vec![],
            span: Span::unknown(),
            arg_spans: vec![],
        },
        ast::Expr::Sleep { duration_ms } => {
            let dur = lower_expr_ast(*duration_ms);
            ExprAst::Call {
                callee: Box::new(ExprAst::Variable("logicodex_sleep".to_string())),
                args: vec![dur],
                span: Span::unknown(),
                arg_spans: vec![Span::unknown()],
            }
        }
        ast::Expr::TimeoutRecv {
            channel_name,
            timeout_ms,
        } => {
            let to = lower_expr_ast(*timeout_ms);
            ExprAst::Call {
                callee: Box::new(ExprAst::Variable("logicodex_timeout_recv".to_string())),
                args: vec![ExprAst::Literal(LiteralAst::String(channel_name)), to],
                span: Span::unknown(),
                arg_spans: vec![Span::unknown(), Span::unknown()],
            }
        }
        ast::Expr::FieldAccess { base, field } => ExprAst::Field {
            base: Box::new(lower_expr_ast(*base)),
            field,
        },
        ast::Expr::Ok { value } => ExprAst::ResultOk {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Err { value } => ExprAst::ResultErr {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::Some { value } => ExprAst::OptionSome {
            value: Box::new(lower_expr_ast(*value)),
        },
        ast::Expr::None => ExprAst::OptionNone,
        ast::Expr::EnumVariant { enum_name, variant } => {
            ExprAst::EnumVariant { enum_name, variant }
        }
        // Unary operators. The parser carries the operator as a string ("-" for
        // negation, "!" for logical not); map it to the typed UnaryOpAst here.
        // Previously this fell through to the `_` arm below and was silently
        // lowered to Unit, so `-5` compiled to 0 -- a correctness bug.
        ast::Expr::Unary { op, operand } => {
            let mapped = match op.as_str() {
                "-" => UnaryOpAst::Negate,
                "!" => UnaryOpAst::LogicalNot,
                // Unknown unary operator: preserve old behaviour (Unit) rather
                // than guess. Parser only ever emits "-" or "!" today.
                _ => return ExprAst::Literal(LiteralAst::Unit),
            };
            ExprAst::Unary {
                op: mapped,
                expr: Box::new(lower_expr_ast(*operand)),
            }
        }
        _ => ExprAst::Literal(LiteralAst::Unit),
    }
}

fn lower_binary_op(op: ast::BinaryOp) -> BinaryOpAst {
    match op {
        ast::BinaryOp::Add => BinaryOpAst::Add,
        ast::BinaryOp::Subtract => BinaryOpAst::Sub,
        ast::BinaryOp::Multiply => BinaryOpAst::Mul,
        ast::BinaryOp::Divide => BinaryOpAst::Div,
        ast::BinaryOp::Modulo => BinaryOpAst::Mod,
        ast::BinaryOp::Greater => BinaryOpAst::Gt,
        ast::BinaryOp::GreaterEqual => BinaryOpAst::Gte,
        ast::BinaryOp::Less => BinaryOpAst::Lt,
        ast::BinaryOp::LessEqual => BinaryOpAst::Lte,
        ast::BinaryOp::Equal => BinaryOpAst::Eq,
        ast::BinaryOp::NotEqual => BinaryOpAst::NotEq,
        ast::BinaryOp::And => BinaryOpAst::LogicalAnd,
        ast::BinaryOp::Or => BinaryOpAst::LogicalOr,
        ast::BinaryOp::BitAnd => BinaryOpAst::BitAnd,
        ast::BinaryOp::BitOr => BinaryOpAst::BitOr,
        ast::BinaryOp::BitXor => BinaryOpAst::BitXor,
        ast::BinaryOp::ShiftLeft => BinaryOpAst::ShiftLeft,
        ast::BinaryOp::ShiftRight => BinaryOpAst::ShiftRight,
    }
}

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

/// GN-6: at most this many distinct instances per program.
const GENERIC_INSTANCE_LIMIT: usize = 256;

struct GenericFnDef {
    type_params: Vec<String>,
    params: Vec<ast::Param>,
    return_type: Option<ast::Type>,
    body: Vec<ast::Stmt>,
    span: Span,
}

struct GenericEnumDef {
    type_params: Vec<String>,
    variants: Vec<ast::GenericVariant>,
}

#[derive(Clone)]
struct EnumInstance {
    generic: String,
    args: Vec<ast::Type>,
    /// Concrete payload type of each variant, in declaration order.
    payloads: Vec<Option<ast::Type>>,
}

type Bindings = HashMap<String, ast::Type>;

struct Monomorphizer {
    fns: HashMap<String, GenericFnDef>,
    enums: HashMap<String, GenericEnumDef>,
    signatures: HashMap<String, (Vec<ast::Type>, Option<ast::Type>)>,
    structs: std::collections::HashSet<String>,
    /// Declared field types of every struct, for expected-type propagation.
    struct_fields: HashMap<String, Vec<(String, ast::Type)>>,
    /// Unit-only enums (user declared and the built-in `IoError`) with their
    /// variants, used to default unselected payload slots.
    plain_enums: HashMap<String, Vec<String>>,
    /// The built-in `IoError` is emitted only when the program names it.
    io_error_used: bool,
    /// Set while walking a direct argument of a module-qualified call, whose
    /// parameter types the monomorphizer cannot see: an untyped `None` then
    /// keeps its scalar-ABI form for `semantic_gate` to check, as before PR-12.
    scalar_fallback: bool,
    instances: std::collections::HashSet<String>,
    enum_instances: HashMap<String, EnumInstance>,
    enum_items: Vec<ast::Stmt>,
    fn_items: Vec<ast::Stmt>,
    queue: std::collections::VecDeque<(String, String, Bindings)>,
    subst: Bindings,
    scopes: Vec<HashMap<String, ast::Type>>,
    return_type: Option<ast::Type>,
    span: Span,
    temp_counter: usize,
    limit_reported: bool,
    diagnostics: Vec<Diagnostic>,
}

/// Expand every generic function and enum of `program` into concrete items.
/// A program without generic declarations is returned unchanged.
pub fn monomorphize(program: ast::Program) -> Result<ast::Program, Vec<Diagnostic>> {
    use ast::Stmt;
    let mut mono = Monomorphizer {
        fns: HashMap::new(),
        enums: builtin_generic_enums(),
        signatures: HashMap::new(),
        structs: Default::default(),
        struct_fields: HashMap::new(),
        plain_enums: HashMap::new(),
        io_error_used: false,
        scalar_fallback: false,
        instances: Default::default(),
        enum_instances: HashMap::new(),
        enum_items: Vec::new(),
        fn_items: Vec::new(),
        queue: Default::default(),
        subst: HashMap::new(),
        scopes: vec![HashMap::new()],
        return_type: None,
        span: Span::unknown(),
        temp_counter: 0,
        limit_reported: false,
        diagnostics: Vec::new(),
    };
    let mut kept = Vec::new();
    for stmt in program.statements {
        match stmt {
            Stmt::GenericFunction {
                name,
                type_params,
                params,
                return_type,
                body,
                span,
            } => {
                mono.reject_builtin_redeclaration(&name, span);
                mono.fns.insert(
                    name,
                    GenericFnDef {
                        type_params,
                        params,
                        return_type,
                        body,
                        span,
                    },
                );
            }
            Stmt::GenericEnumDecl {
                name,
                type_params,
                variants,
                span,
            } => {
                if mono.reject_builtin_redeclaration(&name, span) {
                    continue;
                }
                mono.enums.insert(
                    name,
                    GenericEnumDef {
                        type_params,
                        variants,
                    },
                );
            }
            other => {
                match &other {
                    Stmt::Function {
                        name,
                        params,
                        return_type,
                        span,
                        ..
                    } => {
                        mono.reject_builtin_redeclaration(name, *span);
                        mono.signatures.insert(
                            name.clone(),
                            (
                                params.iter().map(|p| p.ty.clone()).collect(),
                                return_type.clone(),
                            ),
                        );
                    }
                    Stmt::StructDecl { name, fields, .. } => {
                        mono.reject_builtin_redeclaration(name, Span::unknown());
                        mono.structs.insert(name.clone());
                        mono.struct_fields.insert(
                            name.clone(),
                            fields
                                .iter()
                                .map(|f| (f.name.clone(), f.ty.clone()))
                                .collect(),
                        );
                    }
                    Stmt::EnumDecl { name, variants } => {
                        mono.reject_builtin_redeclaration(name, Span::unknown());
                        mono.plain_enums.insert(name.clone(), variants.clone());
                    }
                    _ => {}
                }
                kept.push(other);
            }
        }
    }
    mono.check_generic_declarations();
    mono.walk_stmts(&mut kept);
    while let Some((instance, generic, bindings)) = mono.queue.pop_front() {
        mono.instantiate_function(instance, &generic, bindings);
    }
    if !mono.diagnostics.is_empty() {
        return Err(mono.diagnostics);
    }
    let mut statements = Vec::new();
    if mono.io_error_used {
        statements.push(ast::Stmt::EnumDecl {
            name: IO_ERROR.to_string(),
            variants: IO_ERROR_VARIANTS.iter().map(|v| v.to_string()).collect(),
        });
    }
    statements.extend(mono.enum_items);
    statements.extend(kept);
    statements.extend(mono.fn_items);
    Ok(ast::Program::new(statements))
}

/// A12-1.3: the IO-2 variants, in declaration order.
const IO_ERROR: &str = "IoError";
/// Instance name of the built-in `Result<I64, IoError>` (see `instance_name`).
pub(crate) const IO_RESULT_INSTANCE: &str = "Result<I64,IoError>";
/// I/O intrinsics that return `Result<I64, IoError>` (`file_exists` returns `Bool`).
const IO_RESULT_INTRINSICS: [&str; 6] = [
    "file_read_text",
    "file_read_at",
    "file_write_text",
    "stdin_read_line",
    "stdout_write",
    "stderr_write",
];
const IO_ERROR_VARIANTS: [&str; 7] = [
    "NotFound",
    "PermissionDenied",
    "TooLarge",
    "InvalidUtf8",
    "EndOfInput",
    "Interrupted",
    "Other",
];

/// A12-1.1: the compiler-provided generic enums, registered before user items.
fn builtin_generic_enums() -> HashMap<String, GenericEnumDef> {
    let param = || Some(ast::Type::Named("T".to_string()));
    let variant = |name: &str, payload: Option<ast::Type>| ast::GenericVariant {
        name: name.to_string(),
        payload,
    };
    HashMap::from([
        (
            "Option".to_string(),
            GenericEnumDef {
                type_params: vec!["T".to_string()],
                variants: vec![variant("Some", param()), variant("None", None)],
            },
        ),
        (
            "Result".to_string(),
            GenericEnumDef {
                type_params: vec!["T".to_string(), "E".to_string()],
                variants: vec![
                    variant("Ok", param()),
                    variant("Err", Some(ast::Type::Named("E".to_string()))),
                ],
            },
        ),
    ])
}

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

/// Payload field of an enum instance. HIR locals carry no names, so the
/// reserved `__ldx_match_` prefix of the generated match temporary (A12-2.3) is
/// carried by the payload field it is extracted through. The `#` cannot be
/// spelled in source and user names with the `__ldx_` prefix are rejected, so
/// only generated code can name it: `semantic_gate` reads a payload extraction
/// from a local as the whole-value move of a `match` temporary (A12-1.2).
fn payload_field(index: usize) -> String {
    format!("{MATCH_PAYLOAD_PREFIX}{index}")
}

pub const MATCH_PAYLOAD_PREFIX: &str = "__ldx_match_v#";

/// Name prefix of the monomorphizer's generated `match` temporaries.
const MATCH_TEMP_PREFIX: &str = "__ldx_match_";

fn is_builtin_name(name: &str) -> bool {
    matches!(name, "Option" | "Result" | IO_ERROR)
}

/// Representation rule (A12-1.1): only these two forms keep the transitional
/// 8-byte scalar ABI; every other instantiation becomes an enum instance.
fn is_scalar_abi_option(some: &ast::Type) -> bool {
    matches!(some, ast::Type::I64)
}

fn is_scalar_abi_result(ok: &ast::Type, err: &ast::Type) -> bool {
    matches!((ok, err), (ast::Type::I64, ast::Type::I64))
}

fn instance_name(generic: &str, args: &[ast::Type]) -> String {
    let rendered: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    format!("{generic}<{}>", rendered.join(","))
}

impl Monomorphizer {
    fn error(&mut self, code: DiagnosticCode, id: &'static str, fields: &[(&'static str, String)]) {
        self.diagnostics.push(Diagnostic::from_catalog(
            code,
            Severity::Error,
            id,
            fields.to_vec(),
            self.span,
        ));
    }

    /// A12-1.1/A12-1.3: `Option`, `Result` and `IoError` belong to the
    /// compiler. `true` when `name` is one of them (and an error was raised).
    fn reject_builtin_redeclaration(&mut self, name: &str, span: Span) -> bool {
        if !is_builtin_name(name) {
            return false;
        }
        self.span = span;
        self.error(
            DiagnosticCode::DuplicateDefinition,
            "hir.builtin_redeclared",
            &[("name", name.to_string())],
        );
        true
    }

    /// Value used to fill a payload slot the constructed variant does not use.
    fn default_value(&mut self, ty: &ast::Type, depth: usize) -> Option<ast::Expr> {
        use ast::Type;
        match ty {
            Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64 => Some(ast::Expr::Integer(0)),
            Type::Bool => Some(ast::Expr::Boolean(false)),
            Type::OwnedText { .. } => Some(ast::Expr::StringLiteral(String::new())),
            Type::Option { .. } => Some(ast::Expr::None),
            Type::Result { .. } => Some(ast::Expr::Ok {
                value: Box::new(ast::Expr::Integer(0)),
            }),
            Type::Named(name) if depth < 16 => {
                if let Some(variant) = self.plain_enums.get(name).and_then(|v| v.first()) {
                    return Some(ast::Expr::EnumVariant {
                        enum_name: name.clone(),
                        variant: variant.clone(),
                    });
                }
                if name == IO_ERROR {
                    self.io_error_used = true;
                    return Some(ast::Expr::EnumVariant {
                        enum_name: name.clone(),
                        variant: IO_ERROR_VARIANTS[0].to_string(),
                    });
                }
                let payloads = self.enum_instances.get(name)?.payloads.clone();
                let mut args = vec![ast::Expr::Integer(0)];
                for payload in payloads.iter().flatten() {
                    args.push(self.default_value(payload, depth + 1)?);
                }
                let arg_spans = vec![self.span; args.len()];
                Some(ast::Expr::Call {
                    callee: Box::new(ast::Expr::Variable(name.clone())),
                    args,
                    span: self.span,
                    arg_spans,
                })
            }
            _ => None,
        }
    }

    fn lookup(&self, name: &str) -> Option<ast::Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    /// A12-2.3: user locals, parameters and match bindings may not use the
    /// reserved `__ldx_` prefix (generated temporaries are never walked here).
    fn reject_reserved_name(&mut self, name: &str) {
        if crate::module_loader::is_reserved_symbol(name) {
            self.diagnostics
                .push(reserved_prefix_diagnostic(name, self.span));
        }
    }

    fn define(&mut self, name: &str, ty: Option<ast::Type>) {
        if let (Some(ty), Some(scope)) = (ty, self.scopes.last_mut()) {
            scope.insert(name.to_string(), ty);
        }
    }

    // ----- declarations --------------------------------------------------

    /// GN-1: capacities are never parameters. A generic declaration that is
    /// never instantiated is otherwise unchecked, so its signature types are
    /// validated here: every `STR[N]` needs a literal capacity.
    fn check_generic_declarations(&mut self) {
        fn has_bad_capacity(ty: &ast::Type) -> bool {
            use ast::Type;
            match ty {
                Type::OwnedText { capacity } => *capacity == 0,
                Type::Pointer(t) => has_bad_capacity(t),
                Type::Slice { element }
                | Type::Array { element, .. }
                | Type::Buffer { element } => has_bad_capacity(element),
                Type::Option { some } => has_bad_capacity(some),
                Type::Result { ok, err } => has_bad_capacity(ok) || has_bad_capacity(err),
                Type::Generic { args, .. } => args.iter().any(has_bad_capacity),
                _ => false,
            }
        }
        let mut bad: Vec<(Span, String)> = Vec::new();
        for (name, def) in &self.fns {
            let in_params = def.params.iter().any(|p| has_bad_capacity(&p.ty));
            let in_return = def.return_type.as_ref().is_some_and(has_bad_capacity);
            if in_params || in_return {
                bad.push((def.span, name.clone()));
            }
        }
        for (name, def) in &self.enums {
            let in_payload = def
                .variants
                .iter()
                .any(|v| v.payload.as_ref().is_some_and(has_bad_capacity));
            if in_payload {
                bad.push((Span::unknown(), name.clone()));
            }
        }
        bad.sort_by(|a, b| a.1.cmp(&b.1));
        for (span, generic) in bad {
            self.span = span;
            self.error(
                DiagnosticCode::TextCapacityInvalid,
                "hir.generic_capacity_parameter",
                &[("generic", generic)],
            );
        }
    }

    // ----- types ---------------------------------------------------------

    fn resolve_type(&mut self, ty: &ast::Type) -> ast::Type {
        let bindings = self.subst.clone();
        self.resolve_with(ty, &bindings)
    }

    /// Replace type parameters by `bindings` and generic applications by
    /// their concrete instance names.
    fn resolve_with(&mut self, ty: &ast::Type, bindings: &Bindings) -> ast::Type {
        use ast::Type;
        let mut inner = |this: &mut Self, t: &Type| Box::new(this.resolve_with(t, bindings));
        match ty {
            Type::Named(name) => {
                if name == IO_ERROR {
                    self.io_error_used = true;
                }
                bindings
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| Type::Named(name.clone()))
            }
            Type::Generic { name, args } => {
                let args: Vec<Type> = args
                    .iter()
                    .map(|a| self.resolve_with(a, bindings))
                    .collect();
                match self.request_enum(name, &args) {
                    Some(instance) => Type::Named(instance),
                    None => Type::Named(instance_name(name, &args)),
                }
            }
            Type::Pointer(t) => Type::Pointer(inner(self, t)),
            Type::Slice { element } => Type::Slice {
                element: inner(self, element),
            },
            Type::Array { element, len } => Type::Array {
                element: inner(self, element),
                len: *len,
            },
            Type::Buffer { element } => Type::Buffer {
                element: inner(self, element),
            },
            Type::Result { ok, err } => {
                let ok = self.resolve_with(ok, bindings);
                let err = self.resolve_with(err, bindings);
                if is_scalar_abi_result(&ok, &err) {
                    return Type::Result {
                        ok: Box::new(ok),
                        err: Box::new(err),
                    };
                }
                self.builtin_instance_type("Result", vec![ok, err])
            }
            Type::Option { some } => {
                let some = self.resolve_with(some, bindings);
                if is_scalar_abi_option(&some) {
                    return Type::Option {
                        some: Box::new(some),
                    };
                }
                self.builtin_instance_type("Option", vec![some])
            }
            other => other.clone(),
        }
    }

    /// A17-1/AUD-1 monomorphizer extension: a call of an I/O intrinsic forces
    /// the built-in `Result<I64, IoError>` instance (and the `IoError` enum) so
    /// the unannotated `match`/call forms work, without any scalar-ABI, codegen,
    /// types or layout change. `file_exists` returns `Bool`. A user function of
    /// the same name is not an intrinsic call.
    fn io_intrinsic_return(&mut self, name: &str) -> Option<ast::Type> {
        if self.signatures.contains_key(name) || self.structs.contains(name) {
            return None;
        }
        if name == "file_exists" {
            return Some(ast::Type::Bool);
        }
        if !IO_RESULT_INTRINSICS.contains(&name) {
            return None;
        }
        self.io_error_used = true;
        Some(self.builtin_instance_type(
            "Result",
            vec![ast::Type::I64, ast::Type::Named(IO_ERROR.to_string())],
        ))
    }

    /// The concrete instance type of a built-in generic enum.
    fn builtin_instance_type(&mut self, generic: &str, args: Vec<ast::Type>) -> ast::Type {
        let name = match self.request_enum(generic, &args) {
            Some(instance) => instance,
            None => instance_name(generic, &args),
        };
        ast::Type::Named(name)
    }

    /// The generic (`Option` or `Result`) an instance type belongs to.
    fn builtin_generic_of(&self, ty: Option<&ast::Type>) -> Option<(String, Vec<ast::Type>)> {
        let Some(ast::Type::Named(name)) = ty else {
            return None;
        };
        let info = self.enum_instances.get(name)?;
        matches!(info.generic.as_str(), "Option" | "Result")
            .then(|| (info.generic.clone(), info.args.clone()))
    }

    /// Bind type parameters by matching a parameter type against an argument
    /// type. `Err` carries (parameter, first, second) on a conflict.
    fn unify(
        &self,
        pattern: &ast::Type,
        actual: &ast::Type,
        params: &[String],
        bindings: &mut Bindings,
    ) -> Result<(), (String, String, String)> {
        use ast::Type;
        match (pattern, actual) {
            (Type::Named(name), _) if params.contains(name) => match bindings.get(name) {
                Some(bound) if bound != actual => {
                    Err((name.clone(), bound.to_string(), actual.to_string()))
                }
                Some(_) => Ok(()),
                None => {
                    bindings.insert(name.clone(), actual.clone());
                    Ok(())
                }
            },
            (Type::Generic { name, args }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if &info.generic == name && info.args.len() == args.len() {
                        for (p, a) in args.iter().zip(&info.args) {
                            self.unify(p, a, params, bindings)?;
                        }
                    }
                }
                Ok(())
            }
            (Type::Option { some: p }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if info.generic == "Option" && info.args.len() == 1 {
                        self.unify(p, &info.args[0], params, bindings)?;
                    }
                }
                Ok(())
            }
            (Type::Result { ok, err }, Type::Named(instance)) => {
                if let Some(info) = self.enum_instances.get(instance) {
                    if info.generic == "Result" && info.args.len() == 2 {
                        self.unify(ok, &info.args[0], params, bindings)?;
                        self.unify(err, &info.args[1], params, bindings)?;
                    }
                }
                Ok(())
            }
            (Type::Pointer(p), Type::Pointer(a))
            | (Type::Slice { element: p }, Type::Slice { element: a })
            | (Type::Array { element: p, .. }, Type::Array { element: a, .. })
            | (Type::Buffer { element: p }, Type::Buffer { element: a })
            | (Type::Option { some: p }, Type::Option { some: a }) => {
                self.unify(p, a, params, bindings)
            }
            (Type::Result { ok: po, err: pe }, Type::Result { ok: ao, err: ae }) => {
                self.unify(po, ao, params, bindings)?;
                self.unify(pe, ae, params, bindings)
            }
            _ => Ok(()),
        }
    }

    // ----- instances -----------------------------------------------------

    /// Reserve an instance name. `false` means the GN-6 limit was hit and the
    /// instance must not be created.
    fn reserve_instance(&mut self, name: &str) -> bool {
        if self.instances.contains(name) {
            return true;
        }
        if self.instances.len() >= GENERIC_INSTANCE_LIMIT {
            if !self.limit_reported {
                self.limit_reported = true;
                self.error(
                    DiagnosticCode::GenericInstanceLimit,
                    "hir.generic_instance_limit",
                    &[
                        ("instance", name.to_string()),
                        ("limit", GENERIC_INSTANCE_LIMIT.to_string()),
                    ],
                );
            }
            return false;
        }
        self.instances.insert(name.to_string());
        true
    }

    fn request_function(&mut self, generic: &str, args: Vec<ast::Type>) -> String {
        let name = instance_name(generic, &args);
        if self.instances.contains(&name) {
            return name;
        }
        if self.reserve_instance(&name) {
            let params = self.fns[generic].type_params.clone();
            let bindings: Bindings = params.into_iter().zip(args).collect();
            self.queue
                .push_back((name.clone(), generic.to_string(), bindings));
        }
        name
    }

    fn request_enum(&mut self, generic: &str, args: &[ast::Type]) -> Option<String> {
        let Some(def) = self.enums.get(generic) else {
            self.error(
                DiagnosticCode::UnknownType,
                "hir.generic_not_generic",
                &[("name", generic.to_string())],
            );
            return None;
        };
        let type_params = def.type_params.clone();
        let variants = def.variants.clone();
        if type_params.len() != args.len() {
            let expected = type_params.len();
            self.error(
                DiagnosticCode::TypeMismatch,
                "hir.generic_type_argument_count",
                &[
                    ("generic", generic.to_string()),
                    ("expected", expected.to_string()),
                    ("found", args.len().to_string()),
                ],
            );
            return None;
        }
        let name = instance_name(generic, args);
        if self.instances.contains(&name) {
            return Some(name);
        }
        if !self.reserve_instance(&name) {
            return Some(name);
        }
        let bindings: Bindings = type_params
            .iter()
            .cloned()
            .zip(args.iter().cloned())
            .collect();
        // Registered before payload resolution so a self-referential enum
        // cannot recurse forever.
        self.enum_instances.insert(
            name.clone(),
            EnumInstance {
                generic: generic.to_string(),
                args: args.to_vec(),
                payloads: Vec::new(),
            },
        );
        let payloads: Vec<Option<ast::Type>> = variants
            .iter()
            .map(|v| v.payload.as_ref().map(|t| self.resolve_with(t, &bindings)))
            .collect();
        let mut fields = vec![ast::Param {
            name: "tag".to_string(),
            ty: ast::Type::I64,
            mode: ast::ParamMode::Let,
        }];
        for (index, payload) in payloads.iter().enumerate() {
            if let Some(ty) = payload {
                fields.push(ast::Param {
                    name: payload_field(index),
                    ty: ty.clone(),
                    mode: ast::ParamMode::Let,
                });
            }
        }
        if let Some(info) = self.enum_instances.get_mut(&name) {
            info.payloads = payloads;
        }
        self.structs.insert(name.clone());
        self.enum_items.push(ast::Stmt::StructDecl {
            name: name.clone(),
            fields,
            span: Span::unknown(),
        });
        Some(name)
    }

    fn instantiate_function(&mut self, instance: String, generic: &str, bindings: Bindings) {
        let (params, return_type, mut body, span) = {
            let def = &self.fns[generic];
            (
                def.params.clone(),
                def.return_type.clone(),
                def.body.clone(),
                def.span,
            )
        };
        self.subst = bindings;
        self.span = span;
        let mut params = params;
        for param in &mut params {
            param.ty = self.resolve_type(&param.ty);
        }
        let return_type = return_type.map(|t| self.resolve_type(&t));
        let mut scope = HashMap::new();
        for param in &params {
            self.reject_reserved_name(&param.name);
            scope.insert(param.name.clone(), param.ty.clone());
        }
        self.scopes = vec![scope];
        self.return_type = return_type.clone();
        self.walk_stmts(&mut body);
        self.scopes = vec![HashMap::new()];
        self.return_type = None;
        self.subst = HashMap::new();
        self.fn_items.push(ast::Stmt::Function {
            name: instance,
            params,
            return_type,
            body,
            span,
            is_public: false,
        });
    }

    // ----- statements ----------------------------------------------------

    fn walk_block(&mut self, stmts: &mut Vec<ast::Stmt>) {
        self.scopes.push(HashMap::new());
        self.walk_stmts(stmts);
        self.scopes.pop();
    }

    fn walk_stmts(&mut self, stmts: &mut Vec<ast::Stmt>) {
        let mut index = 0;
        while index < stmts.len() {
            match self.walk_stmt(&mut stmts[index]) {
                Some(replacement) => {
                    let count = replacement.len();
                    stmts.splice(index..=index, replacement);
                    index += count;
                }
                None => index += 1,
            }
        }
    }

    fn walk_function(
        &mut self,
        params: &mut [ast::Param],
        return_type: &mut Option<ast::Type>,
        body: &mut Vec<ast::Stmt>,
    ) {
        let mut scope = HashMap::new();
        for param in params.iter_mut() {
            param.ty = self.resolve_type(&param.ty);
            self.reject_reserved_name(&param.name);
            scope.insert(param.name.clone(), param.ty.clone());
        }
        if let Some(ty) = return_type.as_mut() {
            *ty = self.resolve_type(ty);
        }
        let saved_return = std::mem::replace(&mut self.return_type, return_type.clone());
        self.scopes.push(scope);
        self.walk_stmts(body);
        self.scopes.pop();
        self.return_type = saved_return;
    }

    /// Walk one statement. `Some(stmts)` replaces it with those statements.
    fn walk_stmt(&mut self, stmt: &mut ast::Stmt) -> Option<Vec<ast::Stmt>> {
        use ast::Stmt;
        match stmt {
            Stmt::Let {
                name,
                declared_type,
                value,
                span,
                ..
            } => {
                self.span = *span;
                let expected = declared_type.as_ref().map(|t| self.resolve_type(t));
                if expected.is_some() {
                    *declared_type = expected.clone();
                }
                let inferred = self.walk_expr(value, expected.as_ref());
                let name = name.clone();
                self.reject_reserved_name(&name);
                self.define(&name, expected.or(inferred));
            }
            Stmt::Print { value, .. } | Stmt::ExprStmt { value } => {
                self.walk_expr(value, None);
            }
            Stmt::Return { value, span } => {
                self.span = *span;
                let expected = self.return_type.clone();
                self.walk_expr(value, expected.as_ref());
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.walk_expr(condition, None);
                self.walk_block(then_branch);
                self.walk_block(else_branch);
            }
            Stmt::While { condition, body } => {
                self.walk_expr(condition, None);
                self.walk_block(body);
            }
            Stmt::Loop { body } | Stmt::UnsafeBlock { body } | Stmt::HardwareZone { body } => {
                self.walk_block(body)
            }
            Stmt::Block(body) => self.walk_block(body),
            Stmt::For {
                variable,
                iterable,
                body,
            } => {
                self.walk_expr(iterable, None);
                self.scopes.push(HashMap::new());
                let variable = variable.clone();
                self.reject_reserved_name(&variable);
                self.define(&variable, Some(ast::Type::I64));
                self.walk_stmts(body);
                self.scopes.pop();
            }
            Stmt::Function {
                name,
                params,
                return_type,
                body,
                span,
                ..
            } => {
                self.span = *span;
                let _ = name;
                self.walk_function(params, return_type, body);
            }
            Stmt::Actor { params, body, .. } => {
                let mut none = None;
                self.walk_function(params, &mut none, body);
            }
            Stmt::StructDecl { fields, .. } => {
                for field in fields.iter_mut() {
                    field.ty = self.resolve_type(&field.ty);
                }
            }
            Stmt::Assign {
                target,
                value,
                span,
                ..
            } => {
                self.span = *span;
                let expected = self.walk_expr(target, None);
                self.walk_expr(value, expected.as_ref());
            }
            Stmt::IndexAssign { index, value, .. } => {
                self.walk_expr(index, None);
                self.walk_expr(value, None);
            }
            Stmt::Match { value, arms } => return self.walk_match(value, arms),
            Stmt::Use { .. }
            | Stmt::HardwareDecl { .. }
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::EnumDecl { .. }
            | Stmt::ExternBlock { .. }
            | Stmt::Service { .. }
            | Stmt::TestFunction { .. }
            | Stmt::GenericFunction { .. }
            | Stmt::GenericEnumDecl { .. } => {}
        }
        None
    }

    fn walk_match(
        &mut self,
        value: &mut ast::Expr,
        arms: &mut Vec<ast::MatchArm>,
    ) -> Option<Vec<ast::Stmt>> {
        use ast::{MatchPattern, Stmt};
        let scrutinee = self.walk_expr(value, None);
        // On an enum instance the built-in patterns are ordinary variants.
        if self.builtin_generic_of(scrutinee.as_ref()).is_some() {
            for arm in arms.iter_mut() {
                let (enum_name, variant, binding) = match &arm.pattern {
                    MatchPattern::Some { binding } => ("Option", "Some", Some(binding.clone())),
                    MatchPattern::None => ("Option", "None", None),
                    MatchPattern::Ok { binding } => ("Result", "Ok", Some(binding.clone())),
                    MatchPattern::Err { binding } => ("Result", "Err", Some(binding.clone())),
                    _ => continue,
                };
                arm.pattern = MatchPattern::Variant {
                    enum_name: enum_name.to_string(),
                    variant: variant.to_string(),
                    binding,
                };
            }
        }
        // Variant patterns of non-generic enums keep their existing lowering.
        let variant_enum = arms.iter().find_map(|arm| match &arm.pattern {
            MatchPattern::Variant { enum_name, .. } if self.enums.contains_key(enum_name) => {
                Some(enum_name.clone())
            }
            _ => None,
        });
        let Some(enum_name) = variant_enum else {
            for arm in arms.iter_mut() {
                self.scopes.push(HashMap::new());
                if let MatchPattern::Ok { binding }
                | MatchPattern::Err { binding }
                | MatchPattern::Some { binding } = &arm.pattern
                {
                    let binding = binding.clone();
                    self.reject_reserved_name(&binding);
                    self.define(&binding, Some(ast::Type::I64));
                }
                self.walk_stmts(&mut arm.body);
                self.scopes.pop();
            }
            return None;
        };
        let instance = match &scrutinee {
            Some(ast::Type::Named(name)) if self.enum_instances.contains_key(name) => name.clone(),
            _ => {
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[("generic", enum_name), ("parameter", "match".to_string())],
                );
                return None;
            }
        };
        let info = self.enum_instances[&instance].clone();
        let variants = self.enums[&info.generic].variants.clone();
        let tmp = format!("{MATCH_TEMP_PREFIX}{}", self.temp_counter);
        self.temp_counter += 1;
        let tmp_expr = || Box::new(ast::Expr::Variable(tmp.clone()));
        let field = |name: String| ast::Expr::FieldAccess {
            base: tmp_expr(),
            field: name,
        };

        let mut conditions: Vec<(ast::Expr, Vec<Stmt>)> = Vec::new();
        let mut otherwise: Option<Vec<Stmt>> = None;
        let mut covered = std::collections::HashSet::new();
        for arm in std::mem::take(arms) {
            let mut body = arm.body;
            match arm.pattern {
                MatchPattern::Variant {
                    enum_name,
                    variant,
                    binding,
                } if enum_name == info.generic => {
                    let Some(index) = variants.iter().position(|v| v.name == variant) else {
                        self.error(
                            DiagnosticCode::UnknownEnumVariant,
                            "hir.generic_unknown_variant",
                            &[("enum_name", enum_name), ("variant", variant)],
                        );
                        continue;
                    };
                    covered.insert(index);
                    self.scopes.push(HashMap::new());
                    let mut bound = Vec::new();
                    match (&binding, &info.payloads[index]) {
                        (Some(name), Some(ty)) => {
                            self.reject_reserved_name(name);
                            self.define(name, Some(ty.clone()));
                            bound.push(Stmt::Let {
                                name: name.clone(),
                                declared_type: Some(ty.clone()),
                                value: field(payload_field(index)),
                                span: self.span,
                                initializer_span: self.span,
                            });
                        }
                        (None, None) => {}
                        (found, expected) => {
                            self.error(
                                DiagnosticCode::TypeMismatch,
                                "hir.generic_variant_payload_arity",
                                &[
                                    ("enum_name", enum_name),
                                    ("variant", variant),
                                    ("expected", usize::from(expected.is_some()).to_string()),
                                    ("found", usize::from(found.is_some()).to_string()),
                                ],
                            );
                        }
                    }
                    self.walk_stmts(&mut body);
                    self.scopes.pop();
                    bound.extend(body);
                    let condition = ast::Expr::Binary {
                        left: Box::new(field("tag".to_string())),
                        op: ast::BinaryOp::Equal,
                        right: Box::new(ast::Expr::Integer(index as i64)),
                    };
                    conditions.push((condition, bound));
                }
                MatchPattern::Wildcard => {
                    self.walk_block(&mut body);
                    otherwise = Some(body);
                }
                _ => self.error(
                    DiagnosticCode::ParserUnsupportedFeature,
                    "hir.generic_pattern_unsupported",
                    &[("enum_name", info.generic.clone())],
                ),
            }
        }
        // A match covering every variant ends in a plain `else`, so flow
        // analysis sees every path through it.
        if otherwise.is_none() && covered.len() == variants.len() {
            otherwise = conditions.pop().map(|(_, body)| body);
        }
        let mut chain = otherwise.unwrap_or_default();
        for (condition, body) in conditions.into_iter().rev() {
            chain = vec![Stmt::If {
                condition,
                condition_span: Span::unknown(),
                then_branch: body,
                else_branch: chain,
            }];
        }
        let mut replacement = vec![Stmt::Let {
            name: tmp.clone(),
            declared_type: Some(ast::Type::Named(instance)),
            value: std::mem::replace(value, ast::Expr::None),
            span: self.span,
            initializer_span: self.span,
        }];
        replacement.extend(chain);
        Some(replacement)
    }

    // ----- expressions ---------------------------------------------------

    fn walk_exprs(&mut self, exprs: &mut [ast::Expr]) {
        for expr in exprs {
            self.walk_expr(expr, None);
        }
    }

    /// Walk and rewrite one expression, returning its concrete type when it
    /// can be determined from the arguments alone (GN-3).
    fn walk_expr(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{BinaryOp, Expr, Type};
        match expr {
            Expr::Integer(_) => Some(Type::I64),
            Expr::TypedInteger { ty, .. } | Expr::Float { ty, .. } => Some(ty.clone()),
            Expr::Cast { expr, target } => {
                self.walk_expr(expr, None);
                Some(target.clone())
            }
            Expr::Boolean(_) => Some(Type::Bool),
            Expr::Variable(name) => self.lookup(name),
            Expr::Grouped(inner) => self.walk_expr(inner, expected),
            Expr::Call {
                callee, args, span, ..
            } => {
                self.span = *span;
                let name = match &**callee {
                    Expr::Variable(name) => Some(name.clone()),
                    _ => None,
                };
                if let Some(name) = name {
                    if self.fns.contains_key(&name) {
                        let types: Vec<Option<Type>> =
                            args.iter_mut().map(|a| self.walk_expr(a, None)).collect();
                        self.span = *span;
                        return self.instantiate_call(&name, &types, callee);
                    }
                    if let Some(result) = self.io_intrinsic_return(&name) {
                        self.scalar_fallback = false;
                        self.walk_exprs(args);
                        return Some(result);
                    }
                    let signature = self.signatures.get(&name).cloned().or_else(|| {
                        self.struct_fields
                            .get(&name)
                            .map(|fields| (fields.iter().map(|f| f.1.clone()).collect(), None))
                    });
                    for (index, arg) in args.iter_mut().enumerate() {
                        let expected = signature
                            .as_ref()
                            .and_then(|(params, _)| params.get(index).cloned())
                            .map(|t| self.resolve_type(&t));
                        self.walk_expr(arg, expected.as_ref());
                    }
                    if let Some((_, ret)) = signature {
                        return ret.map(|t| self.resolve_type(&t));
                    }
                    return self.structs.contains(&name).then(|| Type::Named(name));
                }
                self.walk_expr(callee, None);
                self.walk_exprs(args);
                None
            }
            Expr::EnumConstruct { .. } | Expr::EnumVariant { .. } => {
                let (enum_name, variant, mut args, span) = match std::mem::replace(expr, Expr::None)
                {
                    Expr::EnumConstruct {
                        enum_name,
                        variant,
                        args,
                        span,
                    } => (enum_name, variant, args, span),
                    Expr::EnumVariant { enum_name, variant } => {
                        (enum_name, variant, Vec::new(), self.span)
                    }
                    _ => unreachable!("matched above"),
                };
                if !self.enums.contains_key(&enum_name) {
                    if enum_name == IO_ERROR {
                        self.io_error_used = true;
                    }
                    *expr = if args.is_empty() {
                        Expr::EnumVariant {
                            enum_name: enum_name.clone(),
                            variant,
                        }
                    } else {
                        Expr::EnumConstruct {
                            enum_name: enum_name.clone(),
                            variant,
                            args,
                            span,
                        }
                    };
                    return Some(Type::Named(enum_name));
                }
                let (built, ty) =
                    self.construct(&enum_name, &variant, &mut args, expected, span, None)?;
                *expr = built;
                Some(ty)
            }
            Expr::Binary { left, op, right } => {
                let left_ty = self.walk_expr(left, None);
                self.walk_expr(right, left_ty.as_ref());
                match op {
                    BinaryOp::Greater
                    | BinaryOp::GreaterEqual
                    | BinaryOp::Less
                    | BinaryOp::LessEqual
                    | BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::And
                    | BinaryOp::Or => Some(Type::Bool),
                    _ => left_ty,
                }
            }
            Expr::Unary { operand, .. } => self.walk_expr(operand, None),
            Expr::Index { base, index } => {
                self.walk_expr(base, None);
                self.walk_expr(index, None);
                None
            }
            Expr::FieldAccess { base, field } => {
                let base_ty = self.walk_expr(base, None);
                let Some(Type::Named(owner)) = base_ty else {
                    return None;
                };
                let ty = self
                    .struct_fields
                    .get(&owner)?
                    .iter()
                    .find(|(name, _)| name == field)?
                    .1
                    .clone();
                Some(self.resolve_type(&ty))
            }
            Expr::QualifiedCall { args, .. } => {
                for arg in args.iter_mut() {
                    self.scalar_fallback = true;
                    self.walk_expr(arg, None);
                    self.scalar_fallback = false;
                }
                None
            }
            Expr::ArrayLiteral { elements: args, .. }
            | Expr::MethodCall { args, .. }
            | Expr::Spawn { args, .. } => {
                self.walk_exprs(args);
                None
            }
            Expr::Ok { .. } | Expr::Err { .. } | Expr::Some { .. } | Expr::None => {
                self.walk_builtin_constructor(expr, expected)
            }
            Expr::Send { value, .. } | Expr::TrySend { value, .. } => {
                self.walk_expr(value, None);
                None
            }
            Expr::ChannelCreate { capacity } => {
                self.walk_expr(capacity, None);
                None
            }
            Expr::Sleep { duration_ms } => {
                self.walk_expr(duration_ms, None);
                None
            }
            Expr::TimeoutRecv { timeout_ms, .. } => {
                self.walk_expr(timeout_ms, None);
                None
            }
            Expr::StringLiteral(_)
            | Expr::AddressOfLiteral(_)
            | Expr::Recv { .. }
            | Expr::Join { .. }
            | Expr::TryRecv { .. }
            | Expr::Yield => None,
        }
    }

    /// `Some(x)`, `None`, `Ok(x)` and `Err(e)` (A12-1.1). The expected type
    /// picks the representation: the scalar ABI forms are left untouched,
    /// every other instance is built through the generic enum machinery.
    fn walk_builtin_constructor(
        &mut self,
        expr: &mut ast::Expr,
        expected: Option<&ast::Type>,
    ) -> Option<ast::Type> {
        use ast::{Expr, Type};
        let span = self.span;
        let scalar_fallback = std::mem::take(&mut self.scalar_fallback);
        let (generic, variant, payload) = match std::mem::replace(expr, Expr::None) {
            Expr::Some { value } => ("Option", "Some", Some(*value)),
            Expr::Ok { value } => ("Result", "Ok", Some(*value)),
            Expr::Err { value } => ("Result", "Err", Some(*value)),
            _ => ("Option", "None", None),
        };
        let restore = |payload: Option<Expr>| match (variant, payload) {
            ("Some", Some(value)) => Expr::Some {
                value: Box::new(value),
            },
            ("Ok", Some(value)) => Expr::Ok {
                value: Box::new(value),
            },
            ("Err", Some(value)) => Expr::Err {
                value: Box::new(value),
            },
            _ => Expr::None,
        };
        let mut payload = payload;
        let scalar_slot = Type::I64;

        let instance_args = match self.builtin_generic_of(expected) {
            Some((found, args)) if found == generic => Some(args),
            _ => None,
        };
        let type_args = if let Some(args) = instance_args {
            args
        } else if matches!(expected, Some(Type::Option { .. } | Type::Result { .. })) {
            if let Some(value) = payload.as_mut() {
                self.walk_expr(value, Some(&scalar_slot));
            }
            *expr = restore(payload);
            return expected.cloned();
        } else if expected.is_some() {
            if let Some(value) = payload.as_mut() {
                self.walk_expr(value, None);
            }
            *expr = restore(payload);
            return None;
        } else {
            self.span = span;
            let inferred = match payload.as_mut() {
                Some(value) => self.walk_expr(value, None),
                None => None,
            };
            let missing = match (variant, &inferred) {
                ("None", _) if scalar_fallback => None,
                ("None", _) => Some("T"),
                ("Ok", Some(ty)) if !is_scalar_abi_option(ty) => Some("E"),
                ("Err", Some(ty)) if !is_scalar_abi_option(ty) => Some("T"),
                _ => None,
            };
            if let Some(parameter) = missing {
                self.span = span;
                self.error(
                    DiagnosticCode::GenericTypeNotInferred,
                    "hir.generic_type_not_inferred",
                    &[
                        ("generic", generic.to_string()),
                        ("parameter", parameter.to_string()),
                    ],
                );
                *expr = restore(payload);
                return None;
            }
            match inferred {
                // Unknown payload types and `I64` keep the scalar ABI form.
                Some(ty) if variant == "Some" && !is_scalar_abi_option(&ty) => {
                    let args = vec![ty.clone()];
                    let instance = self.builtin_instance_type(generic, args);
                    let mut values: Vec<Expr> = payload.take().into_iter().collect();
                    let built = self.construct(
                        generic,
                        variant,
                        &mut values,
                        Some(&instance),
                        span,
                        Some(vec![Some(ty)]),
                    );
                    return match built {
                        Some((built, ty)) => {
                            *expr = built;
                            Some(ty)
                        }
                        None => None,
                    };
                }
                Some(ty) if variant == "Some" => {
                    *expr = restore(payload);
                    return Some(Type::Option { some: Box::new(ty) });
                }
                _ => {
                    *expr = restore(payload);
                    return None;
                }
            }
        };

        let instance = self.builtin_instance_type(generic, type_args);
        let mut values: Vec<Expr> = payload.into_iter().collect();
        let (built, ty) =
            self.construct(generic, variant, &mut values, Some(&instance), span, None)?;
        *expr = built;
        Some(ty)
    }

    /// Infer the type arguments of a generic function call from its argument
    /// types only (GN-3), rewrite the callee to the instance name and return
    /// the instance's concrete return type.
    fn instantiate_call(
        &mut self,
        name: &str,
        arg_types: &[Option<ast::Type>],
        callee: &mut ast::Expr,
    ) -> Option<ast::Type> {
        let (type_params, params, return_type) = {
            let def = &self.fns[name];
            (
                def.type_params.clone(),
                def.params.iter().map(|p| p.ty.clone()).collect::<Vec<_>>(),
                def.return_type.clone(),
            )
        };
        let mut bindings = Bindings::new();
        for (param, actual) in params.iter().zip(arg_types) {
            let Some(actual) = actual else { continue };
            if let Err((parameter, first, second)) =
                self.unify(param, actual, &type_params, &mut bindings)
            {
                self.error(
                    DiagnosticCode::TypeMismatch,
                    "hir.generic_type_mismatch",
                    &[
                        ("generic", name.to_string()),
                        ("parameter", parameter),
                        ("first", first),
                        ("second", second),
                    ],
                );
                return None;
            }
        }
        let mut args = Vec::new();
        for parameter in &type_params {
            match bindings.get(parameter) {
                Some(ty) => args.push(ty.clone()),
                None => {
                    self.error(
                        DiagnosticCode::GenericTypeNotInferred,
                        "hir.generic_type_not_inferred",
                        &[
                            ("generic", name.to_string()),
                            ("parameter", parameter.clone()),
                        ],
                    );
                    return None;
                }
            }
        }
        let instance = self.request_function(name, args);
        *callee = ast::Expr::Variable(instance);
        return_type.map(|t| self.resolve_with(&t, &bindings))
    }

    /// Build the instance-struct constructor call for `Enum::Variant(args)`.
    fn construct(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &mut Vec<ast::Expr>,
        expected: Option<&ast::Type>,
        span: Span,
        walked: Option<Vec<Option<ast::Type>>>,
    ) -> Option<(ast::Expr, ast::Type)> {
        let (type_params, variants) = {
            let def = &self.enums[enum_name];
            (def.type_params.clone(), def.variants.clone())
        };
        self.span = span;
        let Some(index) = variants.iter().position(|v| v.name == variant) else {
            self.error(
                DiagnosticCode::UnknownEnumVariant,
                "hir.generic_unknown_variant",
                &[
                    ("enum_name", enum_name.to_string()),
                    ("variant", variant.to_string()),
                ],
            );
            return None;
        };
        let payload = variants[index].payload.clone();
        if args.len() != usize::from(payload.is_some()) {
            self.error(
                DiagnosticCode::TypeMismatch,
                "hir.generic_variant_payload_arity",
                &[
                    ("enum_name", enum_name.to_string()),
                    ("variant", variant.to_string()),
                    ("expected", usize::from(payload.is_some()).to_string()),
                    ("found", args.len().to_string()),
                ],
            );
            return None;
        }
        let annotated = match expected {
            Some(ast::Type::Named(name)) => self
                .enum_instances
                .get(name)
                .filter(|info| info.generic == enum_name)
                .map(|info| info.args.clone()),
            _ => None,
        };
        // The annotation also types the payload, so `Some(None)` and
        // `Ok(Err(..))` resolve their inner constructors.
        let payload_expected = match (&payload, &annotated) {
            (Some(pattern), Some(type_args)) => {
                let bindings: Bindings = type_params
                    .iter()
                    .cloned()
                    .zip(type_args.iter().cloned())
                    .collect();
                Some(self.resolve_with(pattern, &bindings))
            }
            _ => None,
        };
        let arg_types: Vec<Option<ast::Type>> = match walked {
            Some(types) => types,
            None => args
                .iter_mut()
                .map(|a| self.walk_expr(a, payload_expected.as_ref()))
                .collect(),
        };
        self.span = span;
        let type_args = match annotated {
            Some(type_args) => type_args,
            None => {
                let mut bindings = Bindings::new();
                if let (Some(pattern), Some(Some(actual))) = (&payload, arg_types.first()) {
                    if let Err((parameter, first, second)) =
                        self.unify(pattern, actual, &type_params, &mut bindings)
                    {
                        self.error(
                            DiagnosticCode::TypeMismatch,
                            "hir.generic_type_mismatch",
                            &[
                                ("generic", enum_name.to_string()),
                                ("parameter", parameter),
                                ("first", first),
                                ("second", second),
                            ],
                        );
                        return None;
                    }
                }
                let mut resolved = Vec::new();
                for parameter in &type_params {
                    match bindings.get(parameter) {
                        Some(ty) => resolved.push(ty.clone()),
                        None => {
                            self.error(
                                DiagnosticCode::GenericTypeNotInferred,
                                "hir.generic_type_not_inferred",
                                &[
                                    ("generic", enum_name.to_string()),
                                    ("parameter", parameter.clone()),
                                ],
                            );
                            return None;
                        }
                    }
                }
                resolved
            }
        };
        let instance = self.request_enum(enum_name, &type_args)?;
        let payloads = self.enum_instances.get(&instance)?.payloads.clone();
        let mut call_args = vec![ast::Expr::Integer(index as i64)];
        let mut supplied = std::mem::take(args).into_iter();
        for (position, slot) in payloads.iter().enumerate() {
            let Some(ty) = slot else { continue };
            if position == index {
                call_args.extend(supplied.next());
            } else if let Some(default) = self.default_value(ty, 0) {
                call_args.push(default);
            } else {
                self.error(
                    DiagnosticCode::ParserUnsupportedFeature,
                    "hir.generic_payload_unsupported",
                    &[
                        ("enum_name", enum_name.to_string()),
                        ("variant", variants[position].name.clone()),
                    ],
                );
                return None;
            }
        }
        let arg_spans = vec![span; call_args.len()];
        Some((
            ast::Expr::Call {
                callee: Box::new(ast::Expr::Variable(instance.clone())),
                args: call_args,
                span,
                arg_spans,
            },
            ast::Type::Named(instance),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spanned<T>(node: T) -> Spanned<T> {
        Spanned {
            node,
            span: Span::unknown(),
        }
    }

    #[test]
    fn unary_negate_lowers_to_negate_not_unit() {
        // Regression: `-5` used to fall through to the `_` arm in lower_expr_ast
        // and become Unit (compiling to 0). It must lower to Unary(Negate, 5).
        let expr = ast::Expr::Unary {
            op: "-".to_string(),
            operand: Box::new(ast::Expr::Integer(5)),
        };
        match lower_expr_ast(expr) {
            ExprAst::Unary { op, expr } => {
                assert_eq!(op, UnaryOpAst::Negate);
                assert_eq!(*expr, ExprAst::Literal(LiteralAst::Integer(5)));
            }
            other => panic!("expected Unary(Negate), got {other:?}"),
        }
    }

    #[test]
    fn unary_logical_not_lowers_to_logical_not() {
        let expr = ast::Expr::Unary {
            op: "!".to_string(),
            operand: Box::new(ast::Expr::Boolean(true)),
        };
        match lower_expr_ast(expr) {
            ExprAst::Unary { op, .. } => assert_eq!(op, UnaryOpAst::LogicalNot),
            other => panic!("expected Unary(LogicalNot), got {other:?}"),
        }
    }

    #[test]
    fn lowers_function_params_let_and_return() {
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let mut ctx = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let module = ModuleAst {
            items: vec![spanned(ItemAst::Function(FunctionAst {
                name: "main".to_string(),
                params: vec![ParamAst {
                    name: "x".to_string(),
                    ty: TypeAst::Named("i64".to_string()),
                    mode: ast::ParamMode::Let,
                }],
                return_type: Some(TypeAst::Named("i64".to_string())),
                body: BlockAst {
                    statements: vec![
                        spanned(StmtAst::Let {
                            name: "y".to_string(),
                            ty: None,
                            value: Some(ExprAst::Variable("x".to_string())),
                            initializer_span: Span::unknown(),
                        }),
                        spanned(StmtAst::Return(Some(ExprAst::Variable("y".to_string())))),
                    ],
                },
                is_unsafe: false,
                is_public: false,
            }))],
        };

        let hir = ctx.lower_module(module).expect("lowering must succeed");
        let ids = types.primitive_ids();
        match &hir.items[0].node {
            HirItem::Function(function) => {
                assert_eq!(function.params[0].ty.id, ids.i64_);
                assert_eq!(function.body.statements.len(), 2);
                assert_eq!(function.safety, SafetyContext::Safe);
            }
            other => panic!("unexpected item: {other:?}"),
        }
    }

    #[test]
    fn reports_unknown_variable_with_bilingual_diagnostic() {
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let mut ctx = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let module = ModuleAst {
            items: vec![spanned(ItemAst::Function(FunctionAst {
                name: "main".to_string(),
                params: Vec::new(),
                return_type: Some(TypeAst::Unit),
                body: BlockAst {
                    statements: vec![spanned(StmtAst::Expr(ExprAst::Variable(
                        "missing".to_string(),
                    )))],
                },
                is_unsafe: false,
                is_public: false,
            }))],
        };

        let diagnostics = ctx
            .lower_module(module)
            .expect_err("unknown variable should fail");
        assert_eq!(diagnostics[0].code, DiagnosticCode::UnknownName);
        assert!(diagnostics[0].message_ms().contains("Ralat:"));
        assert!(diagnostics[0].message_en().contains("Error:"));
    }

    #[test]
    fn lowers_extern_function_to_callable() {
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let mut ctx = LoweringContext {
            symbols: &mut symbols,
            types: &mut types,
            diagnostics: Vec::new(),
            current_module: String::new(),
            current_return_enum: None,
        };
        let module = ModuleAst {
            items: vec![spanned(ItemAst::ExternBlock(ExternBlockAst {
                abi: crate::abi::CallingConvention::C,
                functions: vec![ExternFnAst {
                    name: "puts".to_string(),
                    params: vec![ParamAst {
                        name: "s".to_string(),
                        ty: TypeAst::Named("string".to_string()),
                        mode: ast::ParamMode::Let,
                    }],
                    return_type: TypeAst::Named("i32".to_string()),
                    is_variadic: false,
                }],
            }))],
        };
        let hir = ctx
            .lower_module(module)
            .expect("extern lowering should succeed");
        assert!(matches!(hir.items[0].node, HirItem::ExternFunction(_)));
    }

    fn callable_table() -> (SymbolTable, CallableId, TypeId) {
        let mut symbols = SymbolTable::default();
        let mut types = TypeRegistry::new();
        let callable = symbols.define_callable("probe");
        let i64_type = types.primitive(PrimitiveType::I64);
        symbols.set_callable_params(callable, Vec::new());
        symbols.set_callable_param_enums(callable, Vec::new());
        symbols.set_callable_return(callable, i64_type);
        symbols.set_callable_return_enum(callable, None);
        symbols.set_callable_policy(
            callable,
            HirCallableKind::Function,
            false,
            HirCallableValueUse::Value,
        );
        (symbols, callable, i64_type)
    }

    #[test]
    fn callable_metadata_missing_parameter_types_fails_closed() {
        let symbols = SymbolTable {
            callables: HashMap::from([("probe".to_string(), CallableId(0))]),
            ..SymbolTable::default()
        };
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("missing parameter types must fail");
        assert!(error.contains("parameter types"));
    }

    #[test]
    fn callable_metadata_missing_parameter_enum_annotations_fails_closed() {
        let (mut symbols, callable, _) = callable_table();
        symbols.callable_param_enums.remove(&callable);
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("missing parameter enum annotations must fail");
        assert!(error.contains("parameter enum annotations"));
    }

    #[test]
    fn callable_metadata_missing_return_type_fails_closed() {
        let (mut symbols, callable, _) = callable_table();
        symbols.callable_returns.remove(&callable);
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("missing return type must fail");
        assert!(error.contains("return type"));
    }

    #[test]
    fn callable_metadata_missing_return_enum_annotation_fails_closed() {
        let (mut symbols, callable, _) = callable_table();
        symbols.callable_return_enums.remove(&callable);
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("missing return enum annotation must fail");
        assert!(error.contains("return enum annotation"));
    }

    #[test]
    fn callable_metadata_missing_policy_fails_closed() {
        let (mut symbols, callable, _) = callable_table();
        symbols.callable_policies.remove(&callable);
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("missing callable policy must fail");
        assert!(error.contains("callable policy"));
    }

    #[test]
    fn callable_metadata_parameter_annotation_mismatch_fails_closed() {
        let (mut symbols, callable, i64_type) = callable_table();
        symbols.set_callable_params(callable, vec![i64_type]);
        symbols.set_callable_param_enums(callable, Vec::new());
        let error = symbols
            .callable_signatures_snapshot()
            .expect_err("parameter metadata mismatch must fail");
        assert!(error.contains("1 parameter types but 0 enum annotations"));
    }
}
