// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
use crate::span::Span;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

impl Program {
    pub fn new(statements: Vec<Stmt>) -> Self {
        Self { statements }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GenericParamKind {
    Type,
    /// `const N: I64`.
    ConstI64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericParam {
    pub name: String,
    pub kind: GenericParamKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stmt {
    Use {
        module: String,
        span: Span,
    },
    HardwareDecl {
        name: String,
        ty: Type,
        address: Expr,
        span: Span,
    },
    HardwareZone {
        body: Vec<Stmt>,
        span: Span,
    },
    Function {
        name: String,
        params: Vec<Param>,
        return_type: Option<Type>,
        body: Vec<Stmt>,
        /// Source span of the complete function declaration.
        span: Span,
        is_public: bool,
    },
    /// PR-23 TF-1: `test function name() -> I64 begin ... end`. The signature is
    /// fixed by the grammar, so only the name, body and span are carried.
    TestFunction {
        name: String,
        body: Vec<Stmt>,
        /// Source span of the complete test declaration.
        span: Span,
    },
    Let {
        name: String,
        declared_type: Option<Type>,
        value: Expr,
        /// Source span of the complete `let` statement.
        span: Span,
        /// Source span of the initializer expression.
        initializer_span: Span,
    },
    Const {
        name: String,
        ty: Type,
        value: Expr,
        is_public: bool,
        span: Span,
    },
    Print {
        value: Expr,
        /// Source span of the complete print statement (keyword to terminator).
        span: Span,
    },
    Return {
        value: Expr,
        /// Source span of the complete `return` statement.
        span: Span,
    },
    ExprStmt {
        value: Expr,
        span: Span,
    },
    If {
        condition: Expr,
        /// Source span of the condition expression (`Span::unknown()` when the
        /// statement is synthesized rather than parsed).
        condition_span: Span,
        then_branch: Vec<Stmt>,
        else_branch: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Loop {
        body: Vec<Stmt>,
        span: Span,
    },
    /// For loop: `for variable in iterable { body }`
    For {
        variable: String,
        iterable: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    /// Block statement: `{ statements }`
    Block {
        body: Vec<Stmt>,
        span: Span,
    },
    StructDecl {
        name: String,
        fields: Vec<Param>,
        /// Source span of the complete declaration.
        span: Span,
        is_public: bool,
    },
    EnumDecl {
        name: String,
        variants: Vec<GenericVariant>,
        is_public: bool,
        span: Span,
    },
    /// Stage B GN-1/GN-2: `function name<T, ...>(...)`. Expanded into concrete
    /// `Function` items by HIR monomorphization; never reaches lowering as-is.
    GenericFunction {
        name: String,
        type_params: Vec<GenericParam>,
        params: Vec<Param>,
        return_type: Option<Type>,
        body: Vec<Stmt>,
        /// Source span of the complete function declaration.
        span: Span,
        is_public: bool,
    },
    /// Card 4: `struct name<T, ...>`. Expanded into concrete `StructDecl`
    /// items by HIR monomorphization; never reaches lowering as-is.
    GenericStructDecl {
        name: String,
        params: Vec<GenericParam>,
        fields: Vec<Param>,
        span: Span,
        is_public: bool,
    },
    /// Stage B GN-1/GN-2: `enum name<T, ...> begin Variant(T); Other; end`.
    GenericEnumDecl {
        name: String,
        type_params: Vec<GenericParam>,
        variants: Vec<GenericVariant>,
        /// Source span of the `enum` keyword and name.
        span: Span,
        is_public: bool,
    },
    UnsafeBlock {
        body: Vec<Stmt>,
        span: Span,
    },
    ExternBlock {
        abi: String,
        functions: Vec<ExternFnDecl>,
        /// Source span of the complete declaration.
        span: Span,
    },
    /// Ketuk 2: Pattern matching on Result<T, E>.
    /// Syntax: `match expr { Ok(v) => body, Err(e) => body }`
    Match {
        value: Expr,
        arms: Vec<MatchArm>,
        span: Span,
    },
    /// Actor declaration — concurrency unit (1 OS Thread).
    /// Syntax: `actor SensorSuhu { let pintu: Pintu<...> = ...; ... }`
    Actor {
        name: String,
        /// Captured parameters (B.1b): explicit handles the actor receives, e.g.
        /// a channel. Empty for a niladic actor (uses the old spawn ABI).
        params: Vec<Param>,
        body: Vec<Stmt>,
        /// Source span of the complete actor declaration.
        span: Span,
    },
    /// Variable assignment: target = value (target can be any Expr)
    Assign {
        target: Expr,
        value: Expr,
        /// Source span of the complete assignment statement.
        span: Span,
        /// Source spans of the target and value expressions.
        target_span: Span,
        value_span: Span,
    },
    /// Compound assignment: target op= value
    CompoundAssign {
        target: Expr,
        op: BinaryOp,
        value: Expr,
        span: Span,
        target_span: Span,
        value_span: Span,
    },
    /// Buffer index assignment: buf[index] = value
    IndexAssign {
        target: String,
        index: Expr,
        value: Expr,
        span: Span,
    },
    /// Service manifest — deterministic network reactor.
    /// Syntax: `service WebServer { port: 443, requires: Net.Admin, handler: WebHandler, policy: Block }`
    Service {
        name: String,
        port: u16,
        requires: Option<String>,
        handler: String,
        policy: String,
        span: Span,
    },
}

/// One variant of an enum; a variant may carry multiple payload types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericVariant {
    pub name: String,
    pub payload: Vec<Type>,
    pub span: Span,
}

/// Match arm: pattern => body
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchArm {
    pub pattern: MatchPattern,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// Match pattern
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MatchPattern {
    /// Matches Ok variant: Ok(name)
    Ok { binding: String },
    /// Matches Err variant: Err(name)
    Err { binding: String },
    /// Matches Some variant: Some(name)
    Some { binding: String },
    /// Matches None variant: None
    None,
    /// Wildcard: _
    Wildcard,
    /// Literal pattern: 5, "hello"
    Literal(Expr),
    /// Identifier pattern: x
    Identifier(String),
    /// Tuple pattern: (a, b, c)
    Tuple(Vec<MatchPattern>),
    /// Generic enum variant pattern: `Enum::Variant` or `Enum::Variant(name)`.
    Variant {
        enum_name: String,
        variant: String,
        bindings: Vec<String>,
    },
    /// `module.Enum::Variant` or `module.Enum::Variant(name)`.
    QualifiedVariant {
        module: String,
        enum_name: String,
        variant: String,
        bindings: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternFnDecl {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<Type>,
}

/// Parameter passing mode (M13 D7). A mode is a parameter convention, not a
/// value type; it is part of a function-reference type (P0-6) only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ParamMode {
    /// Read-only, non-movable (default).
    #[default]
    Let,
    /// Exclusive mutable access to the caller's whole local.
    Inout,
    /// Ownership passes to the callee.
    Sink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub mode: ParamMode,
    pub span: Span,
}

/// What a typed `?` does: the operand is held in the hidden local `hold`,
/// `test` is true on success, `failure` is what the function returns
/// otherwise (when it can), and `payload` is the success value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TryPlan {
    pub hold: String,
    pub test: Expr,
    /// Absent when the function does not return the same `Option` or `Result`.
    pub failure: Option<Expr>,
    pub payload: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Expr {
    Integer(i64),
    /// Integer literal with a type suffix (`10i32`); `ty` is the suffix type and
    /// `value` keeps a leading `-` folded in so `-128i8` is representable.
    TypedInteger {
        value: i128,
        ty: Type,
    },
    /// Decimal literal; `bits` is the IEEE-754 pattern of the correctly rounded
    /// value (binary32 in the low 32 bits for `F32`). A leading `-` is folded in
    /// so `-0.0` keeps its sign. `semantic_gate` rejects non-finite results.
    Float {
        bits: u64,
        ty: Type,
    },
    /// Explicit numeric cast: `expr as Type`.
    Cast {
        expr: Box<Expr>,
        target: Type,
    },
    /// Unary operation: op expr
    Unary {
        op: String,
        operand: Box<Expr>,
    },
    Boolean(bool),
    StringLiteral(String),
    Variable(String),
    AddressOfLiteral(i64),
    /// Function or struct constructor call: `Name(arg1, arg2, ...)`
    /// Used for both regular function calls (e.g., `InitWindow(800, 600, "Hi")`)
    /// and struct constructors (e.g., `Color(255, 0, 0, 255)`).
    Call {
        callee: Box<Expr>, // usually Expr::Variable(name)
        args: Vec<Expr>,
        span: Span,
        arg_spans: Vec<Span>,
    },
    /// Module-qualified call: `module.function(args)`.
    /// A dedicated node, not a field access followed by a call: the call carries
    /// which module it targets, so resolution never has to infer it from
    /// structure. This is the truth-travels-with-the-node principle the module
    /// system depends on to avoid name-resolution aliasing.
    QualifiedCall {
        module: String,
        function: String,
        args: Vec<Expr>,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    /// Ketuk 1: Buffer/Slice indexing — buf[index]
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// Collections Foundation Stage 0: fixed array literal — [a, b, c]
    ArrayLiteral {
        elements: Vec<Expr>,
        /// Source span for each element, parallel to `elements`.
        element_spans: Vec<Span>,
    },
    /// `[value; len]`: `value` runs once and fills every slot.
    ArrayFill {
        value: Box<Expr>,
        len: Box<Expr>,
        /// The whole `[value; len]`.
        span: Span,
    },
    /// Ketuk 2: Result construction — Ok(value)
    Ok {
        value: Box<Expr>,
    },
    /// Ketuk 2: Result construction — Err(error)
    Err {
        value: Box<Expr>,
    },
    /// Foundation Option construction — Some(value)
    Some {
        value: Box<Expr>,
    },
    /// Foundation Option construction — None
    None,
    /// Postfix `?` (P0-3): the success value of a `Result` or `Option`, or an
    /// immediate return of its failure. `span` runs from the operand to the `?`.
    Try {
        value: Box<Expr>,
        span: Span,
    },
    /// A `?` the monomorphizer has seen the types of. `operand` and
    /// `returned` are the types of the value and of the function as written,
    /// when known. `plan` is present only for an instance of `Option` or
    /// `Result` in a function that returns the same one with the same error
    /// type; `semantic_gate` judges every other `?`.
    TryTyped {
        value: Box<Expr>,
        plan: Option<Box<TryPlan>>,
        operand: Option<String>,
        returned: Option<String>,
        span: Span,
    },
    /// Ketuk 3: File Handle ABI — Method call on opaque type.
    /// Syntax: h.read(1024), h.close(), h.seek(0, Start)
    MethodCall {
        object: String,
        method: String,
        args: Vec<Expr>,
    },
    /// Field access: net.admin
    FieldAccess {
        base: Box<Expr>,
        field: String,
    },
    /// Enum variant reference: `Warna::Merah`.
    EnumVariant {
        enum_name: String,
        variant: String,
    },
    /// Generic enum variant construction: `Maybe::Just(value)`. Rewritten to a
    /// concrete instance constructor by HIR monomorphization.
    EnumConstruct {
        enum_name: String,
        variant: String,
        args: Vec<Expr>,
        span: Span,
    },
    /// Spawn a Kotak (create OS thread).
    /// Syntax: `lahirkan SensorSuhu()`
    /// Create a channel: `Channel::baru(capacity)`. Capacity is an expression
    /// (typically an integer literal). Lowered to logicodex_channel_create at
    /// codegen; the handle is stored in the bound variable's slot (ABI-1,
    /// by-handle — codegen owns the name->handle mapping, runtime stays nameless).
    ChannelCreate {
        capacity: Box<Expr>,
    },
    Spawn {
        actor_name: String,
        args: Vec<Expr>,
    },
    /// Send value through Channel.
    /// Syntax: `channel_data.send(Ok(DataSuhu{ nilai: 25.5 }))`
    Send {
        channel_name: String,
        value: Box<Expr>,
    },
    /// Receive value from Channel.
    /// Syntax: `channel_data.recv()`
    Recv {
        channel_name: String,
    },
    /// Wait for Actor to finish.
    /// Syntax: `join SensorSuhu`
    Join {
        actor_name: String,
    },
    // Backpressure + Scheduler
    /// TrySend — non-blocking send, returns Result<bool, IoError>.
    /// Syntax: `channel.try_send(value)`
    TrySend {
        channel_name: String,
        value: Box<Expr>,
    },
    /// TryRecv — non-blocking recv, returns Option<T>.
    /// Syntax: `channel.try_recv()`
    TryRecv {
        channel_name: String,
    },
    /// Yield — yield control to the scheduler.
    /// Syntax: `yield()`
    Yield,
    /// Sleep — sleep for N milliseconds.
    /// Syntax: `sleep(1000)`
    Sleep {
        duration_ms: Box<Expr>,
    },
    /// TimeoutRecv — recv with timeout, returns Result<T, TimeoutError>.
    /// Syntax: `channel.timeout_recv(5000)`
    TimeoutRecv {
        channel_name: String,
        timeout_ms: Box<Expr>,
    },
    Grouped(Box<Expr>),
    /// `start..<end` or, with `inclusive`, `start..=end`: the iterable of
    /// `Stmt::For`, or the index of a part `a[x..<y]`.
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    /// `module.Enum::Variant`, with or without arguments.
    QualifiedEnumConstruct {
        module: String,
        enum_name: String,
        variant: String,
        args: Vec<Expr>,
        span: Span,
    },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
    Equal,
    NotEqual,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Type {
    I32,
    I64,
    U16,
    U32,
    I8,
    I16,
    U8,
    U64,
    F32,
    F64,
    Bool,
    Pointer(Box<Type>),
    String,
    /// User-defined named type (struct/enum), resolved during lowering.
    Named(String),
    /// Generic type application `Name<A, B>`; replaced by the concrete
    /// instance name during HIR monomorphization.
    Generic {
        name: String,
        args: Vec<Type>,
    },
    // ─── Ketuk 1: Core Memory Model ───
    Slice {
        element: Box<Type>,
    },
    Array {
        element: Box<Type>,
        len: usize,
    },
    /// M13 D8: owned fixed-capacity text, `STR[N]`. `capacity` is the literal
    /// `N`; the gate rejects values outside `1..=4096` (0 also encodes a
    /// non-literal capacity).
    OwnedText {
        capacity: u32,
    },
    Buffer {
        element: Box<Type>,
    },
    /// Ketuk 2: Result type for IO operations — Ok(T) or Err(E).
    /// Syntax: Result<T, E>
    Result {
        ok: Box<Type>,
        err: Box<Type>,
    },
    /// Foundation Option type — Some(T) or None.
    /// Syntax: Option<T>
    Option {
        some: Box<Type>,
    },
    /// Ketuk 3: File Handle ABI — Opaque type (internal structure hidden).
    /// Syntax: FileHandle, FileMode
    Opaque {
        name: String,
    },
    // ─── Threading Foundation — Kotak & Pintu ───
    /// Channel<T, U> — SPSC channel with type-level capability.
    /// Syntax: Channel<SensorSuhu, KotakEnjin, DataSuhu>
    Channel {
        from: String,
        to: String,
        message_type: String,
    },
    /// Type of another module: `module.Name`. `module` is the full dotted path;
    /// identity is the defining module plus the name, never the written text.
    Qualified {
        module: String,
        name: String,
    },
    /// Generic type application of another module: `module.Name<A>`.
    QualifiedGeneric {
        module: String,
        name: String,
        args: Vec<Type>,
    },
    /// Fixed array whose length is a constant name, optionally qualified by a
    /// directly imported module: `[T; N]` or `[T; module.N]`.
    ArrayNamed {
        element: Box<Type>,
        module: Option<String>,
        name: String,
    },
    /// Function reference `FN(UBAH T, U) -> R` (P0-6): parameter modes, types and
    /// return type are all part of the type.
    FunctionRef {
        params: Vec<(ParamMode, Type)>,
        return_type: Option<Box<Type>>,
    },
    /// `[T; N]` where `N` is an integer parameter. An instance has `Array`.
    ArrayParam {
        element: Box<Type>,
        param: String,
    },
    /// `STR[N]` where `N` is an integer parameter. An instance has `OwnedText`.
    OwnedTextParam {
        param: String,
    },
    /// An integer as a type argument, such as the `4` of `FixedVec<I64, 4>`.
    ConstArg {
        value: i64,
    },
    /// P0-5: the parameter-only read view `STR[]`.
    TextView,
}

impl Type {
    pub fn is_pointer(&self) -> bool {
        matches!(self, Type::Pointer(_))
    }

    /// Ketuk 1: Check if this type is a slice ([]T).
    pub fn is_slice(&self) -> bool {
        matches!(self, Type::Slice { .. })
    }

    /// Ketuk 1: Check if this type is a buffer (Buffer<T>).
    pub fn is_buffer(&self) -> bool {
        matches!(self, Type::Buffer { .. })
    }

    /// Ketuk 1: Check if this is a contiguous memory type (slice or buffer).
    pub fn is_contiguous(&self) -> bool {
        matches!(
            self,
            Type::Slice { .. } | Type::Array { .. } | Type::ArrayNamed { .. } | Type::Buffer { .. }
        )
    }

    /// Ketuk 1: Get the element type if this is a slice or buffer.
    pub fn element_type(&self) -> Option<&Type> {
        match self {
            Type::Slice { element }
            | Type::Array { element, .. }
            | Type::ArrayNamed { element, .. }
            | Type::Buffer { element } => Some(element),
            _ => None,
        }
    }

    /// Ketuk 2: Check if this is a Result type.
    pub fn is_result(&self) -> bool {
        matches!(self, Type::Result { .. })
    }

    /// Check if this is an Option type.
    pub fn is_option(&self) -> bool {
        matches!(self, Type::Option { .. })
    }

    /// Ketuk 2: Get the Ok type from a Result.
    pub fn ok_type(&self) -> Option<&Type> {
        match self {
            Type::Result { ok, .. } => Some(ok),
            _ => None,
        }
    }

    /// Ketuk 2: Get the Err type from a Result.
    pub fn err_type(&self) -> Option<&Type> {
        match self {
            Type::Result { err, .. } => Some(err),
            _ => None,
        }
    }

    /// Ketuk 3: Check if this is an opaque type.
    pub fn is_opaque(&self) -> bool {
        matches!(self, Type::Opaque { .. })
    }

    /// Ketuk 3: Get the name of an opaque type.
    pub fn opaque_name(&self) -> Option<&str> {
        match self {
            Type::Opaque { name } => Some(name),
            _ => None,
        }
    }

    /// Check if this is a Pintu type.
    pub fn is_channel(&self) -> bool {
        matches!(self, Type::Channel { .. })
    }

    /// Get Pintu capability (from, to, message_type).
    pub fn channel_capability(&self) -> Option<(&str, &str, &str)> {
        match self {
            Type::Channel {
                from,
                to,
                message_type,
            } => Some((from, to, message_type)),
            _ => None,
        }
    }
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            BinaryOp::Modulo => "%",
            BinaryOp::Greater => ">",
            BinaryOp::GreaterEqual => ">=",
            BinaryOp::Less => "<",
            BinaryOp::LessEqual => "<=",
            BinaryOp::Equal => "==",
            BinaryOp::NotEqual => "!=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "xor",
            BinaryOp::ShiftLeft => "<<",
            BinaryOp::ShiftRight => ">>",
        };
        write!(f, "{text}")
    }
}

fn write_application(f: &mut fmt::Formatter<'_>, name: &str, args: &[Type]) -> fmt::Result {
    write!(f, "{name}<")?;
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            write!(f, ",")?;
        }
        write!(f, "{arg}")?;
    }
    write!(f, ">")
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::I32 => write!(f, "I32"),
            Type::I64 => write!(f, "I64"),
            Type::U16 => write!(f, "U16"),
            Type::U32 => write!(f, "U32"),
            Type::I8 => write!(f, "I8"),
            Type::I16 => write!(f, "I16"),
            Type::U8 => write!(f, "U8"),
            Type::U64 => write!(f, "U64"),
            Type::F32 => write!(f, "F32"),
            Type::F64 => write!(f, "F64"),
            Type::Bool => write!(f, "Bool"),
            Type::Pointer(inner) => write!(f, "PTR<{inner}>"),
            Type::String => write!(f, "String"),
            Type::Slice { element } => write!(f, "[]{element}"),
            Type::Array { element, len } => write!(f, "[{element}; {len}]"),
            Type::ArrayNamed {
                element,
                module,
                name,
            } => {
                if let Some(module) = module {
                    write!(f, "[{element}; {module}.{name}]")
                } else {
                    write!(f, "[{element}; {name}]")
                }
            }
            Type::OwnedText { capacity } => write!(f, "STR[{capacity}]"),
            Type::ArrayParam { element, param } => write!(f, "[{element}; {param}]"),
            Type::OwnedTextParam { param } => write!(f, "STR[{param}]"),
            Type::TextView => write!(f, "STR[]"),
            Type::ConstArg { value } => write!(f, "{value}"),
            Type::Buffer { element } => write!(f, "Buffer<{element}>"),
            Type::Result { ok, err } => write!(f, "Result<{ok}, {err}>"),
            Type::Option { some } => write!(f, "Option<{some}>"),
            Type::Opaque { name } => write!(f, "{name}"),
            Type::Named(name) => write!(f, "{name}"),
            Type::Qualified { module, name } => write!(f, "{module}.{name}"),
            Type::Generic { name, args } => write_application(f, name, args),
            Type::QualifiedGeneric { module, name, args } => {
                write!(f, "{module}.")?;
                write_application(f, name, args)
            }
            Type::Channel {
                from,
                to,
                message_type,
            } => {
                write!(f, "Channel<{from}, {to}, {message_type}>")
            }
            Type::FunctionRef {
                params,
                return_type,
            } => {
                write!(f, "FN(")?;
                for (index, (mode, ty)) in params.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    match mode {
                        ParamMode::Let => {}
                        ParamMode::Inout => write!(f, "INOUT ")?,
                        ParamMode::Sink => write!(f, "SINK ")?,
                    }
                    write!(f, "{ty}")?;
                }
                write!(f, ")")?;
                if let Some(return_type) = return_type {
                    write!(f, " -> {return_type}")?;
                }
                Ok(())
            }
        }
    }
}
