//! Expression grammar: precedence ladder from logical-or to primary, postfix, literals and calls. Statements and types stay in siblings; new operators go in the matching precedence level.
use super::*;

impl Parser {
    pub(super) fn expression(&mut self) -> Result<Expr, ParseError> {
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

    pub(super) fn unary(&mut self) -> Result<Expr, ParseError> {
        if self.check(TokenKind::Minus)
            && self.tokens.get(self.current + 1).is_some_and(|token| {
                token.kind == TokenKind::Integer && token.integer_value() == Some(1 << 63)
            })
        {
            // Keep I64::MIN representable: the magnitude is one larger than
            // the positive i64 range, but the signed expression is valid.
            self.advance();
            self.advance();
            return Ok(Expr::TypedInteger {
                value: i64::MIN as i128,
                ty: Type::I64,
            });
        }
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
            let start = self.peek().clone();
            let expr = self.primary()?;
            self.parse_postfix(expr, start)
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

    /// Apply trailing postfix operators (`.field`, `[index]`, `?`) to an
    /// already-parsed expression. `primary()` consumes the first postfix level on
    /// identifiers (`a.b`, `a[i]`, `buat()`); this loop handles the levels after.
    fn parse_postfix(&mut self, mut expr: Expr, start: Token) -> Result<Expr, ParseError> {
        loop {
            if self.matches(TokenKind::Question) {
                let mark = self.previous().clone();
                expr = Expr::Try {
                    value: Box::new(expr),
                    span: self.span_between(&start, &mark),
                };
                continue;
            }
            if self.matches(TokenKind::LeftBracket) {
                let index = self.index_or_range()?;
                self.consume(TokenKind::RightBracket, "expected_rbracket_after_index")?;
                expr = Expr::Index {
                    base: Box::new(expr),
                    index: Box::new(index),
                };
                continue;
            }
            // A call through a value (P0-6): `f(x)(y)`, `table[i](y)`. The `(`
            // must follow on the same line, so a line break still ends the statement.
            if matches!(
                expr,
                Expr::Call { .. }
                    | Expr::Index { .. }
                    | Expr::QualifiedCall { .. }
                    | Expr::Try { .. }
            ) && self.check(TokenKind::LeftParen)
                && self.peek().line == self.previous().line
            {
                let call_start = self.previous().clone();
                self.advance(); // consume '('
                let mut args = Vec::new();
                let mut arg_spans = Vec::new();
                if !self.check(TokenKind::RightParen) {
                    loop {
                        let arg_start = self.peek().clone();
                        args.push(self.expression()?);
                        let arg_end = self.previous().clone();
                        arg_spans.push(self.span_between(&arg_start, &arg_end));
                        if !self.matches(TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let close = self
                    .consume(TokenKind::RightParen, "expected_rparen_after_arguments")?
                    .clone();
                expr = Expr::Call {
                    callee: Box::new(expr),
                    args,
                    span: self.span_between(&call_start, &close),
                    arg_spans,
                };
                continue;
            }
            if !self.check(TokenKind::Dot) || self.at_range() {
                break;
            }
            self.advance(); // consume '.'
            let member = self.consume_member_name("expected_field_name_after_dot")?;
            if self.check(TokenKind::LeftParen) {
                // Method calls on an expression result are not supported yet:
                // Expr::MethodCall carries a name, not an expression.
                return Err(ParseError::Expected {
                    expected: "expected_field_access_only".to_string(),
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

    /// Between `[` and `]`: an index, or the two bounds of a part `x..y`.
    pub(super) fn index_or_range(&mut self) -> Result<Expr, ParseError> {
        let start = self.expression()?;
        if !self.at_range() {
            return Ok(start);
        }
        self.advance();
        self.advance();
        Ok(Expr::Range {
            start: Box::new(start),
            end: Box::new(self.expression()?),
        })
    }

    /// `..`: two adjacent dots.
    pub(super) fn at_range(&self) -> bool {
        let dot = |offset: usize| {
            self.tokens
                .get(self.current + offset)
                .filter(|t| t.kind == TokenKind::Dot)
        };
        matches!((dot(0), dot(1)), (Some(a), Some(b))
            if a.line == b.line && b.column == a.column + 1)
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
    pub(super) fn typed_integer(&mut self, negative: bool) -> Result<Expr, ParseError> {
        let token = self.previous();
        let invalid = || ParseError::InvalidInteger {
            literal: token.lexeme.clone(),
            line: token.line,
            column: token.column,
        };
        // The lexer emits `'c'` as a `U8` literal.
        if let Some(rest) = token.lexeme.strip_prefix('\'') {
            let byte = rest.bytes().next().ok_or_else(invalid)?;
            let value = i128::from(byte);
            return Ok(Expr::TypedInteger {
                value: if negative { -value } else { value },
                ty: Type::U8,
            });
        }
        let split = token.lexeme.find(['i', 'u']).ok_or_else(invalid)?;
        let (digits, suffix) = token.lexeme.split_at(split);
        let magnitude = digits
            .replace('_', "")
            .parse::<u64>()
            .map_err(|_| invalid())? as i128;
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
                .integer_value()
                .and_then(|value| i64::try_from(value).ok())
                .ok_or_else(|| ParseError::InvalidInteger {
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
                return self.channel_create_expr();
            }
        }
        // Spawn — lahirkan KotakName()
        if self.matches(TokenKind::Spawn) {
            return self.spawn_expr();
        }
        // Join — join ActorName
        if self.matches(TokenKind::Join) {
            let actor_name = self
                .consume(TokenKind::Identifier, "expected_actor_name_after_join")?
                .lexeme
                .clone();
            return Ok(Expr::Join { actor_name });
        }
        // Yield — yield control to scheduler
        if self.matches(TokenKind::Yield) {
            self.consume(TokenKind::LeftParen, "expected_lparen_after_yield")?;
            self.consume(TokenKind::RightParen, "expected_rparen_after_yield")?;
            return Ok(Expr::Yield);
        }
        // Sleep — sleep(duration_ms)
        if self.matches(TokenKind::Sleep) {
            self.consume(TokenKind::LeftParen, "expected_lparen_after_sleep")?;
            let duration_ms = self.expression()?;
            self.consume(TokenKind::RightParen, "expected_rparen_after_sleep")?;
            return Ok(Expr::Sleep {
                duration_ms: Box::new(duration_ms),
            });
        }
        if let Some(result) = self.result_option_expr() {
            return result;
        }
        // Collections Foundation Stage 0: fixed array literal expression.
        // Type context remains handled by parse_type(): []T and [T; N].
        // Expression context handles: [a, b, c]
        if self.matches(TokenKind::LeftBracket) {
            return self.array_literal_expr();
        }

        if self.matches(TokenKind::Identifier) {
            return self.identifier_expr();
        }
        if self.matches(TokenKind::Address) {
            let value = self.consume_integer_literal("expected_literal_after_addr")?;
            return Ok(Expr::AddressOfLiteral(value));
        }
        if self.matches(TokenKind::LeftParen) {
            let expr = self.expression()?;
            self.consume(TokenKind::RightParen, "expected_rparen")?;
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

    /// `Channel::baru(capacity)`; the caller has confirmed the `::baru` path.
    fn channel_create_expr(&mut self) -> Result<Expr, ParseError> {
        self.advance(); // Channel
        self.advance(); // first ':'
        self.advance(); // second ':'
        self.advance(); // baru (identifier)
        self.consume(TokenKind::LeftParen, "expected_lparen_after_channel_create")?;
        let capacity = self.expression()?;
        self.consume(
            TokenKind::RightParen,
            "expected_rparen_after_channel_capacity",
        )?;
        Ok(Expr::ChannelCreate {
            capacity: Box::new(capacity),
        })
    }

    /// `lahirkan KotakName(args)`; the caller has consumed `lahirkan`.
    fn spawn_expr(&mut self) -> Result<Expr, ParseError> {
        let actor_name = self
            .consume(TokenKind::Identifier, "expected_actor_name_after_spawn")?
            .lexeme
            .clone();
        self.consume(TokenKind::LeftParen, "expected_lparen_after_actor_name")?;
        let mut args = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                args.push(self.expression()?);
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(
            TokenKind::RightParen,
            "expected_rparen_after_spawn_arguments",
        )?;
        Ok(Expr::Spawn { actor_name, args })
    }

    /// Ketuk 2: `Ok(value)`, `Err(value)`, `Some(value)` and `None`.
    /// Returns `None` without consuming anything when no such token starts here.
    fn result_option_expr(&mut self) -> Option<Result<Expr, ParseError>> {
        self.skip_result_path();
        if self.matches(TokenKind::Ok) {
            return Some(self.ok_expr());
        }
        if self.matches(TokenKind::Err) {
            return Some(self.err_expr());
        }
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "Some" {
            self.advance();
            return Some(self.some_expr());
        }
        if self.check(TokenKind::Identifier) && self.peek().lexeme == "None" {
            self.advance();
            return Some(Ok(Expr::None));
        }
        None
    }

    fn ok_expr(&mut self) -> Result<Expr, ParseError> {
        self.consume(TokenKind::LeftParen, "expected_lparen_after_ok")?;
        let value = self.expression()?;
        self.consume(TokenKind::RightParen, "expected_rparen_after_ok_value")?;
        Ok(Expr::Ok {
            value: Box::new(value),
        })
    }

    fn err_expr(&mut self) -> Result<Expr, ParseError> {
        self.consume(TokenKind::LeftParen, "expected_lparen_after_err")?;
        let value = self.expression()?;
        self.consume(TokenKind::RightParen, "expected_rparen_after_err_value")?;
        Ok(Expr::Err {
            value: Box::new(value),
        })
    }

    fn some_expr(&mut self) -> Result<Expr, ParseError> {
        self.consume(TokenKind::LeftParen, "expected_lparen_after_some")?;
        let value = self.expression()?;
        self.consume(TokenKind::RightParen, "expected_rparen_after_some_value")?;
        Ok(Expr::Some {
            value: Box::new(value),
        })
    }

    /// `[a, b, c]` with optional trailing comma; the caller consumed `[`.
    fn array_literal_expr(&mut self) -> Result<Expr, ParseError> {
        let mut elements = Vec::new();
        let mut element_spans = Vec::new();
        let open = self.previous().clone();

        if !self.check(TokenKind::RightBracket) {
            loop {
                let element_start = self.peek().clone();
                elements.push(self.expression()?);
                let element_end = self.previous().clone();
                element_spans.push(self.span_between(&element_start, &element_end));
                if elements.len() == 1 && self.matches(TokenKind::Semicolon) {
                    let len_start = self.peek().clone();
                    let len = self.expression()?;
                    element_spans.push(self.span_between(&len_start, self.previous()));
                    self.consume(
                        TokenKind::RightBracket,
                        "expected_rbracket_after_array_literal",
                    )?;
                    let span = self.span_between(&open, self.previous());
                    self.part_spans.parts.insert(span, element_spans);
                    return Ok(Expr::ArrayFill {
                        value: Box::new(elements.remove(0)),
                        len: Box::new(len),
                        span,
                    });
                }
                if !self.matches(TokenKind::Comma) {
                    break;
                }

                // Optional trailing comma: [1, 2, 3,]
                if self.check(TokenKind::RightBracket) {
                    break;
                }
            }
        }

        self.consume(
            TokenKind::RightBracket,
            "expected_rbracket_after_array_literal",
        )?;
        Ok(Expr::ArrayLiteral {
            elements,
            element_spans,
        })
    }

    /// Identifier-led expressions; the caller consumed the identifier.
    fn identifier_expr(&mut self) -> Result<Expr, ParseError> {
        let start = self.previous().clone();
        let name = start.lexeme.clone();
        // Enum variant path: `Enum::Variant` (two `:` tokens; no `::` token).
        if self.check(TokenKind::Colon)
            && self
                .tokens
                .get(self.current + 1)
                .map_or(false, |t| t.kind == TokenKind::Colon)
        {
            return self.enum_path_expr(name);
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
                    arg_spans.push(self.span_between(&arg_start, &arg_end));
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            let close = self
                .consume(TokenKind::RightParen, "expected_rparen_after_arguments")?
                .clone();
            return Ok(Expr::Call {
                callee: Box::new(Expr::Variable(name)),
                args,
                span: self.span_between(&call_start, &close),
                arg_spans,
            });
        }
        // Ketuk 1: Check if followed by '[' → buffer/slice indexing
        if self.check(TokenKind::LeftBracket) {
            self.advance(); // consume '['
            let index = self.index_or_range()?;
            self.consume(TokenKind::RightBracket, "expected_rbracket_after_index")?;
            self.note_value(format!("{name}[]"), &start);
            return Ok(Expr::Index {
                base: Box::new(Expr::Variable(name)),
                index: Box::new(index),
            });
        }
        if self.check(TokenKind::Dot) && !self.at_range() {
            return self.dotted_expr(name);
        }
        self.note_value(name.clone(), &start);
        Ok(Expr::Variable(name))
    }

    /// Records that `written` stands from `start` to the last token read.
    fn note_value(&mut self, written: String, start: &Token) {
        let span = self.span_between(start, self.previous());
        self.part_spans
            .values
            .entry(written)
            .or_default()
            .push(span);
    }

    /// `Enum::Variant` or `Enum::Variant(args)`; the caller saw the two `:`.
    fn enum_path_expr(&mut self, name: String) -> Result<Expr, ParseError> {
        self.advance(); // first ':'
        self.advance(); // second ':'
        let variant = self
            .consume(TokenKind::Identifier, "expected_variant_name_after_path")?
            .lexeme
            .clone();
        if self.check(TokenKind::LeftParen) {
            let start = self.previous().clone();
            self.advance(); // consume '('
            let mut args = Vec::new();
            let mut arg_spans = Vec::new();
            if !self.check(TokenKind::RightParen) {
                loop {
                    let arg_start = self.peek().clone();
                    args.push(self.expression()?);
                    let arg_end = self.previous().clone();
                    arg_spans.push(self.span_between(&arg_start, &arg_end));
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.consume(
                TokenKind::RightParen,
                "expected_rparen_after_variant_arguments",
            )?;
            let end = self.previous().clone();
            let span = self.span_between(&start, &end);
            self.part_spans.parts.insert(span, arg_spans);
            return Ok(Expr::EnumConstruct {
                enum_name: name,
                variant,
                args,
                span,
            });
        }
        Ok(Expr::EnumVariant {
            enum_name: name,
            variant,
        })
    }

    /// Ketuk 3: Check if followed by '.' → qualified call, channel
    /// method, or field access. Accumulate the full dotted chain first,
    /// then decide based on what follows:
    ///   a.b.c(args)   -> QualifiedCall{ module: "a.b", function: "c" }
    ///   a.method(args)-> (len 2) channel method or single-seg qualified call
    ///   a.b.c         -> nested FieldAccess chain (no '(' -> struct fields)
    /// h.read(1024), pintu.hantar(val) stay in the len-2 case.
    fn dotted_expr(&mut self, name: String) -> Result<Expr, ParseError> {
        let start = self.previous().clone();
        let mut segments: Vec<String> = vec![name.clone()];
        while self.matches(TokenKind::Dot) {
            let seg = self.consume_member_name("expected_member_name_after_dot")?;
            segments.push(seg);
            if !self.check(TokenKind::Dot) || self.at_range() {
                break;
            }
        }
        if self.check(TokenKind::Colon)
            && self
                .tokens
                .get(self.current + 1)
                .is_some_and(|t| t.kind == TokenKind::Colon)
        {
            let enum_name = segments.pop().unwrap_or_default();
            let (variant, args, inner) = match self.enum_path_expr(enum_name.clone())? {
                Expr::EnumConstruct {
                    variant,
                    args,
                    span,
                    ..
                } => (variant, args, Some(span)),
                Expr::EnumVariant { variant, .. } => (variant, Vec::new(), None),
                other => return Ok(other),
            };
            let span = self.span_between(&start, self.previous());
            if let Some(values) = inner.and_then(|inner| self.part_spans.parts.get(&inner).cloned())
            {
                self.part_spans.parts.insert(span, values);
            }
            return Ok(Expr::QualifiedEnumConstruct {
                module: segments.join("."),
                enum_name,
                variant,
                args,
                span,
            });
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
            self.note_value(segments.join("."), &start);
            return Ok(expr);
        }
        // A call follows: last segment is the function name; any
        // preceding segments form the (possibly dotted) module path.
        let function = segments.last().unwrap().clone();
        if segments.len() == 2 {
            // Single-segment base: unchanged channel-method / qualified-call.
            let call = self.single_segment_method_call(name, function)?;
            if matches!(call, Expr::QualifiedCall { .. }) {
                self.note_value(format!("{}()", segments.join(".")), &start);
            }
            return Ok(call);
        }
        // Multi-segment dotted module path, e.g. `core.math.abs_i64(...)`.
        self.consume(TokenKind::LeftParen, "expected_lparen_after_qualified_call")?;
        let mut args = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                args.push(self.expression()?);
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(
            TokenKind::RightParen,
            "expected_rparen_after_qualified_call",
        )?;
        self.note_value(format!("{}()", segments.join(".")), &start);
        let module = segments[..segments.len() - 1].join(".");
        Ok(Expr::QualifiedCall {
            module,
            function,
            args,
        })
    }

    /// `name.method(...)`: channel method or single-segment qualified call.
    fn single_segment_method_call(
        &mut self,
        name: String,
        method: String,
    ) -> Result<Expr, ParseError> {
        self.consume(TokenKind::LeftParen, "expected_lparen_after_method_name")?;
        if method == "send" {
            let value = self.expression()?;
            self.consume(TokenKind::RightParen, "expected_rparen_after_send_value")?;
            return Ok(Expr::Send {
                channel_name: name,
                value: Box::new(value),
            });
        }
        if method == "recv" {
            self.consume(TokenKind::RightParen, "expected_rparen_after_recv")?;
            return Ok(Expr::Recv { channel_name: name });
        }
        if method == "try_send" {
            let value = self.expression()?;
            self.consume(
                TokenKind::RightParen,
                "expected_rparen_after_try_send_value",
            )?;
            return Ok(Expr::TrySend {
                channel_name: name,
                value: Box::new(value),
            });
        }
        if method == "try_recv" {
            self.consume(TokenKind::RightParen, "expected_rparen_after_try_recv")?;
            return Ok(Expr::TryRecv { channel_name: name });
        }
        if method == "timeout_recv" {
            let timeout_ms = self.expression()?;
            self.consume(TokenKind::RightParen, "expected_rparen_after_timeout_recv")?;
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
        self.consume(
            TokenKind::RightParen,
            "expected_rparen_after_method_arguments",
        )?;
        Ok(Expr::QualifiedCall {
            module: name,
            function: method,
            args,
        })
    }

    pub(super) fn consume_integer_literal(&mut self, expected: &str) -> Result<i64, ParseError> {
        let token = self.consume(TokenKind::Integer, expected)?.clone();
        token
            .integer_value()
            .and_then(|value| i64::try_from(value).ok())
            .ok_or_else(|| ParseError::InvalidInteger {
                literal: token.lexeme.clone(),
                line: token.line,
                column: token.column,
            })
    }
}
