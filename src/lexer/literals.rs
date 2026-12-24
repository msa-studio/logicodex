//! Numeric and string literal scanning, as Lexer methods. Suffix rules live here; character dispatch stays in scanner.rs. New literal forms extend here.
use super::{LexError, Lexer, Token, TokenKind};

impl<'a> Lexer<'a> {
    pub(super) fn integer(&mut self, after_dot: bool) -> Result<Token, LexError> {
        let start = self.index;
        let line = self.line;
        let column = self.column;
        while !self.is_at_end() && self.peek().is_ascii_digit() {
            self.advance();
        }
        // Decimal literal: `.` must be followed immediately by a digit, so
        // `9.field` and `9.` keep their field-access meaning.
        if !after_dot
            && self.chars.get(self.index) == Some(&'.')
            && self.peek_next().is_some_and(|c| c.is_ascii_digit())
        {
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
        let literal: String = self.chars[start..self.index].iter().collect();
        let value = literal
            .parse::<u64>()
            .map_err(|_| LexError::IntegerOverflow {
                literal: literal.clone(),
                line,
                column,
            })?;
        if value > (i64::MAX as u64) + 1 {
            return Err(LexError::IntegerOverflow {
                literal,
                line,
                column,
            });
        }
        Ok(Token::new(TokenKind::Integer, literal, line, column))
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
