//! Numeric and string literal scanning, as Lexer methods. Suffix rules live here; character dispatch stays in scanner.rs. New literal forms extend here.
use super::{LexError, Lexer, Token, TokenKind};

impl<'a> Lexer<'a> {
    pub(super) fn integer(&mut self, after_dot: bool) -> Result<Token, LexError> {
        let start = self.index;
        let line = self.line;
        let column = self.column;
        let hex = self.chars[start..].starts_with(&['0', 'x']);
        if hex {
            self.advance();
            self.advance();
            self.digits(16);
            let tail = self
                .chars
                .get(self.index)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
            if tail {
                return Err(self.unexpected_at(self.index, start + 1));
            }
            if self.index == start + 2 {
                return Err(self.unexpected_at(start + 1, start));
            }
            return self.integer_token(start, line, column);
        }
        self.digits(10);
        if self.chars.get(self.index) == Some(&'_') {
            return Err(self.unexpected_at(self.index, start));
        }
        // Decimal literal: `.` must be followed immediately by a digit, so
        // `9.field` and `9.` keep their field-access meaning.
        if !after_dot
            && self.chars.get(self.index) == Some(&'.')
            && self.peek_next().is_some_and(|c| c.is_ascii_digit())
        {
            // `_` separators are for integers only.
            if let Some(at) = self.chars[start..self.index].iter().position(|c| *c == '_') {
                return Err(self.unexpected_at(start + at, start));
            }
            self.advance();
            while !self.is_at_end() && self.peek().is_ascii_digit() {
                self.advance();
            }
            if let Some(suffix_len) = self.float_suffix_len() {
                for _ in 0..suffix_len {
                    self.advance();
                }
            }
            let literal: String = self.chars[start..self.index].iter().collect();
            return Ok(Token::new(TokenKind::Float, literal, line, column));
        }
        if let Some(suffix_len) = self.integer_suffix_len() {
            for _ in 0..suffix_len {
                self.advance();
            }
            let literal: String = self.chars[start..self.index].iter().collect();
            return Ok(Token::new(TokenKind::TypedInteger, literal, line, column));
        }
        self.integer_token(start, line, column)
    }

    fn integer_token(&self, start: usize, line: usize, column: usize) -> Result<Token, LexError> {
        let literal: String = self.chars[start..self.index].iter().collect();
        let token = Token::new(TokenKind::Integer, literal, line, column);
        match token.integer_value() {
            Some(value) if value <= (i64::MAX as u64) + 1 => Ok(token),
            _ => Err(LexError::IntegerOverflow {
                literal: token.lexeme,
                line,
                column,
            }),
        }
    }

    /// Consume digits of `radix`; a `_` is taken only between two digits.
    fn digits(&mut self, radix: u32) {
        let first = self.index;
        let is_digit = |c: Option<&char>| c.is_some_and(|c| c.is_digit(radix));
        while is_digit(self.chars.get(self.index))
            || (self.index > first
                && self.chars.get(self.index) == Some(&'_')
                && is_digit(self.chars.get(self.index - 1))
                && is_digit(self.chars.get(self.index + 1)))
        {
            self.advance();
        }
    }

    /// `'c'`: exactly one ASCII character, a `U8` literal.
    pub(super) fn char_literal(&mut self) -> Result<Token, LexError> {
        let start = self.index;
        let line = self.line;
        let column = self.column;
        let one_ascii = |c: &char| c.is_ascii() && !matches!(c, '\'' | '\n' | '\r');
        if !self.chars.get(start + 1).is_some_and(one_ascii) {
            return Err(self.unexpected_at(start + 1, start));
        }
        if self.chars.get(start + 2) != Some(&'\'') {
            return Err(self.unexpected_at(start + 2, start));
        }
        for _ in 0..3 {
            self.advance();
        }
        let literal: String = self.chars[start..self.index].iter().collect();
        Ok(Token::new(TokenKind::TypedInteger, literal, line, column))
    }

    /// Error at character `at` of the current line, or at `fallback` when `at`
    /// is past the line's end. The cursor is between the two or before both.
    fn unexpected_at(&self, at: usize, fallback: usize) -> LexError {
        let at = match self.chars.get(at) {
            Some('\n' | '\r') | None => fallback,
            Some(_) => at,
        };
        LexError::UnexpectedCharacter {
            ch: self.chars[at],
            line: self.line,
            column: self.column + at - self.index,
        }
    }

    pub(super) fn float_suffix_len(&self) -> Option<usize> {
        let rest = &self.chars[self.index..];
        match rest {
            ['f', '3', '2', ..] | ['f', '6', '4', ..] => match rest.get(3) {
                Some(c) if c.is_alphanumeric() || *c == '_' => None,
                _ => Some(3),
            },
            _ => None,
        }
    }

    pub(super) fn integer_suffix_len(&self) -> Option<usize> {
        let rest = &self.chars[self.index..];
        let len = match rest {
            ['i' | 'u', '8', ..] => 2,
            ['i' | 'u', '1', '6', ..] | ['i' | 'u', '3', '2', ..] | ['i' | 'u', '6', '4', ..] => 3,
            _ => return None,
        };
        match rest.get(len) {
            Some(c) if c.is_alphanumeric() || *c == '_' => None,
            _ => Some(len),
        }
    }

    pub(super) fn string_literal(&mut self) -> Result<Token, LexError> {
        let line = self.line;
        let column = self.column;
        self.advance();
        let start = self.index;
        while !self.is_at_end() {
            if self.peek() == '"' {
                let literal: String = self.chars[start..self.index].iter().collect();
                self.advance();
                return Ok(Token::new(TokenKind::StringLiteral, literal, line, column));
            }
            if self.peek() == '\n' {
                return Err(LexError::UnterminatedString { line, column });
            }
            self.advance();
        }
        Err(LexError::UnterminatedString { line, column })
    }
}
