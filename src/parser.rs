// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
//! Parser coordinator: Parser, ParseError, CompilerPipeline and nesting limit; grammar lives in sealed children. Never import children from outside parser; new grammar goes in the matching child.
use crate::ast::{
    BinaryOp, Expr, ExternFnDecl, GenericParam, GenericVariant, MatchArm, MatchPattern, Param,
    ParamMode, Program, Stmt, Type,
};
use crate::lexer::{LexError, Token, TokenKind};
use crate::span::{Diagnostic, DiagnosticCode, FileId, PartSpans, Severity, Span};
use thiserror::Error;

mod cursor;
mod declarations;
mod expressions;
mod statements;
mod type_syntax;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilerPipeline {
    /// The one engine: full grammar + HIR lowering.
    Hir,
}

impl Default for CompilerPipeline {
    fn default() -> Self {
        CompilerPipeline::Hir
    }
}

/// Maximum recursive nesting (expressions, unary operators, blocks) the parser
/// accepts. Far above real programs; keeps the HIR and gate recursion over the
/// same tree inside the 8 MB main-thread stack, including debug builds.
pub(crate) const MAX_NESTING_DEPTH: usize = 128;

/// Operators in one unparenthesized chain, `a + b + c + ...` or `a.b.c...`. The
/// tree is that deep and every later phase walks it, on the stack that `main` gives.
pub(crate) const MAX_CHAIN_HEIGHT: usize = 4096;

// Here, not in the lexer, which does not depend on `span`.
impl LexError {
    /// The diagnostic of this error. A dictionary error has no source
    /// position, so its span is unknown.
    pub fn diagnostic(&self, file: FileId) -> Diagnostic {
        let span = self
            .position()
            .map_or_else(Span::unknown, |(line, column, width)| {
                let line = line as u32;
                Span::new(file, line, column as u32, line, (column + width) as u32)
            });
        let (key, fields) = self.parts();
        Diagnostic::from_catalog(
            DiagnosticCode::ParserUnsupportedFeature,
            Severity::Error,
            key,
            fields,
            span,
        )
    }
}

