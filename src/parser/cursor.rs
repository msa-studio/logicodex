//! Parser cursor: construction, token navigation, layout and terminator handling, nesting guard. No grammar rules here; productions belong in declarations, statements, expressions or type_syntax.
use super::*;
use crate::lexer::is_word;

impl Parser {
    pub fn new(mut tokens: Vec<Token>) -> Self {
        // A line continues only inside `(` or `[`; a block word ends any open one.
        let mut open = 0usize;
        tokens.retain(|token| {
            match token.kind {
                TokenKind::LeftParen | TokenKind::LeftBracket => open += 1,
                TokenKind::RightParen | TokenKind::RightBracket => open = open.saturating_sub(1),
                TokenKind::Start | TokenKind::End => open = 0,
                TokenKind::Newline => return open == 0,
                _ => {}
            }
            true
        });
        Self {
            tokens,
            current: 0,
            critical_depth: 0,
            nesting_depth: 0,
            chain_height: 0,
            pipeline: CompilerPipeline::default(),
            file: crate::span::FileId(0),
            part_spans: Default::default(),
            const_params: Vec::new(),
        }
    }

    /// The diagnostic of an error this parser returned.
    pub(crate) fn diagnostic(&self, error: &ParseError) -> Diagnostic {
        error.diagnostic(self.file, self.peek())
    }

    pub fn with_file(mut self, file: crate::span::FileId) -> Self {
        self.file = file;
        self
    }

    pub(crate) fn take_part_spans(&mut self) -> PartSpans {
        std::mem::take(&mut self.part_spans)
    }

    pub fn with_pipeline(mut self, pipeline: CompilerPipeline) -> Self {
        self.pipeline = pipeline;
        self
    }

    /// Run `f` one nesting level deeper; the level is released on every exit path.
    /// The enclosing expression or function body already holds one level, so the
    /// limit applies to the constructs generated inside it: 128 are accepted, 129
    /// rejected.
    pub(super) fn nested<T>(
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

    pub(super) fn span_between(&self, start: &Token, end: &Token) -> Span {
        Span::new(
            self.file,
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

    /// The span of a part the AST does not carry, from `start` to the last
    /// token read. A text lexeme has no quotes, so they are added here only:
    /// AST spans stay as they were.
    pub(super) fn part_span(&self, start: &Token) -> Span {
        let end = self.previous();
        let mut span = self.span_between(start, end);
        if end.kind == crate::lexer::TokenKind::StringLiteral {
            span.end_col += 2;
        }
        span
    }

    pub(super) fn previous_statement_end(&self) -> Token {
        let mut index = self.current;
        while index > 0 && self.tokens[index - 1].kind == TokenKind::Newline {
            index -= 1;
        }
        self.tokens[index.saturating_sub(1)].clone()
    }

    pub(super) fn consume_layout_separators(&mut self) {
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

    pub(super) fn consume_newlines(&mut self) {
        while self.matches(TokenKind::Newline) {}
    }

    pub(super) fn consume_trailing_layout(&mut self) {
        self.consume_layout_separators();
    }

    pub(super) fn consume_statement_terminator(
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

    /// `;`, or the end of the line outside hardware zones.
    pub(super) fn consume_line_terminator(&mut self, expected: &str) -> Result<(), ParseError> {
        self.consume_statement_terminator(expected, self.critical_depth == 0)
    }

    pub(super) fn matches(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub(super) fn consume(
        &mut self,
        kind: TokenKind,
        expected: &str,
    ) -> Result<&Token, ParseError> {
        if self.check(kind) {
            return Ok(self.advance());
        }
        let t = self.peek();
        // A literal is no word, and before `begin` or `end` the name is missing.
        let other = matches!(
            t.kind,
            TokenKind::StringLiteral | TokenKind::Start | TokenKind::End
        );
        if kind == TokenKind::Identifier && is_word(&t.lexeme) && !other {
            return Err(ParseError::WordAsName {
                word: t.lexeme.clone(),
                line: t.line,
                column: t.column,
            });
        }
        Err(ParseError::Expected {
            expected: expected.to_string(),
            found: t.lexeme.clone(),
            line: t.line,
            column: t.column,
        })
    }

    pub(super) fn check(&self, kind: TokenKind) -> bool {
        self.peek().kind == kind
    }

    /// A built-in type name before `<`. Its lower-case spelling is an ordinary
    /// name everywhere else, so it counts only in a type with arguments.
    pub(super) fn matches_type_word(&mut self, kind: TokenKind, lower: &str) -> bool {
        let named = self.check(TokenKind::Identifier)
            && self.peek().lexeme == lower
            && self.tokens.get(self.current + 1).map(|t| t.kind) == Some(TokenKind::Less);
        if named || self.check(kind) {
            self.advance();
            return true;
        }
        false
    }

    /// `Result::Ok` and `Result::Err` are the bare forms: skip the `Result::` prefix.
    pub(super) fn skip_result_path(&mut self) {
        let kind = |i: usize| self.tokens.get(self.current + i).map(|t| t.kind);
        let named = self.check(TokenKind::Identifier) && self.peek().lexeme == "result";
        if (kind(0) == Some(TokenKind::Result) || named)
            && kind(1) == Some(TokenKind::Colon)
            && kind(2) == Some(TokenKind::Colon)
            && matches!(kind(3), Some(TokenKind::Ok | TokenKind::Err))
        {
            self.current += 3;
        }
    }

    /// Consume a member/field name after `.`. Field names can collide with
    /// keywords (e.g. gate refs `Net.Send`, `Storage.Baca`); accept any
    /// word-like token (identifier or keyword) but reject punctuation and
    /// numeric/string literals.
    pub(super) fn consume_member_name(&mut self, ctx: &str) -> Result<String, ParseError> {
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

    pub(super) fn advance(&mut self) -> &Token {
        if !self.is_at_end() {
            self.current += 1;
        }
        self.previous()
    }

    pub(super) fn is_at_end(&self) -> bool {
        self.peek().kind == TokenKind::Eof
    }

    pub(super) fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    /// The last consumed token. Before the first consume there is none; the
    /// first token stands in so diagnostics always have a valid span. Total:
    /// never panics for a token stream produced by `Lexer` (which always ends
    /// in `Eof`).
    pub(super) fn previous(&self) -> &Token {
        &self.tokens[self.current.saturating_sub(1)]
    }
}
