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
            span: Self::span_between(&start, &end),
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
            expected: "name or name[index] as the target (writing through an element chain is not yet supported)"
                .to_string(),
            found: self.peek().lexeme.clone(),
            line: self.peek().line,
            column: self.peek().column,
        }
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
                    let param_start = self
                        .consume(TokenKind::Identifier, "parameter name")?
                        .clone();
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
        let start = self.previous().clone();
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

        let end = self
            .consume(TokenKind::End, "block end TAMAT or }")?
            .clone();
        Ok(Stmt::Service {
            name,
            port,
            requires,
            handler,
            policy,
            span: Self::span_between(&start, &end),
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
        self.consume_statement_terminator("; after assignment", false)?;
        let end = self.previous_statement_end();
        Ok(Some(Stmt::CompoundAssign {
            target,
            op,
            value,
            span: Self::span_between(&start, &end),
            target_span: Self::span_between(&start, &target_end),
            value_span: Self::span_between(&value_start, &value_end),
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

    pub(super) fn statement(&mut self) -> Result<Stmt, ParseError> {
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
                let end = self.previous_statement_end();
                Stmt::ExprStmt {
                    value: expr,
                    span: Self::span_between(&start, &end),
                }
            }
        };
        self.consume_layout_separators();
        Ok(stmt)
    }

    /// Ketuk 2: Parse `match expr { Ok(v) => body, Err(e) => body }`
    fn match_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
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
        let end = self.previous().clone();
        Ok(Stmt::Match {
            value,
            arms,
            span: Self::span_between(&start, &end),
        })
    }

    fn match_arm(&mut self) -> Result<MatchArm, ParseError> {
        let start = self.peek().clone();
        self.skip_result_path();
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
            && (self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Dot)
                || self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Colon)
                    && self.tokens.get(self.current + 2).map(|t| t.kind) == Some(TokenKind::Colon))
        {
            let mut segments = vec![self.advance().lexeme.clone()];
            while self.matches(TokenKind::Dot) {
                let segment = self.consume(TokenKind::Identifier, "enum name after '.'")?;
                segments.push(segment.lexeme.clone());
            }
            let enum_name = segments.pop().unwrap_or_default();
            self.consume(TokenKind::Colon, "'::' after enum name")?;
            self.consume(TokenKind::Colon, "'::' after enum name")?;
            let variant = self
                .consume(TokenKind::Identifier, "variant name after '::'")?
                .lexeme
                .clone();
            let mut bindings = Vec::new();
            if self.matches(TokenKind::LeftParen) {
                bindings.push(
                    self.consume(TokenKind::Identifier, "binding name in variant pattern")?
                        .lexeme
                        .clone(),
                );
                self.consume(TokenKind::RightParen, "')' after variant binding")?;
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
            let expr_start = self.peek().clone();
            let expr = self.expression()?;
            let end = self.previous().clone();
            vec![Stmt::ExprStmt {
                value: expr,
                span: Self::span_between(&expr_start, &end),
            }]
        };
        let end = self.previous().clone();
        Ok(MatchArm {
            pattern,
            body,
            span: Self::span_between(&start, &end),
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

    fn let_statement(&mut self, beginner: bool, start: Token) -> Result<Stmt, ParseError> {
        let name = self.binding_name("variable name")?.lexeme;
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
        let condition = self.expression()?;
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::While {
            condition,
            body,
            span: Self::span_between(&start, &end),
        })
    }

    fn loop_statement(&mut self) -> Result<Stmt, ParseError> {
        let start = self.previous().clone();
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::Loop {
            body,
            span: Self::span_between(&start, &end),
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
        let variable = self.binding_name("loop variable")?.lexeme;
        self.advance(); // `in`
        let from = self.expression()?;
        if !self.at_range() {
            return Err(ParseError::Expected {
                expected: "'..' in the loop range".to_string(),
                found: self.peek().lexeme.clone(),
                line: self.peek().line,
                column: self.peek().column,
            });
        }
        self.advance();
        self.advance();
        let to = self.expression()?;
        self.consume_newlines();
        let body = self.block()?;
        let end = self.previous().clone();
        Ok(Stmt::For {
            variable,
            iterable: Expr::Range {
                start: Box::new(from),
                end: Box::new(to),
            },
            body,
            span: Self::span_between(&start, &end),
        })
    }

    pub(super) fn block(&mut self) -> Result<Vec<Stmt>, ParseError> {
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
}

/// The targets `=` accepts: a name, its fields, or one element of a name.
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

fn is_place(expr: &Expr) -> bool {
    match expr {
        Expr::Variable(_) => true,
        Expr::FieldAccess { base, .. } => is_place(base) && !matches!(**base, Expr::Index { .. }),
        Expr::Index { base, .. } => matches!(**base, Expr::Variable(_)),
        _ => false,
    }
}
