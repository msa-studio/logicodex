//! AST and HIR data model: node types only. No lowering or validation logic. New language nodes are added here first, then handled in lowering and semantic_gate.
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct ModuleAst {
    pub items: Vec<Spanned<ItemAst>>,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ItemAst {
    Function(FunctionAst),
    Struct(StructDeclAst),
    Enum(EnumDeclAst),
    ExternBlock(ExternBlockAst),
    Const(ConstDeclAst),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstDeclAst {
    pub name: String,
    pub ty: TypeAst,
    pub value: ExprAst,
    pub is_public: bool,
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
#[non_exhaustive]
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
    CompoundAssign {
        target: ExprAst,
        op: BinaryOpAst,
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
        condition_span: Span,
        body: BlockAst,
    },
    Loop {
        body: BlockAst,
    },
    For {
        variable: String,
        start: ExprAst,
        end: ExprAst,
        inclusive: bool,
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
    /// A `match` as written: `semantic_gate` checks it, then turns it into
    /// branches. Nothing about its meaning is decided on the way here.
    Match {
        /// What must run first, in source order: hidden locals for the value
        /// and for each computed index of the matched place.
        holds: Vec<(String, ExprAst)>,
        /// The matched place, after `holds`.
        value: ExprAst,
        /// Whether a match with no tested arm still runs its value.
        runs_value: bool,
        arms: Vec<MatchArmAst>,
    },
}

/// One `match` arm: pattern, body and the position of the arm.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArmAst {
    pub pattern: MatchPatternAst,
    pub body: BlockAst,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchPatternAst {
    Wildcard,
    Literal(ExprAst),
    /// `Enum::Variant(bindings)`; a bare variant name has no `enum_name`.
    Variant {
        enum_name: String,
        variant: String,
        bindings: Vec<String>,
    },
}

/// What a typed `?` does: see `ast::Expr::TryTyped`.
#[derive(Debug, Clone, PartialEq)]
pub struct TryPlanAst {
    pub hold: String,
    pub test: ExprAst,
    pub failure: Option<ExprAst>,
    pub payload: ExprAst,
}

/// What a typed `?` does, in HIR: the operand is stored in the hidden local
/// `hold`, `test` is true on success, `failure` is returned from the function
/// otherwise, and `payload` is the value of the expression.
#[derive(Debug, Clone, PartialEq)]
pub struct HirTryPlan {
    pub hold: LocalId,
    pub test: Box<HirExpr>,
    pub failure: Option<Box<HirExpr>>,
    pub payload: Box<HirExpr>,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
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
    /// P0-5: the part `base[start..<end]` or `base[start..=end]`.
    Part {
        base: Box<ExprAst>,
        start: Box<ExprAst>,
        end: Box<ExprAst>,
        inclusive: bool,
    },
    /// Collections Foundation Stage 0: fixed array literal, e.g. [1, 2, 3].
    ArrayLiteral {
        elements: Vec<ExprAst>,
        element_spans: Vec<Span>,
    },
    ArrayFill {
        value: Box<ExprAst>,
        len: Box<ExprAst>,
        span: Span,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
    },
    /// Semantic Result constructor. Only rejected programs keep this form, but the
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
    /// Postfix `?`. `plan` is present when the monomorphizer could build it;
    /// `operand` and `returned` are the source types of the value and function.
    Try {
        value: Box<ExprAst>,
        plan: Option<Box<TryPlanAst>>,
        operand: Option<String>,
        returned: Option<String>,
        span: Span,
    },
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
#[non_exhaustive]
pub enum TypeAst {
    Named(String),
    Pointer(Box<TypeAst>),
    Array {
        element: Box<TypeAst>,
        len: usize,
    },
    /// P0-5: the parameter-only view `[]T`.
    Slice {
        element: Box<TypeAst>,
    },
    /// P0-5: the parameter-only view `STR[]`.
    TextView,
    /// `Channel<From, To, I64>`; the names of both ends are not kept.
    Channel,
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
    ArrayNamed {
        element: Box<TypeAst>,
        module: Option<String>,
        name: String,
    },
    /// Function reference type (P0-6): modes, parameter types and return type.
    FunctionRef {
        params: Vec<(ast::ParamMode, TypeAst)>,
        return_type: Option<Box<TypeAst>>,
    },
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
pub(super) const TEST_CALLABLE_PREFIX: &str = "__ldx_test_";

#[derive(Debug, Clone, PartialEq)]
pub enum HirItem {
    Function(HirFunction),
    Const(HirConst),
    Struct(HirStructDecl),
    Enum(HirEnumDecl),
    ExternFunction(HirExternFunction),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirConst {
    pub symbol: SymbolId,
    pub name: String,
    pub ty: TypeRef,
    pub value: HirExpr,
    pub is_public: bool,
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
    /// The body of a lowered `for`: its first `let` is the read-only loop
    /// variable, and there is no `else` path.
    LoweredForBody,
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
    /// A `match` kept whole until `semantic_gate` has checked it. Once the
    /// gate has accepted the module, the branches are built from its arms;
    /// codegen never sees this node.
    Match {
        /// Hidden locals that hold what must run first, in source order.
        holds: Vec<Spanned<HirStmt>>,
        /// The matched place, after `holds`.
        value: HirExpr,
        value_span: Span,
        scrutinee: HirMatchScrutinee,
        /// Whether a match with no tested arm still runs its value.
        runs_value: bool,
        arms: Vec<HirMatchArm>,
    },
}

/// What the front end knows of the matched value that its HIR type does not
/// say: an enum without values is a plain `I64` in HIR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HirMatchScrutinee {
    /// A value of this enum without values.
    PlainEnum(String),
    /// Known to be anything else.
    Other,
    /// Not known: `semantic_gate` judges no arm against it.
    Unknown,
    /// Another rule already rejects the value: no arm is judged.
    Rejected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirMatchArm {
    pub pattern: HirMatchPattern,
    /// Whether the arm is taken: `value == pattern`. `None` for `_`.
    pub test: Option<HirExpr>,
    pub body: HirBlock,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HirMatchPattern {
    Wildcard,
    Literal(HirExpr),
    Variant {
        /// Empty for a bare variant name.
        enum_name: String,
        variant: String,
        bindings: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TypeRef,
    pub span: Span,
}

impl HirExpr {
    /// The value of an integer literal or a negated integer literal (`OD-LEX-BC-02` S-4).
    pub(crate) fn integer_literal(&self) -> Option<i128> {
        let plain = |expr: &HirExpr| match &expr.kind {
            HirExprKind::Literal(LiteralAst::Integer(value)) => Some(i128::from(*value)),
            HirExprKind::Literal(LiteralAst::TypedInteger { value, .. }) => Some(*value),
            _ => None,
        };
        match &self.kind {
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => plain(expr).map(|value| -value),
            _ => plain(self),
        }
    }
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
    /// A function used as a value (P0-6). Its type is the function's signature.
    FunctionRef {
        callable: CallableId,
    },
    /// A call through a value of function-reference type; the callee runs once
    /// before the arguments.
    CallRef {
        /// The local, or the array of references, as written; diagnostics only.
        name: Option<String>,
        callee: Box<HirExpr>,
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
    /// P0-5: the part `base[start..<end]`, or `base[start..=end]` with
    /// `inclusive`, typed as a read view. `root` is the name of the variable it
    /// starts from.
    Part {
        base: Box<HirExpr>,
        start: Box<HirExpr>,
        end: Box<HirExpr>,
        inclusive: bool,
        root: String,
    },
    /// Collections Foundation Stage 0: fixed array literal.
    ArrayLiteral {
        elements: Vec<HirExpr>,
    },
    /// `[value; N]`; `N` is the length of the array type.
    ArrayFill {
        value: Box<HirExpr>,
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
    /// Postfix `?` (P0-3): the success value of `value`, or an immediate return
    /// from the function. `plan` is absent when `value` is not an instance of
    /// `Option` or `Result` in a function that returns one: `semantic_gate`
    /// rejects such a node, and codegen never sees it.
    Try {
        value: Box<HirExpr>,
        plan: Option<HirTryPlan>,
        /// The source types of the value and of the function, when the
        /// monomorphizer knew them; for diagnostics only.
        operand: Option<String>,
        returned: Option<String>,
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

/// The function-reference mode of a parameter mode.
pub(crate) fn pass_mode(mode: ast::ParamMode) -> crate::types::PassMode {
    match mode {
        ast::ParamMode::Let => crate::types::PassMode::Let,
        ast::ParamMode::Inout => crate::types::PassMode::Inout,
        ast::ParamMode::Sink => crate::types::PassMode::Sink,
    }
}

/// The parameter mode of a function-reference mode.
pub(crate) fn param_mode(mode: crate::types::PassMode) -> ast::ParamMode {
    match mode {
        crate::types::PassMode::Let => ast::ParamMode::Let,
        crate::types::PassMode::Inout => ast::ParamMode::Inout,
        crate::types::PassMode::Sink => ast::ParamMode::Sink,
    }
}
