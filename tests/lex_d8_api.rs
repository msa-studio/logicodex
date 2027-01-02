//! LEX-D8 (RFC LEX-BC section 6.1): the one breaking AST/HIR API change.

use logicodex::ast::{
    BinaryOp, Expr, GenericParamKind, GenericVariant, MatchArm, MatchPattern, Param, ParamMode,
    Program, Stmt, Type,
};
use logicodex::lexer::{Lexer, Lexicon};
use logicodex::parser::Parser;
use logicodex::span::{FileId, Span};

fn parse(source: &str) -> Program {
    let lexicon = Lexicon::embedded().expect("lexicon");
    let tokens = Lexer::new(source, &lexicon).tokenize().expect("tokenize");
    Parser::new(tokens).parse().expect("parse")
}

fn at(start_line: u32, start_col: u32, end_line: u32, end_col: u32) -> Span {
    Span::new(FileId(0), start_line, start_col, end_line, end_col)
}

fn main_body(source: &str) -> Vec<Stmt> {
    match parse(source).statements.pop() {
        Some(Stmt::Function { body, .. }) => body,
        other => panic!("expected a function, got {other:?}"),
    }
}

#[test]
fn declarations_carry_visibility_variants_and_spans() {
    let program = parse(concat!(
        "enum E begin\n    A;\n    B;\nend\n",
        "enum G<T> begin\n    Some_(T);\n    Empty;\nend\n",
        "struct S begin\n    x: I64;\nend\n",
        "function f<T>(a: T) -> T begin return a; end\n",
    ));
    let [plain, generic, strukt, function] = &program.statements[..] else {
        panic!("four items expected: {program:?}");
    };
    let variant = |name: &str, payload: Vec<Type>, span| GenericVariant {
        name: name.to_string(),
        payload,
        span,
    };
    assert_eq!(
        plain,
        &Stmt::EnumDecl {
            name: "E".into(),
            variants: vec![
                variant("A", vec![], at(2, 5, 2, 6)),
                variant("B", vec![], at(3, 5, 3, 6)),
            ],
            is_public: false,
            span: at(1, 1, 4, 4),
        }
    );
    let Stmt::GenericEnumDecl {
        variants,
        is_public: false,
        ..
    } = generic
    else {
        panic!("generic enum: {generic:?}");
    };
    assert_eq!(
        variants,
        &vec![
            variant("Some_", vec![Type::Named("T".into())], at(6, 5, 6, 13)),
            variant("Empty", vec![], at(7, 5, 7, 10)),
        ]
    );
    let Stmt::StructDecl {
        fields,
        is_public: false,
        ..
    } = strukt
    else {
        panic!("struct: {strukt:?}");
    };
    assert_eq!(fields[0].span, at(10, 5, 10, 11));
    let Stmt::GenericFunction {
        params,
        type_params,
        is_public: false,
        ..
    } = function
    else {
        panic!("generic function: {function:?}");
    };
    assert_eq!(
        type_params,
        &vec![logicodex::ast::GenericParam {
            name: "T".into(),
            kind: GenericParamKind::Type,
            span: at(12, 12, 12, 13),
        }]
    );
    assert_eq!(params[0].span, at(12, 15, 12, 19));
}

#[test]
fn an_array_fill_span_covers_the_whole_expression() {
    let body = main_body("function main() begin\n  let a: [I64; 2] = [0; 2];\nend\n");
    let Stmt::Let {
        value: Expr::ArrayFill { span, .. },
        ..
    } = &body[0]
    else {
        panic!("expected an array fill, got {:?}", body[0]);
    };
    assert_eq!(*span, at(2, 21, 2, 27));
}

#[test]
fn parameter_spans_cover_extern_actor_and_mode_parameters() {
    let program = parse(concat!(
        "extern \"C\" fn f(a: I64) -> I64;\n",
        "ACTOR w(n: I64) MULA\nTAMAT\n",
        "function g(INOUT b: I64) -> I64 begin return b; end\n",
    ));
    let [Stmt::ExternBlock { functions, .. }, Stmt::Actor { params: actor, .. }, Stmt::Function { params, .. }] =
        &program.statements[..]
    else {
        panic!("{program:?}");
    };
    assert_eq!(functions[0].params[0].span, at(1, 17, 1, 23));
    assert_eq!(actor[0].span, at(2, 9, 2, 15));
    // The mode is part of the parameter.
    assert_eq!(params[0].span, at(4, 12, 4, 24));
}

