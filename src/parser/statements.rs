//! Statement grammar: let, control flow, match, assignment, unsafe, actor and service statements, and blocks. Declarations and expressions stay in siblings; new statement forms are added here.
use super::*;

impl Parser {
    pub(super) fn unsafe_block(&mut self) -> Result<Stmt, ParseError> {
        self.advance(); // consume 'unsafe'
        let start = self.previous().clone();
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::UnsafeBlock {
            body,
            span: self.span_between(&start, &end),
        })
    }

    /// BUGFIX #2: Peek ahead to detect `buf[index] = value` assignment pattern.
    /// A longer chain (`a[i][j]`, `a[i].f`) is left to the expression parser.
    fn peek_index_assignment(&self) -> bool {
        let current = self.current;
        // Need at least: Identifier [ expr ] = expr
        if current + 4 >= self.tokens.len() {
            return false;
        }
        if self.tokens[current + 1].kind != TokenKind::LeftBracket {
            return false;
        }
        let mut depth = 0usize;
        for (offset, token) in self.tokens.iter().enumerate().skip(current + 1) {
            match token.kind {
                TokenKind::LeftBracket => depth += 1,
                TokenKind::RightBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return !matches!(
                            self.tokens.get(offset + 1).map(|next| &next.kind),
                            Some(TokenKind::LeftBracket | TokenKind::Dot)
                        );
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// The error for an assignment whose target is a chain, found at the operator.
    fn chain_write_error(&self) -> ParseError {
        ParseError::Expected {
            expected: "expected_assignment_target".to_string(),
            found: self.peek().lexeme.clone(),
            line: self.peek().line,
            column: self.peek().column,
        }
    }

    /// Parse `kotak Name { ... }`
    fn actor_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone(); // the actor keyword
        let name = self
            .consume(TokenKind::Identifier, "expected_actor_name_after_actor")?
            .lexeme
            .clone();
        // Optional explicit capture parameters (B.1b): `ACTOR name(ch: T) MULA`.
        // No parentheses = niladic actor (old spawn ABI). Reuses the function
        // parameter grammar: `(name: type, ...)`.
        let mut params = Vec::new();
        if self.matches(TokenKind::LeftParen) {
            if !self.check(TokenKind::RightParen) {
                loop {
                    let param_start = self
                        .consume(TokenKind::Identifier, "expected_parameter_name")?
                        .clone();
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
            self.consume(
                TokenKind::RightParen,
                "expected_rparen_after_actor_parameters",
            )?;
        }
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::Actor {
            name,
            params,
            body,
            span: self.span_between(&start, &end),
        })
    }

    // Service manifest — deterministic network reactor
    fn service_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let name = self
            .consume(TokenKind::Identifier, "expected_service_name")?
            .lexeme
            .clone();
        self.consume(TokenKind::Start, "expected_block_start")?;

        // Parse service fields: port, requires, handler, policy
        let mut port = 0u16;
        let mut requires = None;
        let mut handler = String::new();
        let mut policy = "Block".to_string();

        while !self.check(TokenKind::End) {
            // Field names (port/requires/handler/policy) may lex as keywords or
            // identifiers; accept whichever token appears and match on its lexeme.
            let field = self.advance().lexeme.clone();
            self.consume(TokenKind::Colon, "expected_colon_after_service_field")?;

            match field.to_lowercase().as_str() {
                "port" => {
                    let val = self
                        .consume(TokenKind::Integer, "expected_port_number")?
                        .integer_value();
                    port = val.and_then(|v| u16::try_from(v).ok()).unwrap_or(0);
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

        let end = self.consume(TokenKind::End, "expected_block_end")?.clone();
        Ok(Stmt::Service {
            name,
            port,
            requires,
            handler,
            policy,
            span: self.span_between(&start, &end),
        })
    }

    /// BUGFIX #2: Parse `buf[index] = value` as Stmt::Assign
    fn index_assignment_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.peek().clone();
        let name = self
            .consume(TokenKind::Identifier, "expected_buffer_name")?
            .lexeme
            .clone();
        self.consume(
            TokenKind::LeftBracket,
            "expected_lbracket_after_buffer_name",
        )?;
        let index = self.expression()?;
        self.consume(TokenKind::RightBracket, "expected_rbracket_after_index")?;
        self.consume(TokenKind::Assign, "expected_assign_after_index")?;
        let target_end = self.previous().clone();
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_end = self.previous().clone();
        self.consume_line_terminator("expected_semicolon_after_assignment")?;
        let end = self.previous_statement_end();
        Ok(Stmt::Assign {
            target: Expr::Index {
                base: Box::new(Expr::Variable(name)),
                index: Box::new(index),
            },
            value,
            span: self.span_between(&start, &end),
            target_span: self.span_between(&start, &target_end),
            value_span: self.span_between(&value_start, &value_end),
        })
    }

    /// `place op= value`. The operator is two adjacent tokens, so the
    /// dictionary stays unchanged. Rewinds and returns `None` otherwise.
    fn compound_assignment_statement(&mut self) -> Result<Option<Stmt>, ParseError> {
        if !self.check(TokenKind::Identifier) {
            return Ok(None);
        }
        let saved = self.current;
        let start = self.peek().clone();
        let found = match self.unary() {
            Ok(target) => self.compound_operator().map(|op| (target, op)),
            _ => None,
        };
        if matches!(&found, Some((target, _)) if writes_through_chain(target)) {
            return Err(self.chain_write_error());
        }
        let Some((target, op)) = found.filter(|(target, _)| is_place(target)) else {
            self.current = saved;
            return Ok(None);
        };
        let target_end = self.previous().clone();
        self.advance();
        self.advance();
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_end = self.previous().clone();
        self.consume_line_terminator("expected_semicolon_after_assignment")?;
        let end = self.previous_statement_end();
        Ok(Some(Stmt::CompoundAssign {
            target,
            op,
            value,
            span: self.span_between(&start, &end),
            target_span: self.span_between(&start, &target_end),
            value_span: self.span_between(&value_start, &value_end),
        }))
    }

    fn compound_operator(&self) -> Option<BinaryOp> {
        let (operator, assign) = (
            self.tokens.get(self.current)?,
            self.tokens.get(self.current + 1)?,
        );
        if assign.kind != TokenKind::Assign
            || assign.line != operator.line
            || assign.column != operator.column + operator.lexeme.len()
        {
            return None;
        }
        Some(match operator.lexeme.as_str() {
            "+" => BinaryOp::Add,
            "-" => BinaryOp::Subtract,
            "*" => BinaryOp::Multiply,
            "/" => BinaryOp::Divide,
            "%" => BinaryOp::Modulo,
            "&" => BinaryOp::BitAnd,
            "|" => BinaryOp::BitOr,
            "^" => BinaryOp::BitXor,
            "<<" => BinaryOp::ShiftLeft,
            ">>" => BinaryOp::ShiftRight,
            _ => return None,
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
            .consume(TokenKind::Identifier, "expected_variable_name")?
            .lexeme
            .clone();
        let target_end = self.previous().clone();
        self.consume(TokenKind::Assign, "expected_assign_after_variable")?;
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_end = self.previous().clone();
        self.consume_line_terminator("expected_semicolon_after_assignment")?;
        let end = self.previous_statement_end();
        Ok(Stmt::Assign {
            target: Expr::Variable(name),
            value,
            span: self.span_between(&start, &end),
            target_span: self.span_between(&start, &target_end),
            value_span: self.span_between(&value_start, &value_end),
        })
    }

    pub(super) fn statement(&mut self) -> Result<Stmt, ParseError> {
        let stmt = if self.matches(TokenKind::Let) {
            let start = self.previous().clone();
            self.let_statement(start)?
        } else if self.matches(TokenKind::Print) {
            let start = self.previous().clone();
            self.print_statement(start)?
        } else if self.matches(TokenKind::Return) {
            let start = self.previous().clone();
            self.return_statement(start)?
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
            self.consume_line_terminator("expected_semicolon_after_break")?;
            let end = self.previous_statement_end();
            Stmt::Break {
                span: self.span_between(&start, &end),
            }
        } else if self.matches(TokenKind::Continue) {
            let start = self.previous().clone();
            self.consume_line_terminator("expected_semicolon_after_continue")?;
            let end = self.previous_statement_end();
            Stmt::Continue {
                span: self.span_between(&start, &end),
            }
        } else if self.at_for_loop() {
            self.for_statement()?
        } else if let Some(stmt) = self.compound_assignment_statement()? {
            stmt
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
            if self.check(TokenKind::Assign) && writes_through_chain(&expr) {
                return Err(self.chain_write_error());
            }
            if self.matches(TokenKind::Assign) {
                let value_start = self.peek().clone();
                let value = self.expression()?;
                let value_end = self.previous().clone();
                self.consume_line_terminator("expected_semicolon_after_assignment")?;
                let end = self.previous_statement_end();
                Stmt::Assign {
                    target: expr,
                    value,
                    span: self.span_between(&start, &end),
                    target_span: self.span_between(&start, &target_end),
                    value_span: self.span_between(&value_start, &value_end),
                }
            } else {
                let line_ends = self.critical_depth == 0 && is_call(&expr);
                self.consume_statement_terminator(
                    "expected_semicolon_after_expression",
                    line_ends,
                )?;
                let end = self.previous_statement_end();
                Stmt::ExprStmt {
                    value: expr,
                    span: self.span_between(&start, &end),
                }
            }
        };
        self.consume_layout_separators();
        Ok(stmt)
    }

    /// Ketuk 2: Parse `match expr { Ok(v) => body, Err(e) => body }`
    fn match_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        let value_start = self.peek().clone();
        let value = self.expression()?;
        let value_span = self.part_span(&value_start);
        self.consume(TokenKind::Start, "expected_lbrace_after_match")?;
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
        self.consume(TokenKind::End, "expected_rbrace_after_match_arms")?;
        let end = self.previous().clone();
        let span = self.span_between(&start, &end);
        self.part_spans.insert(span, vec![value_span]);
        Ok(Stmt::Match { value, arms, span })
    }

    fn match_arm(&mut self) -> Result<MatchArm, ParseError> {
        let start = self.peek().clone();
        self.skip_result_path();
        let pattern = if self.matches(TokenKind::Ok) {
            self.consume(TokenKind::LeftParen, "expected_lparen_after_ok")?;
            let binding = self
                .consume(TokenKind::Identifier, "expected_binding_in_ok_pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "expected_rparen_after_ok_binding")?;
            MatchPattern::Ok { binding }
        } else if self.matches(TokenKind::Err) {
            self.consume(TokenKind::LeftParen, "expected_lparen_after_err")?;
            let binding = self
                .consume(TokenKind::Identifier, "expected_binding_in_err_pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "expected_rparen_after_err_binding")?;
            MatchPattern::Err { binding }
        } else if self.check(TokenKind::Identifier)
            && (self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Dot)
                || self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Colon)
                    && self.tokens.get(self.current + 2).map(|t| t.kind) == Some(TokenKind::Colon))
        {
            let mut segments = vec![self.advance().lexeme.clone()];
            while self.matches(TokenKind::Dot) {
                let segment =
                    self.consume(TokenKind::Identifier, "expected_enum_name_after_dot")?;
                segments.push(segment.lexeme.clone());
            }
            let enum_name = segments.pop().unwrap_or_default();
            self.consume(TokenKind::Colon, "expected_path_after_enum_name")?;
            self.consume(TokenKind::Colon, "expected_path_after_enum_name")?;
            let variant = self
                .consume(TokenKind::Identifier, "expected_variant_name_after_path")?
                .lexeme
                .clone();
            let mut bindings = Vec::new();
            if self.matches(TokenKind::LeftParen) {
                loop {
                    bindings.push(
                        self.consume(TokenKind::Identifier, "expected_binding_in_variant_pattern")?
                            .lexeme
                            .clone(),
                    );
                    if !self.matches(TokenKind::Comma) {
                        break;
                    }
                }
                self.consume(
                    TokenKind::RightParen,
                    "expected_rparen_after_variant_binding",
                )?;
            }
            if segments.is_empty() {
                MatchPattern::Variant {
                    enum_name,
                    variant,
                    bindings,
                }
            } else {
                MatchPattern::QualifiedVariant {
                    module: segments.join("."),
                    enum_name,
                    variant,
                    bindings,
                }
            }
        } else if self.check(TokenKind::Identifier) && self.peek().lexeme == "Some" {
            self.advance();
            self.consume(TokenKind::LeftParen, "expected_lparen_after_some")?;
            let binding = self
                .consume(TokenKind::Identifier, "expected_binding_in_some_pattern")?
                .lexeme
                .clone();
            self.consume(TokenKind::RightParen, "expected_rparen_after_some_binding")?;
            MatchPattern::Some { binding }
        } else if self.check(TokenKind::Identifier) && self.peek().lexeme == "None" {
            self.advance();
            MatchPattern::None
        } else if self.matches(TokenKind::Underscore) {
            MatchPattern::Wildcard
        } else if self.matches(TokenKind::Integer) {
            let token = self.previous();
            let value = token
                .integer_value()
                .and_then(|value| i64::try_from(value).ok())
                .ok_or_else(|| ParseError::InvalidInteger {
                    literal: token.lexeme.clone(),
                    line: token.line,
                    column: token.column,
                })?;
            MatchPattern::Literal(Expr::Integer(value))
        } else if self.check(TokenKind::TypedInteger) && self.peek().lexeme.starts_with('\'') {
            self.advance();
            MatchPattern::Literal(self.typed_integer(false)?)
        } else if self.matches(TokenKind::StringLiteral) {
            MatchPattern::Literal(Expr::StringLiteral(self.previous().lexeme.clone()))
        } else if self.matches(TokenKind::Identifier) {
            MatchPattern::Identifier(self.previous().lexeme.clone())
        } else {
            return Err(ParseError::Expected {
                expected: "expected_match_pattern".to_string(),
                found: self.peek().lexeme.clone(),
                line: self.peek().line,
                column: self.peek().column,
            });
        };
        self.consume(TokenKind::ArrowFat, "expected_arrow_after_match_pattern")?;
        // Body: either a single expression or a block
        let body = if self.check(TokenKind::Start) {
            let stmts = self.block()?;
            stmts
        } else {
            let expr_start = self.peek().clone();
            let expr = self.expression()?;
            let end = self.previous().clone();
            vec![Stmt::ExprStmt {
                value: expr,
                span: self.span_between(&expr_start, &end),
            }]
        };
        let end = self.previous().clone();
        Ok(MatchArm {
            pattern,
            body,
            span: self.span_between(&start, &end),
        })
    }

    /// A use of `Some`/`None` parses as the constructor, so neither can be declared.
    pub(super) fn binding_name(&mut self, context: &str) -> Result<Token, ParseError> {
        let token = self.consume(TokenKind::Identifier, context)?.clone();
        if matches!(token.lexeme.as_str(), "Some" | "None") {
            return Err(ParseError::Expected {
                expected: context.to_string(),
                found: token.lexeme,
                line: token.line,
                column: token.column,
            });
        }
        Ok(token)
    }

    fn let_statement(&mut self, start: Token) -> Result<Stmt, ParseError> {
        let name = self.binding_name("expected_variable_name")?.lexeme;
        let declared_type = if self.matches(TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.consume(TokenKind::Assign, "expected_assign")?;
        let initializer_start = self.peek().clone();
        let value = self.expression()?;
        let initializer_end = self.previous().clone();
        self.consume_line_terminator("expected_semicolon_after_let")?;
        let end = self.previous_statement_end();
        Ok(Stmt::Let {
            name,
            declared_type,
            value,
            span: self.span_between(&start, &end),
            initializer_span: self.span_between(&initializer_start, &initializer_end),
        })
    }

    fn print_statement(&mut self, start: Token) -> Result<Stmt, ParseError> {
        let value = self.expression()?;
        self.consume_line_terminator("expected_semicolon_after_print")?;
        let end = self.previous_statement_end();
        Ok(Stmt::Print {
            value,
            span: self.span_between(&start, &end),
        })
    }

    fn return_statement(&mut self, start: Token) -> Result<Stmt, ParseError> {
        let value = self.expression()?;
        self.consume_line_terminator("expected_semicolon_after_return")?;
        let end = self.previous_statement_end();
        Ok(Stmt::Return {
            value,
            span: self.span_between(&start, &end),
        })
    }

    fn if_statement(&mut self) -> Result<Stmt, ParseError> {
        let condition_start = self.peek().clone();
        let condition = self.expression()?;
        let condition_span = self.span_between(&condition_start, &self.previous_statement_end());
        self.matches(TokenKind::Then);
        self.consume_newlines();
        let then_branch = self.block()?;
        self.consume_newlines();
        let else_branch = if self.matches(TokenKind::Else) {
            self.consume_newlines();
            if self.matches(TokenKind::If) {
                // `else if` is the nested form without its block.
                vec![self.nested(Self::if_statement)?]
            } else {
                self.block()?
            }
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
        let start = self.previous().clone();
        let condition_start = self.peek().clone();
        let condition = self.expression()?;
        let condition_span = self.part_span(&condition_start);
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        let span = self.span_between(&start, &end);
        self.part_spans.insert(span, vec![condition_span]);
        Ok(Stmt::While {
            condition,
            body,
            span,
        })
    }

    fn loop_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::Loop {
            body,
            span: self.span_between(&start, &end),
        })
    }

    /// `for x in`. The words are matched here, not lexed as keywords, so they
    /// stay ordinary names everywhere else.
    fn at_for_loop(&self) -> bool {
        let word = |offset: usize, text: &str| {
            self.tokens
                .get(self.current + offset)
                .is_some_and(|t| t.kind == TokenKind::Identifier && t.lexeme == text)
        };
        word(0, "for")
            && self
                .tokens
                .get(self.current + 1)
                .is_some_and(|t| t.kind == TokenKind::Identifier)
            && word(2, "in")
    }

    fn for_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.advance().clone();
        let variable = self.binding_name("expected_loop_variable")?.lexeme;
        self.advance(); // `in`
        let from_start = self.peek().clone();
        let from = self.expression()?;
        let from_span = self.part_span(&from_start);
        if !self.at_range() {
            return Err(ParseError::Expected {
                expected: "expected_range_in_loop".to_string(),
                found: self.peek().lexeme.clone(),
                line: self.peek().line,
                column: self.peek().column,
            });
        }
        self.advance();
        self.advance();
        let to_start = self.peek().clone();
        let to = self.expression()?;
        let to_span = self.part_span(&to_start);
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        let span = self.span_between(&start, &end);
        self.part_spans.insert(span, vec![from_span, to_span]);
        Ok(Stmt::For {
            variable,
            iterable: Expr::Range {
                start: Box::new(from),
                end: Box::new(to),
            },
            body,
            span,
        })
    }

    pub(super) fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.nested(Self::block_body)
    }

    fn block_body(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.consume(TokenKind::Start, "expected_block_start")?;
        self.consume_layout_separators();
        let mut statements = Vec::new();
        while !self.is_at_end() && !self.check(TokenKind::End) {
            self.consume_layout_separators();
            if self.check(TokenKind::End) || self.is_at_end() {
                break;
            }
            statements.push(self.declaration_or_statement()?);
        }
        self.consume(TokenKind::End, "expected_block_end")?;
        Ok(statements)
    }
}

/// Element chains can be read, not written. A parenthesised field of an element,
/// `(a[i]).f`, was writable before chains existed and stays so.
fn writes_through_chain(mut place: &Expr) -> bool {
    while let Expr::Grouped(inner) = place {
        place = inner;
    }
    let (mut field, mut grouped) = (false, false);
    loop {
        match place {
            Expr::Grouped(inner) => (grouped, place) = (true, &**inner),
            Expr::FieldAccess { base, .. } => (field, place) = (true, &**base),
            Expr::Index { base, .. } => {
                return !matches!(**base, Expr::Variable(_)) || (field && !grouped)
            }
            _ => return false,
        }
    }
}

/// The call forms that a line ending may end without `;`.
fn is_call(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Call { .. }
            | Expr::QualifiedCall { .. }
            | Expr::MethodCall { .. }
            | Expr::Spawn { .. }
            | Expr::Send { .. }
            | Expr::Recv { .. }
            | Expr::TrySend { .. }
            | Expr::TryRecv { .. }
            | Expr::TimeoutRecv { .. }
            | Expr::Sleep { .. }
            | Expr::Yield
    )
}

/// The targets `=` accepts: a name, its fields, or one element of a name.
fn is_place(expr: &Expr) -> bool {
    match expr {
        Expr::Variable(_) => true,
        Expr::FieldAccess { base, .. } => is_place(base) && !matches!(**base, Expr::Index { .. }),
        Expr::Index { base, .. } => matches!(**base, Expr::Variable(_)),
        _ => false,
    }
}
