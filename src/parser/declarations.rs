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
            self.consume(TokenKind::End, "expected_program_terminator")?;
        }
        self.consume_trailing_layout();
        self.consume(TokenKind::Eof, "expected_end_of_file")?;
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
                expected: "expected_function_after_public".to_string(),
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
        let name = self.binding_name("expected_constant_name")?;
        self.consume(TokenKind::Colon, "expected_colon_after_constant_name")?;
        let ty = self.parse_type()?;
        self.consume(TokenKind::Assign, "expected_assign_after_constant_name")?;
        let value = self.expression()?;
        self.consume_statement_terminator("expected_semicolon_after_const", false)?;
        let end = self.previous_statement_end();
        Ok(Stmt::Const {
            name: name.lexeme,
            ty,
            value,
            is_public,
            span: self.span_between(&start, &end),
        })
    }

    fn struct_declaration(&mut self, is_public: bool) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'struct'
        let name = self
            .consume(TokenKind::Identifier, "expected_struct_name")?
            .lexeme
            .clone();
        let type_params = self.type_parameter_list(true)?;
        self.consume(TokenKind::Start, "expected_block_start")?;
        self.consume_newlines();
        let mut fields = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let field_start = self
                .consume(TokenKind::Identifier, "expected_field_name")?
                .clone();
            let field_name = field_start.lexeme.clone();
            self.consume(TokenKind::Colon, "expected_colon_after_field_name")?;
            let ty = self.parse_type()?;
            let field_end = self.previous().clone();
            fields.push(Param {
                name: field_name,
                ty,
                mode: ParamMode::Let,
                span: self.span_between(&field_start, &field_end),
            });
            self.consume_statement_terminator("expected_semicolon_after_field", false)?;
            self.consume_newlines();
        }
        let end = self.consume(TokenKind::End, "expected_block_end")?.clone();
        self.const_params.clear();
        if !type_params.is_empty() {
            return Ok(Stmt::GenericStructDecl {
                name,
                params: type_params,
                fields,
                span: self.span_between(&start, &end),
                is_public,
            });
        }
        Ok(Stmt::StructDecl {
            name,
            fields,
            span: self.span_between(&start, &end),
            is_public,
        })
    }

    fn enum_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance().clone(); // consume 'enum'
        let name_token = self
            .consume(TokenKind::Identifier, "expected_enum_name")?
            .clone();
        let name = name_token.lexeme.clone();
        let type_params = self.type_parameter_list(false)?;
        if !type_params.is_empty() {
            return self.generic_enum_body(name, type_params, &start, &name_token);
        }
        self.consume(TokenKind::Start, "expected_block_start")?;
        self.consume_newlines();
        let mut variants = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let variant_start = self
                .consume(TokenKind::Identifier, "expected_variant_name")?
                .clone();
            let payload = self.variant_payload()?;
            self.consume_statement_terminator("expected_semicolon_after_variant", false)?;
            variants.push(GenericVariant {
                name: variant_start.lexeme.clone(),
                payload,
                span: self.span_between(&variant_start, &variant_start),
            });
            self.consume_newlines();
        }
        let end = self.consume(TokenKind::End, "expected_block_end")?.clone();
        Ok(Stmt::EnumDecl {
            name,
            variants,
            is_public: false,
            span: self.span_between(&start, &end),
        })
    }

    /// The `(T, U, ...)` of a variant, empty without parentheses.
    fn variant_payload(&mut self) -> Result<Vec<Type>, ParseError> {
        let mut payload = Vec::new();
        if self.matches(TokenKind::LeftParen) {
            loop {
                payload.push(self.parse_type()?);
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
            self.consume(TokenKind::RightParen, "expected_rparen_after_payload_type")?;
        }
        Ok(payload)
    }

    /// Body of `enum Name<T> begin Variant(T); Other; end` (GN-1, GN-2).
    fn generic_enum_body(
        &mut self,
        name: String,
        type_params: Vec<GenericParam>,
        start: &Token,
        name_token: &Token,
    ) -> Result<Stmt, ParseError> {
        self.consume(TokenKind::Start, "expected_block_start")?;
        self.consume_newlines();
        let mut variants = Vec::new();
        while !self.check(TokenKind::End) && !self.is_at_end() {
            let variant_start = self
                .consume(TokenKind::Identifier, "expected_variant_name")?
                .clone();
            let payload = self.variant_payload()?;
            let variant_end = self.previous().clone();
            variants.push(GenericVariant {
                name: variant_start.lexeme.clone(),
                payload,
                span: self.span_between(&variant_start, &variant_end),
            });
            if !self.matches(TokenKind::Comma) && !self.check(TokenKind::End) {
                self.consume_statement_terminator("expected_semicolon_after_variant", false)?;
            }
            self.consume_newlines();
        }
        self.consume(TokenKind::End, "expected_block_end")?;
        Ok(Stmt::GenericEnumDecl {
            name,
            type_params,
            variants,
            span: self.span_between(start, name_token),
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
        self.consume(TokenKind::Fn, "expected_fn_after_extern")?;
        let mut functions = Vec::new();
        // Parse at least one extern function
        loop {
            let name = self.binding_name("expected_function_name")?.lexeme.clone();
            self.consume(TokenKind::LeftParen, "expected_lparen_after_function_name")?;
            let mut params = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    let param_start = self.binding_name("expected_parameter_name")?.clone();
                    let param_name = param_start.lexeme.clone();
                    self.consume(TokenKind::Colon, "expected_colon_after_parameter_name")?;
                    let ty = self.parse_type()?;
                    let param_end = self.previous().clone();
                    params.push(Param {
                        name: param_name,
                        ty,
                        mode: ParamMode::Let,
                        span: self.span_between(&param_start, &param_end),
                    });
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(TokenKind::RightParen, "expected_rparen_after_parameters")?;
            let return_type = if self.matches(TokenKind::Arrow) {
                Some(self.parse_type()?)
            } else {
                None
            };
            self.consume_statement_terminator("expected_semicolon_after_extern", false)?;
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
            span: self.span_between(&start, &end),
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
            .consume(TokenKind::Identifier, "expected_module_name_after_use")?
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
                    expected: "expected_module_segment_after_dot".to_string(),
                    found: tok.lexeme.clone(),
                    line: tok.line,
                    column: tok.column,
                });
            };
            module.push('.');
            module.push_str(&seg);
        }
        self.consume(TokenKind::Semicolon, "expected_semicolon_after_use")?;
        let end = self.previous().clone();
        Ok(Stmt::Use {
            module,
            span: self.span_between(&start, &end),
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
            span: self.span_between(&start, &end),
        })
    }

    fn hardware_declaration(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let name = self
            .consume(TokenKind::Identifier, "expected_hardware_region_name")?
            .lexeme
            .clone();
        self.consume(TokenKind::Colon, "expected_colon_after_hardware_name")?;
        let ty = self.parse_type()?;
        self.consume(TokenKind::Assign, "expected_assign_in_hardware")?;
        self.consume(TokenKind::Address, "expected_addr_before_address")?;
        let address = Expr::AddressOfLiteral(
            self.consume_integer_literal("expected_literal_hardware_address")?,
        );
        self.consume(TokenKind::Semicolon, "expected_semicolon_after_hardware")?;
        let end = self.previous().clone();
        Ok(Stmt::HardwareDecl {
            name,
            ty,
            address,
            span: self.span_between(&start, &end),
        })
    }

    /// PR-23 TF-1: `test function <name>() -> I64 begin ... end`. The signature
    /// is fixed by the grammar: no parameters, return type `I64`, never public.
    fn test_function_definition(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.consume(TokenKind::Fn, "expected_function_after_test")?;
        let name = self
            .binding_name("expected_test_function_name")?
            .lexeme
            .clone();
        self.consume(TokenKind::LeftParen, "expected_lparen_after_test_name")?;
        self.consume(TokenKind::RightParen, "expected_rparen_test_no_parameters")?;
        self.consume(TokenKind::Arrow, "expected_arrow_test_returns_i64")?;
        self.consume(TokenKind::TypeI64, "expected_i64_test_return_type")?;
        let body = self.block()?;
        // `block` consumed the closing `end`; the span covers the whole declaration.
        let end = self.previous().clone();
        Ok(Stmt::TestFunction {
            name,
            body,
            span: self.span_between(&start, &end),
        })
    }

    fn function_definition(&mut self, is_public: bool) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let name = self.binding_name("expected_function_name")?.lexeme.clone();
        let type_params = self.type_parameter_list(true)?;
        self.consume(TokenKind::LeftParen, "expected_lparen_after_function_name")?;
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
                        self.consume(TokenKind::Sink, "expected_parameter_mode")?;
                        ParamMode::Sink
                    }
                } else {
                    ParamMode::Let
                };
                let param_token = self.binding_name("expected_parameter_name")?.clone();
                let param_name = param_token.lexeme.clone();
                self.consume(TokenKind::Colon, "expected_colon_after_parameter_name")?;
                let ty = match self.parse_type()? {
                    // A writable `STR[]` is not a view yet (P0-5 V5).
                    Type::TextView if mode != ParamMode::Let => Type::OwnedText { capacity: 0 },
                    ty => ty,
                };
                let param_end = self.previous().clone();
                params.push(Param {
                    name: param_name,
                    ty,
                    mode,
                    span: self
                        .span_between(mode_start.as_ref().unwrap_or(&param_token), &param_end),
                });
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(TokenKind::RightParen, "expected_rparen_after_parameters")?;
        let return_type = if self.matches(TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let header_end = self.peek().clone();
        let body = self.block()?;
        self.const_params.clear();
        let end = header_end;
        if !type_params.is_empty() {
            return Ok(Stmt::GenericFunction {
                name,
                type_params,
                params,
                return_type,
                body,
                span: self.span_between(&start, &end),
                is_public,
            });
        }
        Ok(Stmt::Function {
            name,
            params,
            return_type,
            body,
            span: self.span_between(&start, &end),
            is_public,
        })
    }
}