#[test]
fn ordinary_function_parameter_spans_start_at_each_name() {
    let program = parse("function f(a: I64, bb: I64) -> I64 begin return a; end\n");
    let Stmt::Function { params, .. } = &program.statements[0] else {
        panic!("{program:?}");
    };
    assert_eq!(params[0].span, at(1, 12, 1, 18));
    assert_eq!(params[1].span, at(1, 20, 1, 27));
}

#[test]
fn match_has_spans_and_variant_bindings_are_a_list() {
    let body = main_body(concat!(
        "function main() -> I64 begin\n",
        "    match e begin\n",
        "        E::A(x) => begin print x; end,\n",
        "        E::B => 1,\n",
        "        _ => 2\n",
        "    end\n",
        "    return 0;\n",
        "end\n",
    ));
    let Stmt::Match { arms, span, .. } = &body[0] else {
        panic!("{body:?}");
    };
    assert_eq!(*span, at(2, 5, 6, 8));
    assert_eq!(arms[0].span, at(3, 9, 3, 38));
    assert_eq!(arms[1].span, at(4, 9, 4, 18));
    let variant = |name: &str, bindings: &[&str]| MatchPattern::Variant {
        enum_name: "E".into(),
        variant: name.into(),
        bindings: bindings.iter().map(|b| b.to_string()).collect(),
    };
    assert_eq!(arms[0].pattern, variant("A", &["x"]));
    assert_eq!(arms[1].pattern, variant("B", &[]));
    let Stmt::ExprStmt { span, .. } = &arms[1].body[0] else {
        panic!("{:?}", arms[1].body);
    };
    assert_eq!(*span, at(4, 17, 4, 18));
}

