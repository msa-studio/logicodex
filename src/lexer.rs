// =========================================================================
// Project: Logicodex Language Engine
// Pipeline: single HIR compilation engine (.ldx -> AST -> HIR -> LLVM)
// Architect & Creator: Mohamad Supardi Abdul (mymsastudio@gmail.com)
// Copyright (c) 2026. All Rights Reserved.
// Licensed under permissive dual-license: MIT & Apache License 2.0
// =========================================================================
//! Lexer coordinator: declares sealed children and re-exports LexError, Lexicon, Lexer, Token, TokenKind only. Scanning logic lives in children; never import them from outside lexer.
mod error;
mod lexicon;
mod literals;
mod scanner;
#[cfg(test)]
mod tests;
mod token;

pub use error::LexError;
pub use lexicon::Lexicon;
pub(crate) use scanner::is_word;
pub use scanner::Lexer;
pub use token::{Token, TokenKind};
