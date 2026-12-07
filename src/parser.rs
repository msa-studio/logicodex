// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
use crate::ast::{
    BinaryOp, Expr, ExternFnDecl, GenericVariant, MatchArm, MatchPattern, Param, ParamMode,
    Program, Stmt, Type,
};
use crate::lexer::{Token, TokenKind};
use crate::span::Span;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilerPipeline {
    /// The one engine: full grammar + HIR lowering.
    V130,
}

impl Default for CompilerPipeline {
    fn default() -> Self {
        CompilerPipeline::V130
    }
}

impl std::str::FromStr for CompilerPipeline {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "v1.30" | "V130" | "130" => Ok(CompilerPipeline::V130),
            // `v1.21` is a deprecated alias; there is now a single engine.
            "v1.21" | "V121" | "121" => Ok(CompilerPipeline::V130),
            _ => Err(crate::messages::render_pair(
                "parser.unrecognized_pipeline",
                &[("pipeline", s.to_string())],
            )),
        }
    }
}

/// Maximum recursive nesting (expressions, unary operators, blocks) the parser
/// accepts. Far above real programs; keeps the HIR and gate recursion over the
/// same tree inside the 8 MB main-thread stack, including debug builds.
const MAX_NESTING_DEPTH: usize = 128;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("{}", crate::messages::render_pair("parser.expected_token", &[("expected", .expected.clone()), ("found", .found.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    Expected {
        expected: String,
        found: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::render_pair("parser.unexpected_token", &[("found", .found.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    Unexpected {
        found: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::render_pair("parser.nesting_too_deep", &[("limit", MAX_NESTING_DEPTH.to_string())]))]
    NestingTooDeep,
    #[error("{}", crate::messages::render_pair("parser.invalid_integer", &[("literal", .literal.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    InvalidInteger {
        literal: String,
        line: usize,
        column: usize,
    },
}

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    critical_depth: usize,
    nesting_depth: usize,
    pipeline: CompilerPipeline,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            current: 0,
            critical_depth: 0,
            nesting_depth: 0,
            pipeline: CompilerPipeline::default(),
        }
    }

    pub fn with_pipeline(mut self, pipeline: CompilerPipeline) -> Self {
        self.pipeline = pipeline;
        self
    }

    /// Run `f` one nesting level deeper; the level is released on every exit path.
    /// The enclosing expression or function body already holds one level, so the
    /// limit applies to the constructs generated inside it: 128 are accepted, 129
    /// rejected.
    fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.nesting_depth > MAX_NESTING_DEPTH {
            return Err(ParseError::NestingTooDeep);
        }
        self.nesting_depth += 1;
        let result = f(self);
        self.nesting_depth -= 1;
        result
    }

    pub fn parse(&mut self) -> Result<Program, ParseError> {
        self.consume_layout_separators();
        let wrapped = self.matches(TokenKind::Start);
        let mut statements = Vec::new();
        while !self.is_at_end() && !self.check(TokenKind::End) {
            self.consume_layout_separators();
            if self.check(TokenKind::End) || self.is_at_end() {
                break;
            }
            statements.push(self.declaration_or_statement()?);
        }
        if wrapped {
            self.consume(TokenKind::End, "program terminator TAMAT or }")?;
        }
        self.consume_trailing_layout();
        self.consume(TokenKind::Eof, "end of file")?;
        Ok(Program::new(statements))
    }

    fn declaration_or_statement(&mut self) -> Result<Stmt, ParseError> {
        // `public` marks the following item as exported. Stage 0 supports
        // `public function` (public struct/enum come next). The flag travels
        // into the item itself; visibility is decided at the module boundary.
        if self.matches(TokenKind::Public) {
            if self.matches(TokenKind::Fn) {
                return self.function_definition(true);
            }
            let tok = self.peek();
            return Err(ParseError::Expected {
                expected: "`function` after `public`".to_string(),
                found: tok.lexeme.clone(),
                line: tok.line,
                column: tok.column,
            });
        }
        if self.matches(TokenKind::Use) {
            return self.use_declaration();
        }
        if self.matches(TokenKind::Hardware) {
            return self.hardware_declaration();
        }
        if self.matches(TokenKind::HwZone) {
            return self.hardware_zone_block();
        }
        if self.matches(TokenKind::Test) {
            return self.test_function_definition();
        }
        if self.matches(TokenKind::Fn) {
            return self.function_definition(false);
        }
        if self.check(TokenKind::Struct) {
            return self.struct_declaration();
        }
        if self.check(TokenKind::Enum) {
            return self.enum_declaration();
        }
        if self.check(TokenKind::Unsafe) {
            return self.unsafe_block();
        }
        if self.check(TokenKind::Extern) {
            return self.extern_block();
        }
        self.statement()
    }

    fn struct_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'struct'
        let name = self
            .consume(TokenKind::Identifier, "struct name")?
            .lexeme
            .clone();
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_newlines();
        let mut fields = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let field_name = self
                .consume(TokenKind::Identifier, "field name")?
                .lexeme
                .clone();
            self.consume(TokenKind::Colon, ": after field name")?;
            let ty = self.parse_type()?;
            fields.push(Param {
                name: field_name,
                ty,
                mode: ParamMode::Let,
            });
            self.consume_statement_terminator("; after field declaration", false)?;
            self.consume_newlines();
        }
        let end = self
            .consume(TokenKind::End, "block end TAMAT or }")?
            .clone();
        Ok(Stmt::StructDecl {
            name,
            fields,
            span: Self::span_between(&start, &end),
        })
    }

    /// Optional type-parameter list `<T, U>` after a function or enum name
    /// (GN-2). Empty when absent. Bounds, defaults and capacities are not part
    /// of the grammar, so `<T: Copy>` stops at `:` with a parse error.
    fn type_parameter_list(&mut self) -> Result<Vec<String>, ParseError> {
        let mut params = Vec::new();
        if !self.matches(TokenKind::Less) {
            return Ok(params);
        }
        loop {
            params.push(
                self.consume(TokenKind::Identifier, "type parameter name")?
                    .lexeme
                    .clone(),
            );
            if !self.matches(TokenKind::Comma) {
                break;
            }
        }
        self.consume_type_close("'>' after type parameters")?;
        Ok(params)
    }

    /// Consume the `>` that closes a type list. A `>>` token (as in
    /// `Maybe<Maybe<I64>>`) is split so the outer list sees the second `>`.
    fn consume_type_close(&mut self, expected: &str) -> Result<(), ParseError> {
        if self.check(TokenKind::ShiftR) {
            let token = &mut self.tokens[self.current];
            token.kind = TokenKind::Greater;
            token.lexeme = ">".to_string();
            token.column += 1;
            return Ok(());
        }
        self.consume(TokenKind::Greater, expected)?;
        Ok(())
    }

    fn enum_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'enum'
        let name_token = self.consume(TokenKind::Identifier, "enum name")?.clone();
        let name = name_token.lexeme.clone();
        let type_params = self.type_parameter_list()?;
        if !type_params.is_empty() {
            return self.generic_enum_body(name, type_params, &start, &name_token);
        }
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_newlines();
        let mut variants = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let variant = self
                .consume(TokenKind::Identifier, "variant name")?
                .lexeme
                .clone();
            variants.push(variant);
            self.consume_statement_terminator("; after variant", false)?;
            self.consume_newlines();
        }
        self.consume(TokenKind::End, "block end TAMAT or }")?;
        Ok(Stmt::EnumDecl { name, variants })
    }

    /// Body of `enum Name<T> begin Variant(T); Other; end` (GN-1, GN-2).
    fn generic_enum_body(
        &mut self,
        name: String,
        type_params: Vec<String>,
        start: &Token,
        name_token: &Token,
    ) -> Result<Stmt, ParseError> {
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_newlines();
        let mut variants = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let variant = self
                .consume(TokenKind::Identifier, "variant name")?
                .lexeme
                .clone();
            let payload = if self.matches(TokenKind::LeftParen) {
                let ty = self.parse_type()?;
                self.consume(TokenKind::RightParen, ") after variant payload type")?;
                Some(ty)
            } else {
                None
            };
            variants.push(GenericVariant {
                name: variant,
                payload,
            });
            if !self.matches(TokenKind::Comma) && !self.check(TokenKind::End) {
                self.consume_statement_terminator("; after variant", false)?;
            }
            self.consume_newlines();
        }
        self.consume(TokenKind::End, "block end TAMAT or }")?;
        Ok(Stmt::GenericEnumDecl {
            name,
            type_params,
            variants,
            span: Self::span_between(start, name_token),
        })
    }

    fn unsafe_block(&mut self) -> Result<Stmt, ParseError> {
        self.advance(); // consume 'unsafe'
        let body = self.block()?;
        Ok(Stmt::UnsafeBlock { body })
    }

    fn extern_block(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'extern'
        let abi = if self.matches(TokenKind::StringLiteral) {
            self.previous().lexeme.clone()
        } else {
            "C".to_string()
        };
        self.consume(TokenKind::Fn, "fn after extern")?;
        let mut functions = Vec::new();
        // Parse at least one extern function
        loop {
            let name = self
                .consume(TokenKind::Identifier, "function name")?
                .lexeme
                .clone();
            self.consume(TokenKind::LeftParen, "( after function name")?;
            let mut params = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    let param_name = self
                        .consume(TokenKind::Identifier, "parameter name")?
                        .lexeme
                        .clone();
                    self.consume(TokenKind::Colon, ": after parameter name")?;
                    let ty = self.parse_type()?;
                    params.push(Param {
                        name: param_name,
                        ty,
                        mode: ParamMode::Let,
                    });
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(TokenKind::RightParen, ") after parameter list")?;
            let return_type = if self.matches(TokenKind::Arrow) {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.consume_statement_terminator("; after extern function declaration", false)?;
            functions.push(ExternFnDecl {
                name,
                params,
                return_type,
            });
            if !self.check(TokenKind::Fn) {
                break;
            }
            self.advance(); // consume 'fn'
        }
        let end = self.previous_statement_end();
        Ok(Stmt::ExternBlock {
            abi,
            functions,
            span: Self::span_between(&start, &end),
        })
    }

    fn use_declaration(&mut self) -> Result<Stmt, ParseError> {
        let mut module = self
            .consume(TokenKind::Identifier, "module name after use")?
            .lexeme
            .clone();
        // Dotted module paths: `import core.math;` -> module = "core.math".
        //
        // `result` is a reserved type keyword, but it is also the canonical
        // stdlib module leaf in `core.result`. Accept it only as a dotted module
        // segment so keyword semantics elsewhere remain unchanged.
        while self.matches(TokenKind::Dot) {
            let seg = if self.check(TokenKind::Identifier) || self.check(TokenKind::Result) {
                self.advance().lexeme.clone()
            } else {
                let tok = self.peek();
                return Err(ParseError::Expected {
                    expected: "module path segment after '.'".to_string(),
                    found: tok.lexeme.clone(),
                    line: tok.line,
                    column: tok.column,
                });
            };
            module.push('.');
            module.push_str(&seg);
        }
        self.consume(TokenKind::Semicolon, "; after use declaration")?;
        Ok(Stmt::Use { module })
    }

    fn hardware_zone_block(&mut self) -> Result<Stmt, ParseError> {
        self.critical_depth += 1;
        let body = self.block();
        self.critical_depth -= 1;
        Ok(Stmt::HardwareZone { body: body? })
    }

    fn hardware_declaration(&mut self) -> Result<Stmt, ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "hardware region identifier")?
            .lexeme
            .clone();
        self.consume(TokenKind::Colon, ": after hardware identifier")?;
        let ty = self.parse_type()?;
        self.consume(TokenKind::Assign, "= in hardware declaration")?;
        self.consume(TokenKind::Address, "addr before literal hardware address")?;
        let address =
            Expr::AddressOfLiteral(self.consume_integer_literal("literal hardware address")?);
        self.consume(TokenKind::Semicolon, "; after hardware declaration")?;
        Ok(Stmt::HardwareDecl { name, ty, address })
    }

    fn span_between(start: &Token, end: &Token) -> Span {
        Span::new(
            crate::span::FileId(0),
            start.line as u32,
            start.column as u32,
            end.line as u32,
            if end.kind == crate::lexer::TokenKind::Semicolon {
                (end.column + 1) as u32
            } else {
                (end.column + end.lexeme.chars().count()) as u32
            },
        )
    }
    fn previous_statement_end(&self) -> Token {
        let mut index = self.current;
        while index > 0 && self.tokens[index - 1].kind == TokenKind::Newline {
            index -= 1;
        }
        self.tokens[index.saturating_sub(1)].clone()
    }
    /// PR-23 TF-1: `test function <name>() -> I64 begin ... end`. The signature
    /// is fixed by the grammar: no parameters, return type `I64`, never public.
    fn test_function_definition(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.consume(TokenKind::Fn, "`function` after `test`")?;
        let name = self
            .consume(TokenKind::Identifier, "test function name")?
            .lexeme
            .clone();
        self.consume(TokenKind::LeftParen, "( after test function name")?;
        self.consume(
            TokenKind::RightParen,
            ") (test functions take no parameters)",
        )?;
        self.consume(TokenKind::Arrow, "-> I64 (test functions return I64)")?;
        self.consume(TokenKind::TypeI64, "I64 (test functions return I64)")?;
        let body = self.block()?;
        // `block` consumed the closing `end`; the span covers the whole declaration.
        let end = self.previous().clone();
        Ok(Stmt::TestFunction {
            name,
            body,
            span: Self::span_between(&start, &end),
        })
    }

    fn function_definition(&mut self, is_public: bool) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let name = self
            .consume(TokenKind::Identifier, "function name")?
            .lexeme
            .clone();
        let type_params = self.type_parameter_list()?;
        self.consume(TokenKind::LeftParen, "( after function name")?;
        let mut params = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                // Passing mode (M13 D7) is valid only on function parameters.
                let mode = if self.matches(TokenKind::Inout) {
                    ParamMode::Inout
                } else if self.matches(TokenKind::Sink) {
                    ParamMode::Sink
                } else {
                    ParamMode::Let
                };
                let param_name = self
                    .consume(TokenKind::Identifier, "parameter name")?
                    .lexeme
                    .clone();
                self.consume(TokenKind::Colon, ": after parameter name")?;
                let ty = self.parse_type()?;
                params.push(Param {
                    name: param_name,
                    ty,
                    mode,
                });
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(TokenKind::RightParen, ") after parameter list")?;
        let return_type = if self.matches(TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let header_end = self.peek().clone();
        let body = self.block()?;
        let end = header_end;
        if !type_params.is_empty() {
            return Ok(Stmt::GenericFunction {
                name,
                type_params,
                params,
                return_type,
                body,
                span: Self::span_between(&start, &end),
            });
        }
        Ok(Stmt::Function {
            name,
            params,
            return_type,
            body,
            span: Self::span_between(&start, &end),
            is_public,
        })
    }

    /// BUGFIX #2: Peek ahead to detect `buf[index] = value` assignment pattern
    fn peek_index_assignment(&self) -> bool {
        let current = self.current;
        // Need at least: Identifier [ expr ] = expr
        if current + 4 >= self.tokens.len() {
            return false;
        }
        self.tokens[current + 1].kind == TokenKind::LeftBracket
    }

    /// Parse `kotak Name { ... }`
    fn actor_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone(); // the actor keyword
        let name = self
            .consume(TokenKind::Identifier, "Actor name after 'actor'")?
            .lexeme
            .clone();
        // Optional explicit capture parameters (B.1b): `ACTOR name(ch: T) MULA`.
        // No parentheses = niladic actor (old spawn ABI). Reuses the function
        // parameter grammar: `(name: type, ...)`.
        let mut params = Vec::new();
        if self.matches(TokenKind::LeftParen) {
            if !self.check(TokenKind::RightParen) {
                loop {
                    let param_name = self
                        .consume(TokenKind::Identifier, "parameter name")?
                        .lexeme
                        .clone();
                    self.consume(TokenKind::Colon, ": after parameter name")?;
                    let ty = self.parse_type()?;
                    params.push(Param {
                        name: param_name,
                        ty,
                        mode: ParamMode::Let,
                    });
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(TokenKind::RightParen, ") after actor parameter list")?;
        }
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::Actor {
            name,
            params,
            body,
            span: Self::span_between(&start, &end),
        })
    }

    // Service manifest — deterministic network reactor
    fn service_statement(&mut self) -> Result<Stmt, ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "Service name after 'service'")?
            .lexeme
            .clone();
        self.consume(TokenKind::Start, "block start MULA or {")?;

        // Parse service fields: port, requires, handler, policy
        let mut port = 0u16;
        let mut requires = None;
        let mut handler = String::new();
        let mut policy = "Block".to_string();

        while !self.check(TokenKind::End) {
            // Field names (port/requires/handler/policy) may lex as keywords or
            // identifiers; accept whichever token appears and match on its lexeme.
            let field = self.advance().lexeme.clone();
            self.consume(TokenKind::Colon, "':' after service field")?;

            match field.to_lowercase().as_str() {
                "port" => {
                    let val = self
                        .consume(TokenKind::Integer, "port number")?
                        .lexeme
                        .clone();
                    port = val.parse().unwrap_or(0);
                }
                "requires" => {
                    let gate = self.expression()?;
                    if let Expr::Variable(g) = gate {
                        requires = Some(g);
                    } else if let Expr::FieldAccess { base, field } = gate {
                        // Handle Net.Admin format
                        if let Expr::Variable(base_name) = *base {
                            requires = Some(format!("{}.{}", base_name, field));
                        }
                    }
                }
                "handler" => {
                    handler = self.advance().lexeme.clone();
                }
                "policy" => {
                    policy = self.advance().lexeme.clone();
                }
                _ => {
                    // Abaikan field tak dikenali
                    self.advance(); // skip value
                }
            }

            // Optional comma between fields
            if self.matches(TokenKind::Comma) {
                // consume comma
            }
        }

        self.consume(TokenKind::End, "block end TAMAT or }")?;
        Ok(Stmt::Service {
            name,
            port,
            requires,
            handler,
            policy,
        })
    }

    /// BUGFIX #2: Parse `buf[index] = value` as Stmt::Assign
    fn index_assignment_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.peek().clone();
        let name = self
            .consume(TokenKind::Identifier, "buffer name")?
            .lexeme
            .clone();
        self.consume(TokenKind::LeftBracket, "'[' after buffer name")?;
        let index = self.expression()?;
        self.consume(TokenKind::RightBracket, "']' after index")?;
        self.consume(TokenKind::Assign, "'=' after index expression")?;
        let target_end = self.previous().clone();
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_end = self.previous().clone();
        self.consume_statement_terminator("; after assignment", false)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Assign {
            target: Expr::Index {
                base: Box::new(Expr::Variable(name)),
                index: Box::new(index),
            },
            value,
            span: Self::span_between(&start, &end),
            target_span: Self::span_between(&start, &target_end),
            value_span: Self::span_between(&value_start, &value_end),
        })
    }

    /// Peek `name =` (single `=`, not `==`) for plain variable assignment.
    fn peek_simple_assignment(&self) -> bool {
        let current = self.current;
        if current + 1 >= self.tokens.len() {
            return false;
        }
        self.tokens[current + 1].kind == TokenKind::Assign
    }

    /// Parse `name = value` as Stmt::Assign with a Variable target.
    fn variable_assignment_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.peek().clone();
        let name = self
            .consume(TokenKind::Identifier, "variable name")?
            .lexeme
            .clone();
        let target_end = self.previous().clone();
        self.consume(TokenKind::Assign, "'=' after variable name")?;
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_end = self.previous().clone();
        self.consume_statement_terminator("; after assignment", false)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Assign {
            target: Expr::Variable(name),
            value,
            span: Self::span_between(&start, &end),
            target_span: Self::span_between(&start, &target_end),
            value_span: Self::span_between(&value_start, &value_end),
        })
    }

    fn statement(&mut self) -> Result<Stmt, ParseError> {
        let stmt = if self.matches(TokenKind::Let) {
            let start = self.previous().clone();
            let beginner = self.allows_beginner_line_terminator(&start.lexeme);
            self.let_statement(beginner, start)?
        } else if self.matches(TokenKind::Print) {
            let start = self.previous().clone();
            let beginner = self.allows_beginner_line_terminator(&start.lexeme);
            self.print_statement(beginner, start)?
        } else if self.matches(TokenKind::Return) {
            let start = self.previous().clone();
            let beginner = self.allows_beginner_line_terminator(&start.lexeme);
            self.return_statement(beginner, start)?
        } else if self.matches(TokenKind::If) {
            self.if_statement()?
        } else if self.matches(TokenKind::While) {
            self.while_statement()?
        } else if self.matches(TokenKind::Loop) {
            self.loop_statement()?
        } else if self.matches(TokenKind::Match) {
            self.match_statement()?
        } else if self.matches(TokenKind::Actor) {
            self.actor_statement()?
        } else if self.matches(TokenKind::Service) {
            self.service_statement()?
        } else if self.matches(TokenKind::Break) {
            let start = self.previous().clone();
            let beginner = self.allows_control_flow_line_terminator(&start.lexeme);
            self.consume_statement_terminator("; after break statement", beginner)?;
            let end = self.previous_statement_end();
            Stmt::Break {
                span: Self::span_between(&start, &end),
            }
        } else if self.matches(TokenKind::Continue) {
            let start = self.previous().clone();
            let beginner = self.allows_control_flow_line_terminator(&start.lexeme);
            self.consume_statement_terminator("; after continue statement", beginner)?;
            let end = self.previous_statement_end();
            Stmt::Continue {
                span: Self::span_between(&start, &end),
            }
        } else if self.check(TokenKind::Identifier) && self.peek_index_assignment() {
            // BUGFIX #2: buf[index] = value assignment syntax
            self.index_assignment_statement()?
        } else if self.check(TokenKind::Identifier) && self.peek_simple_assignment() {
            // Plain variable assignment: name = value
            self.variable_assignment_statement()?
        } else {
            let start = self.peek().clone();
            let expr = self.expression()?;
            let target_end = self.previous().clone();
            if self.matches(TokenKind::Assign) {
                let value_start = self.peek().clone();
                let value = self.expression()?;
                let value_end = self.previous().clone();
                self.consume_statement_terminator("; after assignment", false)?;
                let end = self.previous_statement_end();
                Stmt::Assign {
                    target: expr,
                    value,
                    span: Self::span_between(&start, &end),
                    target_span: Self::span_between(&start, &target_end),
                    value_span: Self::span_between(&value_start, &value_end),
                }
            } else {
                self.consume_statement_terminator("; after expression", false)?;
                Stmt::ExprStmt { value: expr }
            }
        };
        self.consume_layout_separators();
        Ok(stmt)
    }

    /// Ketuk 2: Parse `match expr { Ok(v) => body, Err(e) => body }`
    fn match_statement(&mut self) -> Result<Stmt, ParseError> {
        let value = self.expression()?;
        self.consume(TokenKind::Start, "'{' after match expression")?;
        self.consume_newlines();
        let mut arms = Vec::new();
        if !self.check(TokenKind::End) {
            loop {
                arms.push(self.match_arm()?);
                self.consume_newlines();
                if !self.matches(TokenKind::Comma) {
                    break;
                }
                self.consume_newlines();
            }
        }
        self.consume_newlines();
        self.consume(TokenKind::End, "'}' after match arms")?;
        Ok(Stmt::Match { value, arms })
    }

    fn match_arm(&mut self) -> Result<MatchArm, ParseError> {
        let pattern = if self.matches(TokenKind::Ok) {
            self.consume(TokenKind::LeftParen, "'(' after 'Ok'")?;
            let binding = self
                .consume(TokenKind::Identifier, "binding name in Ok pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "')' after Ok binding")?;
            MatchPattern::Ok { binding }
        } else if self.matches(TokenKind::Err) {
            self.consume(TokenKind::LeftParen, "'(' after 'Err'")?;
            let binding = self
                .consume(TokenKind::Identifier, "binding name in Err pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "')' after Err binding")?;
            MatchPattern::Err { binding }
        } else if self.check(TokenKind::Identifier)
            && self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Colon)
            && self.tokens.get(self.current + 2).map(|t| t.kind) == Some(TokenKind::Colon)
        {
            let enum_name = self.advance().lexeme.clone();
            self.advance(); // first ':'
            self.advance(); // second ':'
            let variant = self
                .consume(TokenKind::Identifier, "variant name after '::'")?
                .lexeme
                .clone();
            let binding = if self.matches(TokenKind::LeftParen) {
                let name = self
                    .consume(TokenKind::Identifier, "binding name in variant pattern")?
                    .lexeme
                    .clone();
                self.consume(TokenKind::RightParen, "')' after variant binding")?;
                Some(name)
            } else {
                None
            };
            MatchPattern::Variant {
                enum_name,
                variant,
                binding,
            }
        } else if self.check(TokenKind::Identifier) && self.peek().lexeme == "Some" {
            self.advance();
            self.consume(TokenKind::LeftParen, "'(' after 'Some'")?;
            let binding = self
                .consume(TokenKind::Identifier, "binding name in Some pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "')' after Some binding")?;
            MatchPattern::Some { binding }
        } else if self.check(TokenKind::Identifier) && self.peek().lexeme == "None" {
            self.advance();
            MatchPattern::None
        } else if self.matches(TokenKind::Underscore) {
            MatchPattern::Wildcard
        } else if self.matches(TokenKind::Integer) {
            let token = self.previous();
            let value = token
                .lexeme
                .parse::<i64>()
                .map_err(|_| ParseError::InvalidInteger {
                    literal: token.lexeme.clone(),
                    line: token.line,
                    column: token.column,
                })?;
            MatchPattern::Literal(Expr::Integer(value))
        } else if self.matches(TokenKind::StringLiteral) {
            MatchPattern::Literal(Expr::StringLiteral(self.previous().lexeme.clone()))
        } else if self.matches(TokenKind::Identifier) {
            MatchPattern::Identifier(self.previous().lexeme.clone())
        } else {
            return Err(ParseError::Expected {
                expected: "Ok(x), Err(e), Some(x), None, _, literal, or identifier pattern"
                    .to_string(),
                found: self.peek().lexeme.clone(),
                line: self.peek().line,
                column: self.peek().column,
            });
        };
        self.consume(TokenKind::ArrowFat, "'=>' after match pattern")?;
        // Body: either a single expression or a block
        let body = if self.check(TokenKind::Start) {
            let stmts = self.block()?;
            stmts
        } else {
            let expr = self.expression()?;
            vec![Stmt::ExprStmt { value: expr }]
        };
        Ok(MatchArm { pattern, body })
    }

    fn let_statement(&mut self, beginner: bool, start: Token) -> Result<Stmt, ParseError> {
        let name = self
            .consume(TokenKind::Identifier, "variable name")?
            .lexeme
            .clone();
        let declared_type = if self.matches(TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.consume(TokenKind::Assign, "=")?;
        let initializer_start = self.peek().clone();
        let value = self.expression()?;
        let initializer_end = self.previous().clone();
        self.consume_statement_terminator("; after let statement", beginner)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Let {
            name,
            declared_type,
            value,
            span: Self::span_between(&start, &end),
            initializer_span: Self::span_between(&initializer_start, &initializer_end),
        })
    }

    fn print_statement(&mut self, beginner: bool, start: Token) -> Result<Stmt, ParseError> {
        let value = self.expression()?;
        self.consume_statement_terminator("; after print statement", beginner)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Print {
            value,
            span: Self::span_between(&start, &end),
        })
    }

    fn return_statement(&mut self, beginner: bool, start: Token) -> Result<Stmt, ParseError> {
        let value = self.expression()?;
        self.consume_statement_terminator("; after return statement", beginner)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Return {
            value,
            span: Self::span_between(&start, &end),
        })
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        let condition_start = self.peek().clone();
        let condition = self.expression()?;
        let condition_span = Self::span_between(&condition_start, &self.previous_statement_end());
        self.matches(TokenKind::Then);
        self.consume_newlines();
        let then_branch = self.block()?;
        self.consume_newlines();
        let else_branch = if self.matches(TokenKind::Else) {
            self.consume_newlines();
            self.block()?
        } else {
            Vec::new()
        };
        Ok(Stmt::If {
            condition,
            condition_span,
            then_branch,
            else_branch,
        })
    }

    fn while_statement(&mut self) -> Result<Stmt, ParseError> {
        let condition = self.expression()?;
        self.consume_newlines();
        let body = self.block()?;
        Ok(Stmt::While { condition, body })
    }

    fn loop_statement(&mut self) -> Result<Stmt, ParseError> {
        self.consume_newlines();
        let body = self.block()?;
        Ok(Stmt::Loop { body })
    }

    fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.nested(Self::block_body)
    }

    fn block_body(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_layout_separators();
        let mut statements = Vec::new();
        while !self.is_at_end() && !self.check(TokenKind::End) {
            self.consume_layout_separators();
            if self.check(TokenKind::End) || self.is_at_end() {
                break;
            }
            statements.push(self.declaration_or_statement()?);
        }
        self.consume(TokenKind::End, "block end TAMAT or }")?;
        Ok(statements)
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        if self.matches(TokenKind::TypeI32) {
            return Ok(Type::I32);
        }
        if self.matches(TokenKind::TypeI64) {
            return Ok(Type::I64);
        }
        if self.matches(TokenKind::TypeU16) {
            return Ok(Type::U16);
        }
        if self.matches(TokenKind::TypeU32) {
            return Ok(Type::U32);
        }
        if self.matches(TokenKind::TypeI8) {
            return Ok(Type::I8);
        }
        if self.matches(TokenKind::TypeI16) {
            return Ok(Type::I16);
        }
        if self.matches(TokenKind::TypeU8) {
            return Ok(Type::U8);
        }
        if self.matches(TokenKind::TypeU64) {
            return Ok(Type::U64);
        }
        if self.matches(TokenKind::TypeF32) {
            return Ok(Type::F32);
        }
        if self.matches(TokenKind::TypeF64) {
            return Ok(Type::F64);
        }
        if self.matches(TokenKind::TypeBool) {
            return Ok(Type::Bool);
        }
        if self.matches(TokenKind::TypeStr) {
            if self.matches(TokenKind::LeftBracket) {
                // Owned text `STR[N]`: only an integer literal is a valid
                // capacity; anything else is encoded as 0 and rejected by
                // the gate (`TextCapacityInvalid`).
                let capacity = if self.check(TokenKind::Integer) {
                    let literal = self.advance().lexeme.clone();
                    literal.parse::<u32>().unwrap_or(u32::MAX)
                } else {
                    while !self.check(TokenKind::RightBracket) && !self.is_at_end() {
                        self.advance();
                    }
                    0
                };
                self.consume(TokenKind::RightBracket, "']' after text capacity")?;
                return Ok(Type::OwnedText { capacity });
            }
            return Ok(Type::String);
        }
        if self.matches(TokenKind::Ptr) {
            self.consume(TokenKind::Less, "< after PTR")?;
            let inner = self.parse_type()?;
            self.consume(TokenKind::Greater, "> after pointer type")?;
            return Ok(Type::Pointer(Box::new(inner)));
        }
        // Core Memory Model:
        // - []T      = slice type
        // - [T; N]   = fixed array type
        if self.matches(TokenKind::LeftBracket) {
            if self.matches(TokenKind::RightBracket) {
                let element = self.parse_type()?;
                return Ok(Type::Slice {
                    element: Box::new(element),
                });
            }

            let element = self.parse_type()?;
            self.consume(TokenKind::Semicolon, "';' after fixed array element type")?;
            let len_text = self
                .consume(TokenKind::Integer, "fixed array length")?
                .lexeme
                .clone();
            let len = len_text
                .parse::<usize>()
                .map_err(|_| ParseError::Expected {
                    expected: "fixed array length".to_string(),
                    found: len_text.clone(),
                    line: self.previous().line,
                    column: self.previous().column,
                })?;
            self.consume(TokenKind::RightBracket, "']' after fixed array type")?;
            return Ok(Type::Array {
                element: Box::new(element),
                len,
            });
        }
        // Ketuk 1: Core Memory Model — Buffer syntax: Buffer<T> or Buffer<T, N>
        if self.matches(TokenKind::Buffer) {
            self.consume(TokenKind::Less, "'<' after 'Buffer'")?;
            let element = self.parse_type()?;
            // Optional capacity: Buffer<f32, 1024>
            let _capacity = if self.matches(TokenKind::Comma) {
                let cap_tok = self.consume(TokenKind::Integer, "capacity integer after comma")?;
                cap_tok.lexeme.parse::<i64>().unwrap_or(0)
            } else {
                0 // unknown capacity — runtime enforcement only
            };
            self.consume(TokenKind::Greater, "'>' after Buffer type")?;
            return Ok(Type::Buffer {
                element: Box::new(element),
            });
        }
        // Ketuk 2: Result type syntax: Result<T, E>
        if self.matches(TokenKind::Result) {
            self.consume(TokenKind::Less, "'<' after 'Result'")?;
            let ok = self.parse_type()?;
            self.consume(TokenKind::Comma, "',' between Ok and Err types")?;
            let err = self.parse_type()?;
            self.consume_type_close("'>' after Result type")?;
            return Ok(Type::Result {
                ok: Box::new(ok),
                err: Box::new(err),
            });
        }
        // Option type syntax: Option<T>. Option is currently accepted as a
        // canonical identifier so lexer vocabulary can remain backward-safe.
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "Option" {
            self.advance();
            self.consume(TokenKind::Less, "'<' after 'Option'")?;
            let some = self.parse_type()?;
            self.consume_type_close("'>' after Option type")?;
            return Ok(Type::Option {
                some: Box::new(some),
            });
        }
        // Ketuk 3: File Handle ABI — Opaque types
        if self.matches(TokenKind::FileHandle) {
            return Ok(Type::Opaque {
                name: "FileHandle".to_string(),
            });
        }
        // Pintu<T, U, V> — SPSC channel with type-level capability
        if self.matches(TokenKind::Channel) {
            self.consume(TokenKind::Less, "'<' after 'Pintu'")?;
            let from = self
                .consume(TokenKind::Identifier, "sender Kotak name")?
                .lexeme
                .clone();
            self.consume(TokenKind::Comma, "',' after sender")?;
            let to = self
                .consume(TokenKind::Identifier, "receiver Kotak name")?
                .lexeme
                .clone();
            self.consume(TokenKind::Comma, "',' after receiver")?;
            // Message type may be a primitive keyword (I64, etc.) or a named
            // type (struct/enum identifier). We capture its lexeme either way.
            // B.1 runtime only supports I64 messages; other message types parse
            // and type-check but have no channel runtime backend yet.
            let message_type = if self.check(TokenKind::Identifier) {
                self.advance().lexeme.clone()
            } else {
                // Accept a primitive type keyword as the message type.
                let tok = self.advance();
                tok.lexeme.clone()
            };
            self.consume(TokenKind::Greater, "'>' after message type")?;
            return Ok(Type::Channel {
                from,
                to,
                message_type,
            });
        }
        // User-defined named type (struct/enum) — any bare identifier.
        if self.check(TokenKind::Identifier) {
            let name = self.advance().lexeme.clone();
            if self.matches(TokenKind::Less) {
                let mut args = vec![self.parse_type()?];
                while self.matches(TokenKind::Comma) {
                    args.push(self.parse_type()?);
                }
                self.consume_type_close("'>' after type arguments")?;
                return Ok(Type::Generic { name, args });
            }
            return Ok(Type::Named(name));
        }
        let t = self.peek();
        Err(ParseError::Expected {
            expected: "type".to_string(),
            found: t.lexeme.clone(),
            line: t.line,
            column: t.column,
        })
    }

    fn expression(&mut self) -> Result<Expr, ParseError> {
        self.nested(Self::logical_or)
    }

    fn logical_or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.logical_and()?;
        while self.matches(TokenKind::Or) {
            let right = self.logical_and()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Or,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn logical_and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bit_or()?;
        while self.matches(TokenKind::And) {
            let right = self.bit_or()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::And,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn bit_or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bit_xor()?;
        while self.matches(TokenKind::BitOr) {
            let right = self.bit_xor()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::BitOr,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    // Bitwise XOR binds tighter than `|` and looser than `&` (C-like):
    //   & > ^ > |
    fn bit_xor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.bit_and()?;
        while self.matches(TokenKind::BitXor) {
            let right = self.bit_and()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::BitXor,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn bit_and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.equality()?;
        while self.matches(TokenKind::BitAnd) {
            let right = self.equality()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::BitAnd,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn equality(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.comparison()?;
        while self.matches(TokenKind::EqualEqual) || self.matches(TokenKind::BangEqual) {
            let op = match self.previous().kind {
                TokenKind::EqualEqual => BinaryOp::Equal,
                TokenKind::BangEqual => BinaryOp::NotEqual,
                _ => unreachable!(),
            };
            let right = self.comparison()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn comparison(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.shift()?;
        while self.matches(TokenKind::Greater)
            || self.matches(TokenKind::GreaterEqual)
            || self.matches(TokenKind::Less)
            || self.matches(TokenKind::LessEqual)
        {
            let op = match self.previous().kind {
                TokenKind::Greater => BinaryOp::Greater,
                TokenKind::GreaterEqual => BinaryOp::GreaterEqual,
                TokenKind::Less => BinaryOp::Less,
                TokenKind::LessEqual => BinaryOp::LessEqual,
                _ => unreachable!(),
            };
            let right = self.shift()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn shift(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.term()?;
        while self.matches(TokenKind::ShiftL) || self.matches(TokenKind::ShiftR) {
            let op = match self.previous().kind {
                TokenKind::ShiftL => BinaryOp::ShiftLeft,
                TokenKind::ShiftR => BinaryOp::ShiftRight,
                _ => unreachable!(),
            };
            let right = self.term()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.factor()?;
        while self.matches(TokenKind::Plus) || self.matches(TokenKind::Minus) {
            let op = if self.previous().kind == TokenKind::Plus {
                BinaryOp::Add
            } else {
                BinaryOp::Subtract
            };
            let right = self.factor()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.check(TokenKind::Minus)
            && self
                .tokens
                .get(self.current + 1)
                .map_or(false, |t| t.kind == TokenKind::TypedInteger)
        {
            // `-128i8`: fold the sign into the literal so its own range is checked.
            self.advance();
            self.advance();
            return self.typed_integer(true);
        }
        if self.check(TokenKind::Minus)
            && self
                .tokens
                .get(self.current + 1)
                .map_or(false, |t| t.kind == TokenKind::Float)
        {
            // `-0.0`: fold the sign into the literal so signed zero is exact.
            self.advance();
            self.advance();
            return self.float_literal(true);
        }
        if self.matches(TokenKind::Minus) {
            let operand = self.nested(Self::unary)?;
            Ok(Expr::Unary {
                op: "-".to_string(),
                operand: Box::new(operand),
            })
        } else if self.matches(TokenKind::Bang) {
            let operand = self.nested(Self::unary)?;
            Ok(Expr::Unary {
                op: "!".to_string(),
                operand: Box::new(operand),
            })
        } else {
            let expr = self.primary()?;
            self.parse_postfix(expr)
        }
    }

    /// `expr as Type` binds tighter than `*` and looser than unary operators.
    fn cast(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.unary()?;
        while self.matches(TokenKind::As) {
            let target = self.parse_type()?;
            expr = Expr::Cast {
                expr: Box::new(expr),
                target,
            };
        }
        Ok(expr)
    }

    fn factor(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.cast()?;
        while self.matches(TokenKind::Star)
            || self.matches(TokenKind::Slash)
            || self.matches(TokenKind::Modulo)
        {
            let op = if self.previous().kind == TokenKind::Star {
                BinaryOp::Multiply
            } else if self.previous().kind == TokenKind::Slash {
                BinaryOp::Divide
            } else {
                BinaryOp::Modulo
            };
            let right = self.cast()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    /// Apply trailing postfix operators (`.field`) to an already-parsed
    /// expression. `primary()` consumes the first postfix level on identifiers
    /// (`a.b`, `buat()`); this loop handles subsequent levels so chains like
    /// `a.b.c` and field access on call results (`buat().x`) parse.
    fn parse_postfix(&mut self, mut expr: Expr) -> Result<Expr, ParseError> {
        while self.check(TokenKind::Dot) {
            self.advance(); // consume '.'
            let member = self.consume_member_name("field name after '.'")?;
            if self.check(TokenKind::LeftParen) {
                // Method calls on an expression result are not supported yet:
                // Expr::MethodCall carries a name, not an expression.
                return Err(ParseError::Expected {
                    expected: "field access (method calls on call results are not yet supported)"
                        .to_string(),
                    found: self.peek().lexeme.clone(),
                    line: self.peek().line,
                    column: self.peek().column,
                });
            }
            expr = Expr::FieldAccess {
                base: Box::new(expr),
                field: member,
            };
        }
        Ok(expr)
    }

    /// Lookahead for `Channel :: baru` at the current position (does not
    /// consume). `::` is two `:` tokens. Used to disambiguate a channel-create
    /// expression from the `Channel<...>` type position.
    fn peek_channel_baru(&self) -> bool {
        let t = |i: usize| self.tokens.get(self.current + i).map(|x| &x.kind);
        t(0) == Some(&TokenKind::Channel)
            && t(1) == Some(&TokenKind::Colon)
            && t(2) == Some(&TokenKind::Colon)
            && self.tokens.get(self.current + 3).map_or(false, |x| {
                x.kind == TokenKind::Identifier && x.lexeme == "baru"
            })
    }

    /// Build a typed integer literal from the just-consumed `TypedInteger` token.
    fn typed_integer(&mut self, negative: bool) -> Result<Expr, ParseError> {
        let token = self.previous();
        let invalid = || ParseError::InvalidInteger {
            literal: token.lexeme.clone(),
            line: token.line,
            column: token.column,
        };
        let split = token.lexeme.find(['i', 'u']).ok_or_else(invalid)?;
        let (digits, suffix) = token.lexeme.split_at(split);
        let magnitude = digits.parse::<u64>().map_err(|_| invalid())? as i128;
        let ty = match suffix {
            "i8" => Type::I8,
            "i16" => Type::I16,
            "i32" => Type::I32,
            "i64" => Type::I64,
            "u8" => Type::U8,
            "u16" => Type::U16,
            "u32" => Type::U32,
            "u64" => Type::U64,
            _ => return Err(invalid()),
        };
        let value = if negative { -magnitude } else { magnitude };
        Ok(Expr::TypedInteger { value, ty })
    }

    /// Build a decimal literal from the just-consumed `Float` token. Unsuffixed
    /// literals are `F64`. The decimal text is converted directly to the target
    /// binary format (round-to-nearest, ties-to-even), never via `F64` for `F32`.
    fn float_literal(&mut self, negative: bool) -> Result<Expr, ParseError> {
        let token = self.previous();
        let (text, ty) = match token.lexeme.strip_suffix("f32") {
            Some(text) => (text, Type::F32),
            None => (
                token.lexeme.strip_suffix("f64").unwrap_or(&token.lexeme),
                Type::F64,
            ),
        };
        let invalid = || ParseError::InvalidInteger {
            literal: token.lexeme.clone(),
            line: token.line,
            column: token.column,
        };
        let bits = match ty {
            Type::F32 => {
                let value = text.parse::<f32>().map_err(|_| invalid())?;
                u64::from((if negative { -value } else { value }).to_bits())
            }
            _ => {
                let value = text.parse::<f64>().map_err(|_| invalid())?;
                (if negative { -value } else { value }).to_bits()
            }
        };
        Ok(Expr::Float { bits, ty })
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        if self.matches(TokenKind::Float) {
            return self.float_literal(false);
        }
        if self.matches(TokenKind::TypedInteger) {
            return self.typed_integer(false);
        }
        if self.matches(TokenKind::Integer) {
            let token = self.previous();
            let value = token
                .lexeme
                .parse::<i64>()
                .map_err(|_| ParseError::InvalidInteger {
                    literal: token.lexeme.clone(),
                    line: token.line,
                    column: token.column,
                })?;
            return Ok(Expr::Integer(value));
        }
        if self.matches(TokenKind::True) {
            return Ok(Expr::Boolean(true));
        }
        if self.matches(TokenKind::False) {
            return Ok(Expr::Boolean(false));
        }
        if self.matches(TokenKind::StringLiteral) {
            return Ok(Expr::StringLiteral(self.previous().lexeme.clone()));
        }
        // Channel::baru(capacity) — create a channel, returns a handle.
        // `Channel` is a keyword (also used as a type); here in expression
        // position it must be followed by `::baru(<capacity>)`.
        if self.check(TokenKind::Channel) {
            // Lookahead: Channel :: baru ( ... )  — only treat as creation when
            // the `::baru` path follows, so the type position is unaffected.
            let is_create = self.peek_channel_baru();
            if is_create {
                self.advance(); // Channel
                self.advance(); // first ':'
                self.advance(); // second ':'
                self.advance(); // baru (identifier)
                self.consume(TokenKind::LeftParen, "'(' after Channel::baru")?;
                let capacity = self.expression()?;
                self.consume(TokenKind::RightParen, "')' after channel capacity")?;
                return Ok(Expr::ChannelCreate {
                    capacity: Box::new(capacity),
                });
            }
        }
        // Spawn — lahirkan KotakName()
        if self.matches(TokenKind::Spawn) {
            let actor_name = self
                .consume(TokenKind::Identifier, "Kotak name after 'lahirkan'")?
                .lexeme
                .clone();
            self.consume(TokenKind::LeftParen, "'(' after Kotak name")?;
            let mut args = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    args.push(self.expression()?);
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(TokenKind::RightParen, "')' after lahirkan args")?;
            return Ok(Expr::Spawn { actor_name, args });
        }
        // Join — join ActorName
        if self.matches(TokenKind::Join) {
            let actor_name = self
                .consume(TokenKind::Identifier, "Actor name after 'join'")?
                .lexeme
                .clone();
            return Ok(Expr::Join { actor_name });
        }
        // Yield — yield control to scheduler
        if self.matches(TokenKind::Yield) {
            self.consume(TokenKind::LeftParen, "'(' after 'yield'")?;
            self.consume(TokenKind::RightParen, "')' after 'yield'")?;
            return Ok(Expr::Yield);
        }
        // Sleep — sleep(duration_ms)
        if self.matches(TokenKind::Sleep) {
            self.consume(TokenKind::LeftParen, "'(' after 'sleep'")?;
            let duration_ms = self.expression()?;
            self.consume(TokenKind::RightParen, "')' after sleep duration")?;
            return Ok(Expr::Sleep {
                duration_ms: Box::new(duration_ms),
            });
        }
        // Ketuk 2: Ok(value) and Err(value) result constructors
        if self.matches(TokenKind::Ok) {
            self.consume(TokenKind::LeftParen, "'(' after 'Ok'")?;
            let value = self.expression()?;
            self.consume(TokenKind::RightParen, "')' after Ok value")?;
            return Ok(Expr::Ok {
                value: Box::new(value),
            });
        }
        if self.matches(TokenKind::Err) {
            self.consume(TokenKind::LeftParen, "'(' after 'Err'")?;
            let value = self.expression()?;
            self.consume(TokenKind::RightParen, "')' after Err value")?;
            return Ok(Expr::Err {
                value: Box::new(value),
            });
        }
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "Some" {
            self.advance();
            self.consume(TokenKind::LeftParen, "'(' after 'Some'")?;
            let value = self.expression()?;
            self.consume(TokenKind::RightParen, "')' after Some value")?;
            return Ok(Expr::Some {
                value: Box::new(value),
            });
        }
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "None" {
            self.advance();
            return Ok(Expr::None);
        }
        // Collections Foundation Stage 0: fixed array literal expression.
        // Type context remains handled by parse_type(): []T and [T; N].
        // Expression context handles: [a, b, c]
        if self.matches(TokenKind::LeftBracket) {
            let mut elements = Vec::new();
            let mut element_spans = Vec::new();

            if !self.check(TokenKind::RightBracket) {
                loop {
                    let element_start = self.peek().clone();
                    elements.push(self.expression()?);
                    let element_end = self.previous().clone();
                    element_spans.push(Self::span_between(&element_start, &element_end));
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }

                    // Optional trailing comma: [1, 2, 3,]
                    if self.check(TokenKind::RightBracket) {
                        break;
                    }
                }
            }

            self.consume(TokenKind::RightBracket, "']' after array literal")?;
            return Ok(Expr::ArrayLiteral {
                elements,
                element_spans,
            });
        }

        if self.matches(TokenKind::Identifier) {
            let name = self.previous().lexeme.clone();
            // Enum variant path: `Enum::Variant` (two `:` tokens; no `::` token).
            if self.check(TokenKind::Colon)
                && self
                    .tokens
                    .get(self.current + 1)
                    .map_or(false, |t| t.kind == TokenKind::Colon)
            {
                self.advance(); // first ':'
                self.advance(); // second ':'
                let variant = self
                    .consume(TokenKind::Identifier, "variant name after '::'")?
                    .lexeme
                    .clone();
                if self.check(TokenKind::LeftParen) {
                    let start = self.previous().clone();
                    self.advance(); // consume '('
                    let mut args = Vec::new();
                    if !self.check(TokenKind::RightParen) {
                        loop {
                            args.push(self.expression()?);
                            if !self.matches(TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.consume(TokenKind::RightParen, ") after variant arguments")?;
                    let end = self.previous().clone();
                    return Ok(Expr::EnumConstruct {
                        enum_name: name,
                        variant,
                        args,
                        span: Self::span_between(&start, &end),
                    });
                }
                return Ok(Expr::EnumVariant {
                    enum_name: name,
                    variant,
                });
            }
            // Check if followed by '(' → function or struct constructor call
            if self.check(TokenKind::LeftParen) {
                let call_start = self.previous().clone();
                self.advance(); // consume '('
                let mut args = Vec::new();
                let mut arg_spans = Vec::new();
                if !self.check(TokenKind::RightParen) {
                    loop {
                        let arg_start = self.peek().clone();
                        args.push(self.expression()?);
                        let arg_end = self.previous().clone();
                        arg_spans.push(Self::span_between(&arg_start, &arg_end));
                        if !self.matches(TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let close = self
                    .consume(TokenKind::RightParen, "')' after arguments")?
                    .clone();
                return Ok(Expr::Call {
                    callee: Box::new(Expr::Variable(name)),
                    args,
                    span: Self::span_between(&call_start, &close),
                    arg_spans,
                });
            }
            // Ketuk 1: Check if followed by '[' → buffer/slice indexing
            if self.check(TokenKind::LeftBracket) {
                self.advance(); // consume '['
                let index = self.expression()?;
                self.consume(TokenKind::RightBracket, "']' after index")?;
                return Ok(Expr::Index {
                    base: Box::new(Expr::Variable(name)),
                    index: Box::new(index),
                });
            }
            // Ketuk 3: Check if followed by '.' → qualified call, channel
            // method, or field access. Accumulate the full dotted chain first,
            // then decide based on what follows:
            //   a.b.c(args)   -> QualifiedCall{ module: "a.b", function: "c" }
            //   a.method(args)-> (len 2) channel method or single-seg qualified call
            //   a.b.c         -> nested FieldAccess chain (no '(' -> struct fields)
            // h.read(1024), pintu.hantar(val) stay in the len-2 case.
            if self.check(TokenKind::Dot) {
                let mut segments: Vec<String> = vec![name.clone()];
                while self.matches(TokenKind::Dot) {
                    let seg = self.consume_member_name("field or method name after '.'")?;
                    segments.push(seg);
                    if !self.check(TokenKind::Dot) {
                        break;
                    }
                }
                // No call follows -> field-access chain (preserves `obj.field`).
                if !self.check(TokenKind::LeftParen) {
                    let mut expr = Expr::Variable(segments[0].clone());
                    for field in segments.iter().skip(1) {
                        expr = Expr::FieldAccess {
                            base: Box::new(expr),
                            field: field.clone(),
                        };
                    }
                    return Ok(expr);
                }
                // A call follows: last segment is the function name; any
                // preceding segments form the (possibly dotted) module path.
                let function = segments.last().unwrap().clone();
                if segments.len() == 2 {
                    // Single-segment base: unchanged channel-method / qualified-call.
                    let method = function;
                    self.consume(TokenKind::LeftParen, "'(' after method name")?;
                    if method == "send" {
                        let value = self.expression()?;
                        self.consume(TokenKind::RightParen, "')' after send value")?;
                        return Ok(Expr::Send {
                            channel_name: name,
                            value: Box::new(value),
                        });
                    }
                    if method == "recv" {
                        self.consume(TokenKind::RightParen, "')' after recv'")?;
                        return Ok(Expr::Recv { channel_name: name });
                    }
                    if method == "try_send" {
                        let value = self.expression()?;
                        self.consume(TokenKind::RightParen, "')' after try_send value")?;
                        return Ok(Expr::TrySend {
                            channel_name: name,
                            value: Box::new(value),
                        });
                    }
                    if method == "try_recv" {
                        self.consume(TokenKind::RightParen, "')' after try_recv'")?;
                        return Ok(Expr::TryRecv { channel_name: name });
                    }
                    if method == "timeout_recv" {
                        let timeout_ms = self.expression()?;
                        self.consume(TokenKind::RightParen, "')' after timeout_recv'")?;
                        return Ok(Expr::TimeoutRecv {
                            channel_name: name,
                            timeout_ms: Box::new(timeout_ms),
                        });
                    }
                    let mut args = Vec::new();
                    if !self.check(TokenKind::RightParen) {
                        loop {
                            args.push(self.expression()?);
                            if !self.matches(TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.consume(TokenKind::RightParen, "')' after method args")?;
                    return Ok(Expr::QualifiedCall {
                        module: name,
                        function: method,
                        args,
                    });
                }
                // Multi-segment dotted module path, e.g. `core.math.abs_i64(...)`.
                self.consume(TokenKind::LeftParen, "'(' after qualified call")?;
                let mut args = Vec::new();
                if !self.check(TokenKind::RightParen) {
                    loop {
                        args.push(self.expression()?);
                        if !self.matches(TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.consume(TokenKind::RightParen, "')' after qualified-call args")?;
                let module = segments[..segments.len() - 1].join(".");
                return Ok(Expr::QualifiedCall {
                    module,
                    function,
                    args,
                });
            }
            return Ok(Expr::Variable(name));
        }
        if self.matches(TokenKind::Address) {
            let value = self.consume_integer_literal("literal after addr")?;
            return Ok(Expr::AddressOfLiteral(value));
        }
        if self.matches(TokenKind::LeftParen) {
            let expr = self.expression()?;
            self.consume(TokenKind::RightParen, ")")?;
            return Ok(Expr::Grouped(Box::new(expr)));
        }
        // Fallback: a word-like keyword used as a namespaced base, e.g. the gate
        // domain in `HW.GPIO`. Only fires when immediately followed by `.` (member
        // access); bare keywords in expression position still error. The trailing
        // `.field` is handled by the postfix loop in `unary()`.
        {
            let word_like = self
                .peek()
                .lexeme
                .chars()
                .next()
                .map_or(false, |ch| ch.is_alphabetic() || ch == '_');
            let next_is_dot = self
                .tokens
                .get(self.current + 1)
                .map_or(false, |t| t.kind == TokenKind::Dot);
            if word_like && next_is_dot {
                let name = self.advance().lexeme.clone();
                return Ok(Expr::Variable(name));
            }
        }
        let t = self.peek();
        Err(ParseError::Unexpected {
            found: t.lexeme.clone(),
            line: t.line,
            column: t.column,
        })
    }

    fn consume_integer_literal(&mut self, expected: &str) -> Result<i64, ParseError> {
        let token = self.consume(TokenKind::Integer, expected)?.clone();
        token
            .lexeme
            .parse::<i64>()
            .map_err(|_| ParseError::InvalidInteger {
                literal: token.lexeme.clone(),
                line: token.line,
                column: token.column,
            })
    }

    fn consume_layout_separators(&mut self) {
        loop {
            let before = self.current;
            self.consume_optional_semicolons();
            while self.matches(TokenKind::Newline) {}
            if self.current == before {
                break;
            }
        }
    }

    fn consume_optional_semicolons(&mut self) {
        while self.matches(TokenKind::Semicolon) {}
    }

    fn consume_newlines(&mut self) {
        while self.matches(TokenKind::Newline) {}
    }

    fn consume_trailing_layout(&mut self) {
        self.consume_layout_separators();
    }

    fn consume_statement_terminator(
        &mut self,
        expected: &str,
        allow_newline: bool,
    ) -> Result<(), ParseError> {
        if self.matches(TokenKind::Semicolon) {
            self.consume_layout_separators();
            return Ok(());
        }
        if allow_newline
            && (self.matches(TokenKind::Newline)
                || self.check(TokenKind::End)
                || self.check(TokenKind::Else)
                || self.check(TokenKind::Eof))
        {
            self.consume_layout_separators();
            return Ok(());
        }
        self.consume(TokenKind::Semicolon, expected)?;
        self.consume_layout_separators();
        Ok(())
    }

    fn allows_beginner_line_terminator(&self, lexeme: &str) -> bool {
        self.critical_depth == 0 && matches!(lexeme, "BINA" | "CREATE" | "PAPAR" | "PULANG")
    }

    fn allows_control_flow_line_terminator(&self, lexeme: &str) -> bool {
        self.critical_depth == 0
            && (lexeme.eq_ignore_ascii_case("henti") || lexeme.eq_ignore_ascii_case("langkau"))
    }

    fn matches(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume(&mut self, kind: TokenKind, expected: &str) -> Result<&Token, ParseError> {
        if self.check(kind) {
            return Ok(self.advance());
        }
        let t = self.peek();
        Err(ParseError::Expected {
            expected: expected.to_string(),
            found: t.lexeme.clone(),
            line: t.line,
            column: t.column,
        })
    }

    fn check(&self, kind: TokenKind) -> bool {
        self.peek().kind == kind
    }
    /// Consume a member/field name after `.`. Field names can collide with
    /// keywords (e.g. gate refs `Net.Send`, `Storage.Baca`); accept any
    /// word-like token (identifier or keyword) but reject punctuation and
    /// numeric/string literals.
    fn consume_member_name(&mut self, ctx: &str) -> Result<String, ParseError> {
        let is_ident = self.check(TokenKind::Identifier);
        let lexeme = self.peek().lexeme.clone();
        let word_like = is_ident
            || lexeme
                .chars()
                .next()
                .map_or(false, |ch| ch.is_alphabetic() || ch == '_');
        if word_like {
            Ok(self.advance().lexeme.clone())
        } else {
            let (line, column) = (self.peek().line, self.peek().column);
            Err(ParseError::Expected {
                expected: ctx.to_string(),
                found: lexeme,
                line,
                column,
            })
        }
    }

    fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }
    fn is_at_end(&self) -> bool {
        self.peek().kind == TokenKind::Eof
    }
    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }
    /// The last consumed token. Before the first consume there is none; the
    /// first token stands in so diagnostics always have a valid span. Total:
    /// never panics for a token stream produced by `Lexer` (which always ends
    /// in `Eof`).
    fn previous(&self) -> &Token {
        &self.tokens[self.current.saturating_sub(1)]
    }
}

#[cfg(test)]
mod tests {
    use super::Parser;
    use crate::lexer::{Lexer, Lexicon, Token, TokenKind};
    use std::path::Path;

    fn parse_source(source: &str) -> Result<(), String> {
        let lexicon =
            Lexicon::from_path(Path::new("dict/core_map.json")).map_err(|e| e.to_string())?;
        let tokens = Lexer::new(source, &lexicon)
            .tokenize()
            .map_err(|e| e.to_string())?;
        Parser::new(tokens)
            .parse()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    #[test]
    fn accepts_beginner_newline_separators_and_trailing_eof_layout() {
        let source = "MULA\nBINA x = 1\nPAPAR x\nTAMAT\n\n\t  \r\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_if_then_block_start_on_following_line() {
        let source = "MULA\nBINA x = 1\nJIKA x > 0 MAKA\nMULA\nPAPAR x\nTAMAT\nMELAINKAN\nMULA\nPAPAR 0\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn keeps_expert_let_semicolon_mandatory() {
        let source = "{\nlet x = 1\n}\n";
        assert!(parse_source(source).is_err());
    }

    #[test]
    fn keeps_critical_hardware_zone_statements_semicolon_mandatory() {
        let source = "MULA\nZON_PERKAKASAN MULA\nBINA gpio_addr: I32 = addr 65280\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_err());

        let strict_source =
            "MULA\nZON_PERKAKASAN MULA\nBINA gpio_addr: I32 = addr 65280;\nPAPAR gpio_addr;\nTAMAT\nTAMAT\n";
        assert!(
            parse_source(strict_source).is_ok(),
            "{:?}",
            parse_source(strict_source)
        );
    }

    #[test]
    fn accepts_duplicate_blank_lines_crlf_and_extra_semicolons() {
        let source = "MULA\r\n\r\n;;\r\nBINA x = 1\r\n\r\nPAPAR x\r\n;;\r\nTAMAT\r\n\r\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_else_block_start_after_blank_line() {
        let source = "MULA\nBINA x = 0\nJIKA x > 1 MAKA\nMULA\nPAPAR x\nTAMAT\nMELAINKAN\n\nMULA\nPAPAR 0\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_split_control_flow_and_logic_group_operators() {
        let source = "MULA\nBINA x = 0\nSELAGI x < 3 DAN benar MULA\nPAPAR x\nHENTI\nTAMAT\nULANG MULA\nLANGKAU\nTAMAT\nBINA y = (1 << 2) | 1 & 3\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    // F-FUZZ-001 (A24-3): `previous()` must be total before the first consume.
    fn eof_only_parser() -> Parser {
        Parser::new(vec![Token::new(TokenKind::Eof, "", 1, 1)])
    }

    #[test]
    fn previous_before_first_consume_returns_first_token() {
        let parser = eof_only_parser();
        assert_eq!(parser.previous().kind, TokenKind::Eof);
    }

    #[test]
    fn advance_at_end_without_consuming_does_not_panic() {
        let mut parser = eof_only_parser();
        assert_eq!(parser.advance().kind, TokenKind::Eof);
    }

    #[test]
    fn previous_statement_end_at_start_does_not_panic() {
        let parser = eof_only_parser();
        assert_eq!(parser.previous_statement_end().kind, TokenKind::Eof);
    }
}