#[test]
fn statements_gain_spans() {
    let program = parse(concat!(
        "use core.math;\n",
        "HARDWARE reg: I64 = ADDRESS 16;\n",
        "hw_unsafe begin\n    print 1;\nend\n",
        "unsafe begin\n    print 1;\nend\n",
        "while false begin\n    print 1;\nend\n",
        "loop begin\n    break;\nend\n",
        "f();\n",
        "service S begin port: 80 end\n",
    ));
    let spans: Vec<Span> = program
        .statements
        .iter()
        .map(|stmt| match stmt {
            Stmt::Use { span, .. }
            | Stmt::HardwareDecl { span, .. }
            | Stmt::HardwareZone { span, .. }
            | Stmt::UnsafeBlock { span, .. }
            | Stmt::While { span, .. }
            | Stmt::Loop { span, .. }
            | Stmt::ExprStmt { span, .. }
            | Stmt::Service { span, .. } => *span,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(
        spans,
        [
            at(1, 1, 1, 15),
            at(2, 1, 2, 32),
            at(3, 1, 5, 4),
            at(6, 1, 8, 4),
            at(9, 1, 11, 4),
            at(12, 1, 14, 4),
            at(15, 1, 15, 5),
            at(16, 1, 16, 29),
        ]
    );
    assert_ne!(spans[0], Span::unknown());
    assert_ne!(spans[6], Span::unknown());
}

#[test]
fn malay_and_english_give_the_same_shapes() {
    let shape = |source: &str| {
        parse(source)
            .statements
            .iter()
            .map(|stmt| match stmt {
                Stmt::EnumDecl {
                    variants,
                    is_public,
                    ..
                } => format!(
                    "{:?}{is_public}",
                    variants
                        .iter()
                        .map(|v| (&v.name, &v.payload))
                        .collect::<Vec<_>>()
                ),
                Stmt::StructDecl {
                    fields, is_public, ..
                } => format!(
                    "{:?}{is_public}",
                    fields.iter().map(|f| (&f.name, &f.ty)).collect::<Vec<_>>()
                ),
                other => panic!("unexpected {other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape("PILIHAN E MULA A; B; TAMAT\nBENTUK S MULA x: I64; TAMAT\n"),
        shape("enum E begin A; B; end\nstruct S begin x: I64; end\n"),
    );
}

/// RFC section 6.2: a frozen variant that disappears stops this file compiling.
#[test]
fn frozen_variants_still_exist() {
    let s = String::new;
    let e = || Box::new(Expr::None);
    let t = || Box::new(Type::I64);
    let span = Span::unknown();
    let stmts = [
        Stmt::Use { module: s(), span },
        Stmt::HardwareDecl {
            name: s(),
            ty: Type::I64,
            address: Expr::None,
            span,
        },
        Stmt::HardwareZone { body: vec![], span },
        Stmt::Function {
            name: s(),
            params: vec![Param {
                name: s(),
                ty: Type::I64,
                mode: ParamMode::Let,
                span,
            }],
            return_type: None,
            body: vec![],
            span,
            is_public: false,
        },
        Stmt::TestFunction {
            name: s(),
            body: vec![],
            span,
        },
        Stmt::Let {
            name: s(),
            declared_type: None,
            value: Expr::None,
            span,
            initializer_span: span,
        },
        Stmt::Print {
            value: Expr::None,
            span,
        },
        Stmt::Return {
            value: Expr::None,
            span,
        },
        Stmt::ExprStmt {
            value: Expr::None,
            span,
        },
        Stmt::If {
            condition: Expr::None,
            condition_span: span,
            then_branch: vec![],
            else_branch: vec![],
        },
        Stmt::While {
            condition: Expr::None,
            body: vec![],
            span,
        },
        Stmt::Loop { body: vec![], span },
        Stmt::For {
            variable: s(),
            iterable: Expr::None,
            body: vec![],
            span,
        },
        Stmt::Break { span },
        Stmt::Continue { span },
        Stmt::Block { body: vec![], span },
        Stmt::StructDecl {
            name: s(),
            fields: vec![],
            is_public: false,
            span,
        },
        Stmt::EnumDecl {
            name: s(),
            variants: vec![],
            is_public: false,
            span,
        },
        Stmt::GenericFunction {
            name: s(),
            type_params: vec![],
            params: vec![],
            return_type: None,
            body: vec![],
            is_public: false,
            span,
        },
        Stmt::GenericEnumDecl {
            name: s(),
            type_params: vec![],
            variants: vec![],
            is_public: false,
            span,
        },
        Stmt::UnsafeBlock { body: vec![], span },
        Stmt::ExternBlock {
            abi: s(),
            functions: vec![],
            span,
        },
        Stmt::Match {
            value: Expr::None,
            arms: vec![MatchArm {
                pattern: MatchPattern::Wildcard,
                body: vec![],
                span,
            }],
            span,
        },
        Stmt::Actor {
            name: s(),
            params: vec![],
            body: vec![],
            span,
        },
        Stmt::Assign {
            target: Expr::None,
            value: Expr::None,
            span,
            target_span: span,
            value_span: span,
        },
        Stmt::IndexAssign {
            target: s(),
            index: Expr::None,
            value: Expr::None,
            span,
        },
        Stmt::Service {
            name: s(),
            port: 0,
            requires: None,
            handler: s(),
            policy: s(),
            span,
        },
    ];
    assert_eq!(stmts.len(), 27);

    let exprs = [
        Expr::ArrayFill {
            value: e(),
            len: e(),
            span,
        },
        Expr::Integer(0),
        Expr::TypedInteger {
            value: 0,
            ty: Type::I64,
        },
        Expr::Float {
            bits: 0,
            ty: Type::F64,
        },
        Expr::Cast {
            expr: e(),
            target: Type::I64,
        },
        Expr::Unary {
            op: s(),
            operand: e(),
        },
        Expr::Boolean(true),
        Expr::StringLiteral(s()),
        Expr::Variable(s()),
        Expr::AddressOfLiteral(0),
        Expr::Call {
            callee: e(),
            args: vec![],
            span,
            arg_spans: vec![],
        },
        Expr::QualifiedCall {
            module: s(),
            function: s(),
            args: vec![],
        },
        Expr::Binary {
            left: e(),
            op: BinaryOp::Add,
            right: e(),
        },
        Expr::Index {
            base: e(),
            index: e(),
        },
        Expr::ArrayLiteral {
            elements: vec![],
            element_spans: vec![],
        },
        Expr::Ok { value: e() },
        Expr::Err { value: e() },
        Expr::Some { value: e() },
        Expr::None,
        Expr::MethodCall {
            object: s(),
            method: s(),
            args: vec![],
        },
        Expr::FieldAccess {
            base: e(),
            field: s(),
        },
        Expr::EnumVariant {
            enum_name: s(),
            variant: s(),
        },
        Expr::EnumConstruct {
            enum_name: s(),
            variant: s(),
            args: vec![],
            span,
        },
        Expr::ChannelCreate { capacity: e() },
        Expr::Spawn {
            actor_name: s(),
            args: vec![],
        },
        Expr::Send {
            channel_name: s(),
            value: e(),
        },
        Expr::Recv { channel_name: s() },
        Expr::Join { actor_name: s() },
        Expr::TrySend {
            channel_name: s(),
            value: e(),
        },
        Expr::TryRecv { channel_name: s() },
        Expr::Yield,
        Expr::Sleep { duration_ms: e() },
        Expr::TimeoutRecv {
            channel_name: s(),
            timeout_ms: e(),
        },
        Expr::Grouped(e()),
        Expr::Range {
            start: e(),
            end: e(),
            inclusive: false,
        },
        Expr::QualifiedEnumConstruct {
            module: s(),
            enum_name: s(),
            variant: s(),
            args: vec![],
            span,
        },
    ];
    assert_eq!(exprs.len(), 36);

    use BinaryOp::*;
    let ops = [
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
    ];
    assert_eq!(ops.len(), 18);

    let types = [
        Type::I32,
        Type::I64,
        Type::U16,
        Type::U32,
        Type::I8,
        Type::I16,
        Type::U8,
        Type::U64,
        Type::F32,
        Type::F64,
        Type::Bool,
        Type::Pointer(t()),
        Type::String,
        Type::Named(s()),
        Type::Generic {
            name: s(),
            args: vec![],
        },
        Type::Slice { element: t() },
        Type::Array {
            element: t(),
            len: 1,
        },
        Type::OwnedText { capacity: 1 },
        Type::Buffer { element: t() },
        Type::Result { ok: t(), err: t() },
        Type::Option { some: t() },
        Type::Opaque { name: s() },
        Type::Channel {
            from: s(),
            to: s(),
            message_type: s(),
        },
    ];
    assert_eq!(types.len(), 23);

    let patterns = [
        MatchPattern::Ok { binding: s() },
        MatchPattern::Err { binding: s() },
        MatchPattern::Some { binding: s() },
        MatchPattern::None,
        MatchPattern::Wildcard,
        MatchPattern::Literal(Expr::None),
        MatchPattern::Identifier(s()),
        MatchPattern::Tuple(vec![]),
        MatchPattern::Variant {
            enum_name: s(),
            variant: s(),
            bindings: vec![],
        },
        MatchPattern::QualifiedVariant {
            module: s(),
            enum_name: s(),
            variant: s(),
            bindings: vec![],
        },
    ];
    assert_eq!(patterns.len(), 10);

    let inventory = [
        (
            "src/ast.rs",
            "Stmt",
            &[
                "Use",
                "HardwareDecl",
                "HardwareZone",
                "Function",
                "TestFunction",
                "Let",
                "Const",
                "Print",
                "Return",
                "ExprStmt",
                "If",
                "While",
                "Loop",
                "For",
                "Break",
                "Continue",
                "Block",
                "StructDecl",
                "EnumDecl",
                "GenericFunction",
                "GenericStructDecl",
                "GenericEnumDecl",
                "UnsafeBlock",
                "ExternBlock",
                "Match",
                "Actor",
                "Assign",
                "CompoundAssign",
                "IndexAssign",
                "Service",
            ] as &[&str],
        ),
        (
            "src/ast.rs",
            "Expr",
            &[
                "Integer",
                "TypedInteger",
                "Float",
                "Cast",
                "Unary",
                "Boolean",
                "StringLiteral",
                "Variable",
                "AddressOfLiteral",
                "Call",
                "QualifiedCall",
                "Binary",
                "Index",
                "ArrayLiteral",
                "ArrayFill",
                "Ok",
                "Err",
                "Some",
                "None",
                "Try",
                "TryTyped",
                "MethodCall",
                "FieldAccess",
                "EnumVariant",
                "EnumConstruct",
                "ChannelCreate",
                "Spawn",
                "Send",
                "Recv",
                "Join",
                "TrySend",
                "TryRecv",
                "Yield",
                "Sleep",
                "TimeoutRecv",
                "Grouped",
                "Range",
                "QualifiedEnumConstruct",
            ],
        ),
        (
            "src/ast.rs",
            "BinaryOp",
            &[
                "Add",
                "Subtract",
                "Multiply",
                "Divide",
                "Modulo",
                "Greater",
                "GreaterEqual",
                "Less",
                "LessEqual",
                "Equal",
                "NotEqual",
                "And",
                "Or",
                "BitAnd",
                "BitOr",
                "BitXor",
                "ShiftLeft",
                "ShiftRight",
            ],
        ),
        (
            "src/ast.rs",
            "Type",
            &[
                "I32",
                "I64",
                "U16",
                "U32",
                "I8",
                "I16",
                "U8",
                "U64",
                "F32",
                "F64",
                "Bool",
                "Pointer",
                "String",
                "Named",
                "Generic",
                "Slice",
                "Array",
                "OwnedText",
                "Buffer",
                "Result",
                "Option",
                "Opaque",
                "Channel",
                "Qualified",
                "QualifiedGeneric",
                "ArrayNamed",
                "FunctionRef",
                "ArrayParam",
                "OwnedTextParam",
                "ConstArg",
                "TextView",
            ],
        ),
        (
            "src/ast.rs",
            "MatchPattern",
            &[
                "Ok",
                "Err",
                "Some",
                "None",
                "Wildcard",
                "Literal",
                "Identifier",
                "Tuple",
                "Variant",
                "QualifiedVariant",
            ],
        ),
        (
            "src/hir/model.rs",
            "ItemAst",
            &["Function", "Struct", "Enum", "ExternBlock", "Const"],
        ),
        (
            "src/hir/model.rs",
            "StmtAst",
            &[
                "Let",
                "Assign",
                "CompoundAssign",
                "If",
                "While",
                "Loop",
                "For",
                "Break",
                "Continue",
                "UnsafeBlock",
                "HardwareZone",
                "HardwareDecl",
                "Expr",
                "Return",
                "Match",
            ],
        ),
        (
            "src/hir/model.rs",
            "ExprAst",
            &[
                "Literal",
                "Variable",
                "Binary",
                "Unary",
                "Call",
                "QualifiedCall",
                "Field",
                "Index",
                "Part",
                "ArrayLiteral",
                "ArrayFill",
                "EnumVariant",
                "ResultOk",
                "ResultErr",
                "OptionSome",
                "OptionNone",
                "Try",
                "Cast",
                "Spawn",
                "Join",
                "ChannelCreate",
                "ChannelSend",
                "ChannelRecv",
                "ChannelTrySend",
                "ChannelTryRecv",
            ],
        ),
        (
            "src/hir/model.rs",
            "TypeAst",
            &[
                "Named",
                "Pointer",
                "Array",
                "Slice",
                "TextView",
                "Channel",
                "OwnedText",
                "Result",
                "Option",
                "Unit",
                "ArrayNamed",
                "FunctionRef",
            ],
        ),
    ];
    for (path, enum_name, variants) in inventory {
        let source = match path {
            "src/ast.rs" => include_str!("../src/ast.rs"),
            "src/hir/model.rs" => include_str!("../src/hir/model.rs"),
            _ => unreachable!(),
        };
        assert_eq!(
            frozen_variant_names(source, enum_name),
            variants
                .iter()
                .map(|name| (*name).to_string())
                .collect::<Vec<_>>(),
            "{path}::{enum_name} frozen inventory drifted"
        );
    }
}

fn frozen_variant_names(source: &str, enum_name: &str) -> Vec<String> {
    let body = source
        .split_once(&format!("pub enum {enum_name} {{"))
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .map(|(body, _)| body)
        .expect("frozen enum body");
    body.lines()
        .filter_map(|line| {
            let line = line.trim();
            let name = line.split(['{', '(', ',', ';']).next()?.trim();
            (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                .then(|| name.to_string())
        })
        .collect()
}

#[test]
fn frozen_inventory_probe_rejects_a_removed_variant() {
    let source = include_str!("../src/ast.rs");
    let removed = source.replacen("    QualifiedCall {", "    // removed QualifiedCall\n", 1);
    let expected = frozen_variant_names(source, "Expr");
    assert_ne!(frozen_variant_names(&removed, "Expr"), expected);
}

#[test]
fn frozen_enums_are_non_exhaustive() {
    for (source, names) in [
        (
            include_str!("../src/ast.rs"),
            &["Stmt", "Expr", "BinaryOp", "Type", "MatchPattern"][..],
        ),
        (
            include_str!("../src/hir/model.rs"),
            &["ItemAst", "StmtAst", "ExprAst", "TypeAst"][..],
        ),
    ] {
        for name in names {
            let head = source
                .split(&format!("pub enum {name} {{"))
                .next()
                .expect("enum present");
            let attributes = head.rsplit("\n\n").next().unwrap_or("");
            assert!(
                attributes.contains("#[non_exhaustive]"),
                "{name} must be #[non_exhaustive]"
            );
        }
    }
}
