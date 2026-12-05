#![doc = include_str!("../README.md")]

pub mod ast;
pub mod codes;
mod core;
mod decl;
mod expr;
pub mod format;
pub mod lexer;
mod stmt;
mod types;

pub use ast::Ast;
use ast::File;
use core::Parser;
use lexer::{SourceToken, lex, source_tokens};
use wb_base::Diagnostic;

/// What one parse gives: the tree (best effort even when there are diagnostics) and the findings.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub ast: Ast,
    pub file: File,
    /// Sorted by start offset; ties keep the order they were found in.
    pub diagnostics: Vec<Diagnostic>,
    /// Every token with its byte span, comments included, in source order.
    pub tokens: Vec<SourceToken>,
}

impl Parsed {
    /// No diagnostics.
    pub fn ok(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Parses one Bench file. Never panics: problems come back as diagnostics.
pub fn parse(src: &str) -> Parsed {
    let lexed = lex(src, 0, src.len());
    let tokens = source_tokens(&lexed);
    let mut p = Parser::new(src, lexed.tokens);
    let file = p.parse_file();
    let mut diagnostics = lexed.diagnostics;
    diagnostics.append(&mut p.diags);
    // A stable sort: findings at one offset keep the order they were made in.
    diagnostics.sort_by_key(|d| d.range.start);
    Parsed {
        ast: p.ast,
        file,
        diagnostics,
        tokens,
    }
}
