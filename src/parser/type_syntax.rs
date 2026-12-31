//! Type syntax: parse_type and generic type-parameter lists. No expression or statement grammar; new type forms are added here.
use super::*;

impl Parser {
    /// Optional type-parameter list `<T, U>` after a function or enum name
    /// (GN-2). Empty when absent. Bounds and defaults are not part of the
    /// grammar, so `<T: Copy>` stops at `:` with a parse error. `const N: I64`
    /// is read only where `integers` allows it.
    pub(super) fn type_parameter_list(
        &mut self,
        integers: bool,
    ) -> Result<Vec<crate::ast::GenericParam>, ParseError> {
        let mut params = Vec::new();
        if !self.matches(TokenKind::Less) {
            return Ok(params);
        }
        loop {
            let integer = integers && self.matches(TokenKind::Const);
            let name_token = self
                .consume(TokenKind::Identifier, "expected_type_parameter_name")?
                .clone();
            let kind = if integer {
                self.consume(TokenKind::Colon, "expected_colon_after_parameter_name")?;
                self.consume(TokenKind::TypeI64, "expected_type")?;
                self.const_params.push(name_token.lexeme.clone());
                crate::ast::GenericParamKind::ConstI64
            } else {
                crate::ast::GenericParamKind::Type
            };
            params.push(crate::ast::GenericParam {
                name: name_token.lexeme.clone(),
                kind,
                span: self.span_between(&name_token, &name_token),
            });
            if !self.matches(TokenKind::Comma) {
                break;
            }
        }
        self.consume_type_close("expected_greater_after_type_parameters")?;
        Ok(params)
    }

