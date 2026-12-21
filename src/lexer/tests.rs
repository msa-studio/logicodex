//! Lexer unit tests, compiled under cfg(test) only. Load dict/core_map.json through Lexicon; add new cases instead of rewriting existing assertions.
#[cfg(test)]
mod lexer_tests {
    use super::super::{Lexer, Lexicon, TokenKind};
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
