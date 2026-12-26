//! Declaration grammar: parse() entry plus struct, enum, extern, use, hardware, test and function items. Statement and expression rules stay in siblings; new item kinds are added here.
use super::*;

impl Parser {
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

    pub(super) fn declaration_or_statement(&mut self) -> Result<Stmt, ParseError> {
        // `public` marks the following function, struct, enum or constant as exported.
        if self.matches(TokenKind::Public) {
            if self.matches(TokenKind::Fn) {
                return self.function_definition(true);
            }
            if self.check(TokenKind::Struct) {
                return self.struct_declaration(true);
            }
            if self.check(TokenKind::Enum) {
                let mut declaration = self.enum_declaration()?;
                if let Stmt::EnumDecl { is_public, .. } | Stmt::GenericEnumDecl { is_public, .. } =
                    &mut declaration
                {
                    *is_public = true;
                }
                return Ok(declaration);
            }
            if self.matches(TokenKind::Const) {
                return self.const_declaration(true);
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
        if self.matches(TokenKind::Const) {
            return self.const_declaration(false);
        }
        if self.check(TokenKind::Struct) {
            return self.struct_declaration(false);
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

    fn const_declaration(&mut self, is_public: bool) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let name = self.binding_name("constant name")?;
        self.consume(TokenKind::Colon, "':' after constant name")?;
        let ty = self.parse_type()?;
        self.consume(TokenKind::Assign, "= after constant name")?;
        let value = self.expression()?;
        self.consume_statement_terminator("; after const declaration", false)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Const {
            name: name.lexeme,
            ty,
            value,
            is_public,
            span: Self::span_between(&start, &end),
        })
    }

    fn struct_declaration(&mut self, is_public: bool) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'struct'
        let name = self
            .consume(TokenKind::Identifier, "struct name")?
            .lexeme
            .clone();
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_newlines();
        let mut fields = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let field_start = self.consume(TokenKind::Identifier, "field name")?.clone();
            let field_name = field_start.lexeme.clone();
            self.consume(TokenKind::Colon, ": after field name")?;
            let ty = self.parse_type()?;
            let field_end = self.previous().clone();
            fields.push(Param {
                name: field_name,
                ty,
                mode: ParamMode::Let,
                span: Self::span_between(&field_start, &field_end),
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
            is_public,
        })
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
            let variant_start = self.consume(TokenKind::Identifier, "variant name")?.clone();
            self.consume_statement_terminator("; after variant", false)?;
            variants.push(GenericVariant {
                name: variant_start.lexeme.clone(),
                payload: vec![],
                span: Self::span_between(&variant_start, &variant_start),
            });
            self.consume_newlines();
        }
        let end = self
            .consume(TokenKind::End, "block end TAMAT or }")?
            .clone();
        Ok(Stmt::EnumDecl {
            name,
            variants,
            is_public: false,
            span: Self::span_between(&start, &end),
        })
    }

    /// Body of `enum Name<T> begin Variant(T); Other; end` (GN-1, GN-2).
    fn generic_enum_body(
        &mut self,
        name: String,
        type_params: Vec<GenericParam>,
        start: &Token,
        name_token: &Token,
    ) -> Result<Stmt, ParseError> {
        self.consume(TokenKind::Start, "block start MULA or {")?;
        self.consume_newlines();
        let mut variants = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let variant_start = self.consume(TokenKind::Identifier, "variant name")?.clone();
            let payload = if self.matches(TokenKind::LeftParen) {
                let payload = vec![self.parse_type()?];
                self.consume(TokenKind::RightParen, ") after variant payload type")?;
                payload
            } else {
                vec![]
            };
            let variant_end = self.previous().clone();
            variants.push(GenericVariant {
                name: variant_start.lexeme.clone(),
                payload,
                span: Self::span_between(&variant_start, &variant_end),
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
            is_public: false,
        })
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
            let name = self.binding_name("function name")?.lexeme.clone();
            self.consume(TokenKind::LeftParen, "( after function name")?;
            let mut params = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    let param_start = self.binding_name("parameter name")?.clone();
                    let param_name = param_start.lexeme.clone();
                    self.consume(TokenKind::Colon, ": after parameter name")?;
                    let ty = self.parse_type()?;
                    let param_end = self.previous().clone();
                    params.push(Param {
                        name: param_name,
                        ty,
                        mode: ParamMode::Let,
                        span: Self::span_between(&param_start, &param_end),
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
            if !self.check(TokenKind::Fn) || self.at_function_body() {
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

    /// Whether the `fn` here opens a block before any `;`: a definition, not
    /// one more extern signature. The `;` of `[T; N]` sits inside brackets.
    fn at_function_body(&self) -> bool {
        let mut open = 0usize;
        for token in &self.tokens[self.current..] {
            match token.kind {
                TokenKind::LeftParen | TokenKind::LeftBracket => open += 1,
                TokenKind::RightParen | TokenKind::RightBracket => open = open.saturating_sub(1),
                TokenKind::Semicolon if open == 0 => return false,
                TokenKind::Start => return true,
                _ => {}
            }
        }
        false
    }

    fn use_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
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
        let end = self.previous().clone();
        Ok(Stmt::Use {
            module,
            span: Self::span_between(&start, &end),
        })
    }

    fn hardware_zone_block(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.critical_depth += 1;
        let body = self.block();
        self.critical_depth -= 1;
        let body = body?;
        let end = self.previous().clone();
        Ok(Stmt::HardwareZone {
            body,
            span: Self::span_between(&start, &end),
        })
    }

    fn hardware_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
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
        let end = self.previous().clone();
        Ok(Stmt::HardwareDecl {
            name,
            ty,
            address,
            span: Self::span_between(&start, &end),
        })
    }

    /// PR-23 TF-1: `test function <name>() -> I64 begin ... end`. The signature
    /// is fixed by the grammar: no parameters, return type `I64`, never public.
    fn test_function_definition(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.consume(TokenKind::Fn, "`function` after `test`")?;
        let name = self.binding_name("test function name")?.lexeme.clone();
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
        let name = self.binding_name("function name")?.lexeme.clone();
        let type_params = self.type_parameter_list()?;
        self.consume(TokenKind::LeftParen, "( after function name")?;
        let mut params = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                // Passing mode (M13 D7) is valid only on function parameters.
                let mode_start = if self.check(TokenKind::Inout) || self.check(TokenKind::Sink) {
                    Some(self.peek().clone())
                } else {
                    None
                };
                let mode = if mode_start.is_some() {
                    if self.matches(TokenKind::Inout) {
                        ParamMode::Inout
                    } else {
                        self.consume(TokenKind::Sink, "parameter mode")?;
                        ParamMode::Sink
                    }
                } else {
                    ParamMode::Let
                };
                let param_token = self.binding_name("parameter name")?.clone();
                let param_name = param_token.lexeme.clone();
                self.consume(TokenKind::Colon, ": after parameter name")?;
                let ty = self.parse_type()?;
                let param_end = self.previous().clone();
                params.push(Param {
                    name: param_name,
                    ty,
                    mode,
                    span: Self::span_between(
                        mode_start.as_ref().unwrap_or(&param_token),
                        &param_end,
                    ),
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
                is_public,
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
}
