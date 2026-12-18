use super::{LexError, Lexicon, Token, TokenKind};

pub struct Lexer<'a> {
    source: &'a str,
    chars: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
    lexicon: &'a Lexicon,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str, lexicon: &'a Lexicon) -> Self {
        Self {
            source,
            chars: source.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
            lexicon,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        while !self.is_at_end() {
            let ch = self.peek();
            match ch {
                ' ' | '\t' => {
                    self.advance();
                }
                '\r' => {
                    let line = self.line;
                    let column = self.column;
                    self.advance();
                    if !self.is_at_end() && self.peek() == '\n' {
                        self.advance_line();
                    } else {
                        self.line += 1;
                        self.column = 1;
                    }
                    tokens.push(Token::new(TokenKind::Newline, "\n", line, column));
                }
                '\n' => {
                    let line = self.line;
                    let column = self.column;
                    self.advance_line();
                    tokens.push(Token::new(TokenKind::Newline, "\n", line, column));
                }
                '#' => {
                    self.skip_comment();
                }
                '/' if self.peek_next() == Some('/') => {
                    self.skip_comment();
                }
                '"' => tokens.push(self.string_literal()?),
                c if c.is_ascii_digit() => {
                    // `a.0.1` is field access, not the decimal `0.1`.
                    let after_dot = tokens.last().is_some_and(|t| t.kind == TokenKind::Dot);
                    tokens.push(self.integer(after_dot)?)
                }
                c if is_ident_start(c) => tokens.push(self.identifier_or_keyword()),
                _ => {
                    if let Some(token) = self.symbolic() {
                        tokens.push(token);
                    } else {
                        return Err(LexError::UnexpectedCharacter {
                            ch,
                            line: self.line,
                            column: self.column,
                        });
                    }
                }
            }
        }
        tokens.push(Token::new(TokenKind::Eof, "", self.line, self.column));
        Ok(tokens)
    }

    fn is_at_end(&self) -> bool {
        self.index >= self.chars.len()
    }
    fn peek(&self) -> char {
        self.chars[self.index]
    }
    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    fn advance(&mut self) -> char {
        let ch = self.chars[self.index];
        self.index += 1;
        self.column += 1;
        ch
    }

    fn advance_line(&mut self) {
        self.index += 1;
        self.line += 1;
        self.column = 1;
    }

    fn skip_comment(&mut self) {
        while !self.is_at_end() && self.peek() != '\n' {
            self.advance();
        }
    }

    fn integer(&mut self, after_dot: bool) -> Result<Token, LexError> {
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
        literal
            .parse::<i64>()
            .map_err(|_| LexError::IntegerOverflow {
                literal: literal.clone(),
                line,
                column,
            })?;
        Ok(Token::new(TokenKind::Integer, literal, line, column))
    }

    /// Length of a `f32`/`f64` suffix at the cursor when it ends the word.
    fn float_suffix_len(&self) -> Option<usize> {
        let rest = &self.chars[self.index..];
        match rest {
            ['f', '3', '2', ..] | ['f', '6', '4', ..] => match rest.get(3) {
                Some(c) if c.is_alphanumeric() || *c == '_' => None,
                _ => Some(3),
            },
            _ => None,
        }
    }

    /// Length of an integer type suffix (`i8`..`u64`) at the cursor, if one is
    /// present and ends the word (`10i32`, not `10i32x`).
    fn integer_suffix_len(&self) -> Option<usize> {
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

    fn string_literal(&mut self) -> Result<Token, LexError> {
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

    fn identifier_or_keyword(&mut self) -> Token {
        let start = self.index;
        let line = self.line;
        let column = self.column;
        while !self.is_at_end() && is_ident_continue(self.peek()) {
            self.advance();
        }
        let lexeme: String = self.chars[start..self.index].iter().collect();
        if let Some(kind) = self.lexicon.keyword(&lexeme) {
            return Token::new(kind, lexeme, line, column);
        }
        if let Some(canonical) = self.lexicon.identifier_alias(&lexeme) {
            return Token::new(TokenKind::Identifier, canonical, line, column);
        }
        Token::new(TokenKind::Identifier, lexeme, line, column)
    }

    fn symbolic(&mut self) -> Option<Token> {
        for symbol in &self.lexicon.symbolic_lexemes {
            if self.source[self.byte_offset()..].starts_with(symbol) {
                let line = self.line;
                let column = self.column;
                for _ in symbol.chars() {
                    self.advance();
                }
                let kind = self
                    .lexicon
                    .keyword(symbol)
                    .expect("symbol must be present in lexeme map");
                return Some(Token::new(kind, symbol.clone(), line, column));
            }
        }
        None
    }

    fn byte_offset(&self) -> usize {
        self.chars[..self.index].iter().map(|c| c.len_utf8()).sum()
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}
