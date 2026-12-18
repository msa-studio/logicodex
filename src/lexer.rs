// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
mod error;
mod lexicon;
mod literals;
mod scanner;
mod token;

pub use error::LexError;
pub use lexicon::Lexicon;
pub use scanner::Lexer;
pub use token::{Token, TokenKind};

#[cfg(test)]
mod tests {
    use super::{Lexer, Lexicon, TokenKind};
    use std::path::Path;

    fn token_kinds_for(source: &str) -> Vec<TokenKind> {
        let lexicon = Lexicon::from_path(Path::new("dict/core_map.json"))
            .expect("core_map.json should load for lexer tests");
        Lexer::new(source, &lexicon)
            .tokenize()
            .expect("source should tokenize")
            .into_iter()
            .map(|token| token.kind)
            .collect()
    }

    #[test]
    fn token_expansion_aliases_normalize_to_canonical_kinds() {
        let kinds = token_kinds_for(
            "while selagi loop ulang break henti continue langkau && dan || atau & bit_dan | bit_atau << anjak_kiri >> anjak_kanan struct bentuk enum pilihan true benar false palsu unsafe berisiko extern luar",
        );
        assert_eq!(
            kinds,
            vec![
                TokenKind::While,
                TokenKind::While,
                TokenKind::Loop,
                TokenKind::Loop,
                TokenKind::Break,
                TokenKind::Break,
                TokenKind::Continue,
                TokenKind::Continue,
                TokenKind::And,
                TokenKind::And,
                TokenKind::Or,
                TokenKind::Or,
                TokenKind::BitAnd,
                TokenKind::BitAnd,
                TokenKind::BitOr,
                TokenKind::BitOr,
                TokenKind::ShiftL,
                TokenKind::ShiftL,
                TokenKind::ShiftR,
                TokenKind::ShiftR,
                TokenKind::Struct,
                TokenKind::Struct,
                TokenKind::Enum,
                TokenKind::Enum,
                TokenKind::True,
                TokenKind::True,
                TokenKind::False,
                TokenKind::False,
                TokenKind::Unsafe,
                TokenKind::Unsafe,
                TokenKind::Extern,
                TokenKind::Extern,
                TokenKind::Eof,
            ]
        );
    }
}
