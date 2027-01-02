//! Lexer: character cursor and tokenize() loop turning source into tokens. Lexeme lookup goes through Lexicon; literal rules live in literals.rs. New punctuation dispatch is added here.
use super::{LexError, Lexicon, Token, TokenKind};

pub struct Lexer<'a> {
    pub(super) chars: Vec<char>,
    pub(super) index: usize,
    pub(super) line: usize,
    pub(super) column: usize,
    pub(super) lexicon: &'a Lexicon,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str, lexicon: &'a Lexicon) -> Self {
        Self {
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
                '?' => {
                    let (line, column) = (self.line, self.column);
                    self.advance();
                    tokens.push(Token::new(TokenKind::Question, "?", line, column));
                }
                '"' => tokens.push(self.string_literal()?),
                '\'' => tokens.push(self.char_literal()?),
                c if c.is_ascii_digit() => {
                    // `a.0.1` is field access, not the decimal `0.1`.
                    let after_dot = tokens.last().is_some_and(|t| t.kind == TokenKind::Dot);
                    tokens.push(self.integer(after_dot)?)
                }
                c if is_ident_start(c) => tokens.push(self.identifier_or_keyword()),
                _ => {
                    if let Some(token) = self.symbolic() {
                        tokens.push(token);
                    } else if ch == '^' {
                        return Err(LexError::XorSign {
                            assign: self.peek_next() == Some('='),
                            line: self.line,
                            column: self.column,
                        });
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
        self.spell_loop_heads(&mut tokens);
        reject_unsigned_i64_min(&tokens)?;
        tokens.push(Token::new(TokenKind::Eof, "", self.line, self.column));
        Ok(tokens)
    }

    pub(super) fn is_at_end(&self) -> bool {
        self.index >= self.chars.len()
    }
    pub(super) fn peek(&self) -> char {
        self.chars[self.index]
    }
    pub(super) fn peek_next(&self) -> Option<char> {
        self.chars.get(self.index + 1).copied()
    }

    pub(super) fn advance(&mut self) -> char {
        let ch = self.chars[self.index];
        self.index += 1;
        self.column += 1;
        ch
    }

    pub(super) fn advance_line(&mut self) {
        self.index += 1;
        self.line += 1;
        self.column = 1;
    }

    fn skip_comment(&mut self) {
        while !self.is_at_end() && self.peek() != '\n' {
            self.advance();
        }
    }

    /// Length of a `f32`/`f64` suffix at the cursor when it ends the word.

    /// Length of an integer type suffix (`i8`..`u64`) at the cursor, if one is
    /// present and ends the word (`10i32`, not `10i32x`).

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
        let alias = self.lexicon.identifier_alias(&lexeme);
        // Loop words are spelled only in a loop head; see `spell_loop_heads`.
        if let Some(canonical) = alias.filter(|word| !matches!(*word, "for" | "in")) {
            return Token::new(TokenKind::Identifier, canonical, line, column);
        }
        Token::new(TokenKind::Identifier, lexeme, line, column)
    }

    /// `for` and `in` are loop words only in the head `for x in`, so their
    /// dictionary spellings are canonicalised there and stay names elsewhere.
    fn spell_loop_heads(&self, tokens: &mut [Token]) {
        let means = |token: &Token, word: &str| {
            let alias = self.lexicon.identifier_alias(&token.lexeme);
            token.kind == TokenKind::Identifier && alias.unwrap_or(&token.lexeme) == word
        };
        for at in 2..tokens.len() {
            if means(&tokens[at - 2], "for")
                && tokens[at - 1].kind == TokenKind::Identifier
                && means(&tokens[at], "in")
            {
                tokens[at - 2].lexeme = "for".to_string();
                tokens[at].lexeme = "in".to_string();
            }
        }
    }

    fn symbolic(&mut self) -> Option<Token> {
        for symbol in &self.lexicon.symbolic_lexemes {
            if symbol
                .chars()
                .enumerate()
                .all(|(offset, expected)| self.chars.get(self.index + offset) == Some(&expected))
            {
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
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// The scanner reads `text` as exactly one identifier or keyword.
pub(crate) fn is_word(text: &str) -> bool {
    text.starts_with(is_ident_start) && text.chars().all(is_ident_continue)
}

/// 2^63 is a literal only as the operand of a unary minus (`I64::MIN`).
fn reject_unsigned_i64_min(tokens: &[Token]) -> Result<(), LexError> {
    use TokenKind::{Identifier, Integer, Minus, RightBracket, RightParen, TypedInteger};
    let ends_operand = |token: &Token| {
        matches!(
            token.kind,
            Identifier | Integer | TypedInteger | RightParen | RightBracket
        )
    };
    // `for x in`: the bound that follows is a new expression.
    let ends_loop_head = |at: usize| {
        at > 1
            && tokens[at].lexeme == "in"
            && tokens[at - 1].kind == Identifier
            && tokens[at - 2].kind == Identifier
            && tokens[at - 2].lexeme == "for"
    };
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != Integer || token.integer_value() != Some(1 << 63) {
            continue;
        }
        let negated = index > 0
            && tokens[index - 1].kind == Minus
            && !(index > 1 && ends_operand(&tokens[index - 2]) && !ends_loop_head(index - 2));
        if !negated {
            return Err(LexError::IntegerOverflow {
                literal: token.lexeme.clone(),
                line: token.line,
                column: token.column,
            });
        }
    }
    Ok(())
}