    /// Whether an integer parameter of the enclosing declaration stands here,
    /// alone: `N.x` is a module constant.
    fn at_const_param(&self) -> bool {
        self.check(TokenKind::Identifier)
            && self.const_params.contains(&self.peek().lexeme)
            && self
                .tokens
                .get(self.current + 1)
                .is_none_or(|next| next.kind != TokenKind::Dot)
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

    fn type_arguments(&mut self) -> Result<Option<Vec<Type>>, ParseError> {
        if !self.matches(TokenKind::Less) {
            return Ok(None);
        }
        let mut args = vec![self.type_argument()?];
        while self.matches(TokenKind::Comma) {
            args.push(self.type_argument()?);
        }
        self.consume_type_close("expected_greater_after_type_arguments")?;
        Ok(Some(args))
    }

    fn type_argument(&mut self) -> Result<Type, ParseError> {
        if !self.check(TokenKind::Integer) {
            // An integer parameter is a value here, not a type.
            if self.at_const_param() {
                return Ok(Type::Named(self.advance().lexeme.clone()));
            }
            return self.parse_type();
        }
        let value = self.advance().integer_value();
        let value = value
            .and_then(|v| i64::try_from(v).ok())
            .unwrap_or(i64::MAX);
        Ok(Type::ConstArg { value })
    }

    pub(super) fn parse_type(&mut self) -> Result<Type, ParseError> {
        self.nested(Self::type_form)
    }

    fn type_form(&mut self) -> Result<Type, ParseError> {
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
                if self.matches(TokenKind::RightBracket) {
                    return Ok(Type::TextView);
                }
                // Owned text `STR[N]`: an integer literal, or an integer
                // parameter in scope; anything else is encoded as 0 and
                // rejected by the gate (`TextCapacityInvalid`).
                if self.at_const_param() {
                    let param = self.advance().lexeme.clone();
                    self.consume(
                        TokenKind::RightBracket,
                        "expected_rbracket_after_text_capacity",
                    )?;
                    return Ok(Type::OwnedTextParam { param });
                }
                let capacity = if self.check(TokenKind::Integer) {
                    let value = self.advance().integer_value();
                    value
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(u32::MAX)
                } else {
                    while !self.check(TokenKind::RightBracket) && !self.is_at_end() {
                        self.advance();
                    }
                    0
                };
                self.consume(
                    TokenKind::RightBracket,
                    "expected_rbracket_after_text_capacity",
                )?;
                return Ok(Type::OwnedText { capacity });
            }
            return Ok(Type::String);
        }
        if self.matches(TokenKind::Fn) {
            self.consume(TokenKind::LeftParen, "expected_lparen_after_function_name")?;
            let mut params = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    let mode = if self.matches(TokenKind::Inout) {
                        ParamMode::Inout
                    } else if self.matches(TokenKind::Sink) {
                        ParamMode::Sink
                    } else {
                        ParamMode::Let
                    };
                    params.push((mode, self.parse_type()?));
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(TokenKind::RightParen, "expected_rparen")?;
            let return_type = if self.matches(TokenKind::Arrow) {
                Some(Box::new(self.parse_type()?))
            } else {
                None
            };
            return Ok(Type::FunctionRef {
                params,
                return_type,
            });
        }
        if self.matches(TokenKind::Ptr) {
            self.consume(TokenKind::Less, "expected_less_after_ptr")?;
            let inner = self.parse_type()?;
            self.consume(TokenKind::Greater, "expected_greater_after_pointer_type")?;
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
            self.consume(
                TokenKind::Semicolon,
                "expected_semicolon_after_element_type",
            )?;
            let length = if self.at_const_param() {
                Type::ArrayParam {
                    element: Box::new(element),
                    param: self.advance().lexeme.clone(),
                }
            } else if self.check(TokenKind::Integer) {
                let token = self.advance();
                let len = token.integer_value().and_then(|v| usize::try_from(v).ok());
                let len_text = token.lexeme.clone();
                Type::Array {
                    element: Box::new(element),
                    len: len.ok_or_else(|| ParseError::Expected {
                        expected: "expected_fixed_array_length".to_string(),
                        found: len_text,
                        line: self.previous().line,
                        column: self.previous().column,
                    })?,
                }
            } else {
                let first = self
                    .consume(TokenKind::Identifier, "expected_fixed_array_length")?
                    .lexeme
                    .clone();
                let mut segments = vec![first];
                while self.matches(TokenKind::Dot) {
                    segments.push(
                        self.consume(TokenKind::Identifier, "expected_constant_name_after_dot")?
                            .lexeme
                            .clone(),
                    );
                }
                let name = segments.pop().unwrap_or_default();
                Type::ArrayNamed {
                    element: Box::new(element),
                    module: (!segments.is_empty()).then(|| segments.join(".")),
                    name,
                }
            };
            self.consume(
                TokenKind::RightBracket,
                "expected_rbracket_after_array_type",
            )?;
            return Ok(length);
        }
        // Ketuk 1: Core Memory Model — Buffer syntax: Buffer<T> or Buffer<T, N>
        if self.matches_type_word(TokenKind::Buffer, "buffer") {
            self.consume(TokenKind::Less, "expected_less_after_buffer")?;
            let element = self.parse_type()?;
            // Optional capacity: Buffer<f32, 1024>
            let _capacity = if self.matches(TokenKind::Comma) {
                let cap_tok = self.consume(TokenKind::Integer, "expected_capacity_after_comma")?;
                cap_tok.lexeme.parse::<i64>().unwrap_or(0)
            } else {
                0 // unknown capacity — runtime enforcement only
            };
            self.consume(TokenKind::Greater, "expected_greater_after_buffer_type")?;
            return Ok(Type::Buffer {
                element: Box::new(element),
            });
        }
        // Ketuk 2: Result type syntax: Result<T, E>
        if self.matches_type_word(TokenKind::Result, "result") {
            self.consume(TokenKind::Less, "expected_less_after_result")?;
            let ok = self.parse_type()?;
            self.consume(TokenKind::Comma, "expected_comma_between_result_types")?;
            let err = self.parse_type()?;
            self.consume_type_close("expected_greater_after_result_type")?;
            return Ok(Type::Result {
                ok: Box::new(ok),
                err: Box::new(err),
            });
        }
        // Option type syntax: Option<T>. Option is currently accepted as a
        // canonical identifier so lexer vocabulary can remain backward-safe.
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "Option" {
            self.advance();
            self.consume(TokenKind::Less, "expected_less_after_option")?;
            let some = self.parse_type()?;
            self.consume_type_close("expected_greater_after_option_type")?;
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
            self.consume(TokenKind::Less, "expected_less_after_channel")?;
            let from = self
                .consume(TokenKind::Identifier, "expected_sender_name")?
                .lexeme
                .clone();
            self.consume(TokenKind::Comma, "expected_comma_after_sender")?;
            let to = self
                .consume(TokenKind::Identifier, "expected_receiver_name")?
                .lexeme
                .clone();
            self.consume(TokenKind::Comma, "expected_comma_after_receiver")?;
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
            self.consume(TokenKind::Greater, "expected_greater_after_message_type")?;
            return Ok(Type::Channel {
                from,
                to,
                message_type,
            });
        }
        // User-defined named type (struct/enum) — any bare identifier.
        if self.check(TokenKind::Identifier) && !self.at_const_param() {
            let name = self.advance().lexeme.clone();
            if self.check(TokenKind::Dot) {
                let mut segments = vec![name];
                while self.matches(TokenKind::Dot) {
                    segments.push(
                        self.consume(TokenKind::Identifier, "expected_type_name_after_dot")?
                            .lexeme
                            .clone(),
                    );
                }
                let name = segments.pop().unwrap_or_default();
                let module = segments.join(".");
                return Ok(match self.type_arguments()? {
                    Some(args) => Type::QualifiedGeneric { module, name, args },
                    None => Type::Qualified { module, name },
                });
            }
            return Ok(match self.type_arguments()? {
                Some(args) => Type::Generic { name, args },
                None => Type::Named(name),
            });
        }
        let t = self.peek();
        Err(ParseError::Expected {
            expected: "expected_type".to_string(),
            found: t.lexeme.clone(),
            line: t.line,
            column: t.column,
        })
    }
}