/// `expected` holds a catalog label id.
#[derive(Debug, Error)]
pub enum ParseError {
    #[error("{}", crate::messages::data("parser.expected_token", &[("expected", .expected.clone()), ("found", .found.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    Expected {
        expected: String,
        found: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::data("parser.unexpected_token", &[("found", .found.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    Unexpected {
        found: String,
        line: usize,
        column: usize,
    },
    #[error("{}", crate::messages::data("parser.nesting_too_deep", &[("limit", MAX_NESTING_DEPTH.to_string())]))]
    NestingTooDeep,
    #[error("{}", crate::messages::data("parser.nesting_too_deep", &[("limit", MAX_CHAIN_HEIGHT.to_string())]))]
    ChainTooLong,
    #[error("{}", crate::messages::data("parser.invalid_integer", &[("literal", .literal.clone()), ("line", .line.to_string()), ("column", .column.to_string())]))]
    InvalidInteger {
        literal: String,
        line: usize,
        column: usize,
    },
    /// A word of the language stands where a name is declared or expected.
    #[error("{}", crate::messages::data("parser.word_as_name", &[("word", .word.clone())]))]
    WordAsName {
        word: String,
        line: usize,
        column: usize,
    },
    /// `..` without `<` or `=` directly behind it.
    #[error("{}", crate::messages::data("parser.range_end", &[]))]
    RangeEnd { line: usize, column: usize },
}

impl ParseError {
    /// The diagnostic of this error. `at` is the parser's current token, the
    /// position of an error that stores none.
    pub fn diagnostic(&self, file: FileId, at: &Token) -> Diagnostic {
        let number = |name, value: &usize| (name, value.to_string());
        let (key, fields, line, column, text) = match self {
            Self::Expected {
                expected,
                found,
                line,
                column,
            } => (
                "parser.expected_token",
                vec![
                    ("expected", expected.clone()),
                    ("found", found.clone()),
                    number("line", line),
                    number("column", column),
                ],
                *line,
                *column,
                found.as_str(),
            ),
            Self::Unexpected {
                found,
                line,
                column,
            } => (
                "parser.unexpected_token",
                vec![
                    ("found", found.clone()),
                    number("line", line),
                    number("column", column),
                ],
                *line,
                *column,
                found.as_str(),
            ),
            Self::NestingTooDeep => (
                "parser.nesting_too_deep",
                vec![("limit", MAX_NESTING_DEPTH.to_string())],
                at.line,
                at.column,
                at.lexeme.as_str(),
            ),
            Self::ChainTooLong => (
                "parser.nesting_too_deep",
                vec![("limit", MAX_CHAIN_HEIGHT.to_string())],
                at.line,
                at.column,
                at.lexeme.as_str(),
            ),
            Self::InvalidInteger {
                literal,
                line,
                column,
            } => (
                "parser.invalid_integer",
                vec![
                    ("literal", literal.clone()),
                    number("line", line),
                    number("column", column),
                ],
                *line,
                *column,
                literal.as_str(),
            ),
            Self::WordAsName { word, line, column } => (
                "parser.word_as_name",
                vec![("word", word.clone())],
                *line,
                *column,
                word.as_str(),
            ),
            Self::RangeEnd { line, column } => {
                ("parser.range_end", Vec::new(), *line, *column, "..")
            }
        };
        let width = text.trim_end().chars().count().max(1);
        Diagnostic::from_catalog(
            DiagnosticCode::ParserUnsupportedFeature,
            Severity::Error,
            key,
            fields,
            Span::new(
                file,
                line as u32,
                column as u32,
                line as u32,
                (column + width) as u32,
            ),
        )
    }
}

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    critical_depth: usize,
    nesting_depth: usize,
    /// Height of the longest operator or postfix chain read since the enclosing
    /// chain last took it (see `left_chain`).
    chain_height: usize,
    pipeline: CompilerPipeline,
    file: FileId,
    /// Statement span to the spans the AST does not carry: a `while`
    /// condition, or the two bounds of a `for`.
    part_spans: PartSpans,
    /// The integer parameters of the declaration being read.
    const_params: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::Parser;
    use crate::lexer::{Lexer, Lexicon, Token, TokenKind};
    use std::path::Path;

    fn parse_source(source: &str) -> Result<(), String> {
        let lexicon =
            Lexicon::from_path(Path::new("dict/core_map.json")).map_err(|e| e.to_string())?;
        let tokens = Lexer::new(source, &lexicon)
            .tokenize()
            .map_err(|e| e.to_string())?;
        Parser::new(tokens)
            .parse()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    #[test]
    fn accepts_beginner_newline_separators_and_trailing_eof_layout() {
        let source = "MULA\nBINA x = 1\nPAPAR x\nTAMAT\n\n\t  \r\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_if_then_block_start_on_following_line() {
        let source = "MULA\nBINA x = 1\nJIKA x > 0 MAKA\nMULA\nPAPAR x\nTAMAT\nMELAINKAN\nMULA\nPAPAR 0\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_expert_let_ended_by_the_line() {
        let source = "{\nlet x = 1\n}\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn keeps_critical_hardware_zone_statements_semicolon_mandatory() {
        let source = "MULA\nZON_PERKAKASAN MULA\nBINA gpio_addr: I32 = addr 65280\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_err());

        let strict_source =
            "MULA\nZON_PERKAKASAN MULA\nBINA gpio_addr: I32 = addr 65280;\nPAPAR gpio_addr;\nTAMAT\nTAMAT\n";
        assert!(
            parse_source(strict_source).is_ok(),
            "{:?}",
            parse_source(strict_source)
        );
    }

    #[test]
    fn accepts_duplicate_blank_lines_crlf_and_extra_semicolons() {
        let source = "MULA\r\n\r\n;;\r\nBINA x = 1\r\n\r\nPAPAR x\r\n;;\r\nTAMAT\r\n\r\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_else_block_start_after_blank_line() {
        let source = "MULA\nBINA x = 0\nJIKA x > 1 MAKA\nMULA\nPAPAR x\nTAMAT\nMELAINKAN\n\nMULA\nPAPAR 0\nTAMAT\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    #[test]
    fn accepts_split_control_flow_and_logic_group_operators() {
        let source = "MULA\nBINA x = 0\nSELAGI x < 3 DAN benar MULA\nPAPAR x\nHENTI\nTAMAT\nULANG MULA\nLANGKAU\nTAMAT\nBINA y = (1 << 2) | 1 & 3\nTAMAT\n";
        assert!(parse_source(source).is_ok(), "{:?}", parse_source(source));
    }

    // F-FUZZ-001 (A24-3): `previous()` must be total before the first consume.
    fn eof_only_parser() -> Parser {
        Parser::new(vec![Token::new(TokenKind::Eof, "", 1, 1)])
    }

    #[test]
    fn previous_before_first_consume_returns_first_token() {
        let parser = eof_only_parser();
        assert_eq!(parser.previous().kind, TokenKind::Eof);
    }

    #[test]
    fn advance_at_end_without_consuming_does_not_panic() {
        let mut parser = eof_only_parser();
        assert_eq!(parser.advance().kind, TokenKind::Eof);
    }

    #[test]
    fn previous_statement_end_at_start_does_not_panic() {
        let parser = eof_only_parser();
        assert_eq!(parser.previous_statement_end().kind, TokenKind::Eof);
    }
}
