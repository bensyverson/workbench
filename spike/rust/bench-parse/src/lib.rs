// Bench's lexer and parser in Rust, a measurement spike. Raw wasm exports only:
// `alloc`/`free` move UTF-16 source units in, `parse` returns a pointer to
// the result JSON (`result_len` says how long), `parse_only` times parsing alone.

mod core;
mod decl;
mod expr;
mod lexer;
mod stmt;
mod tree;
mod types;

use crate::core::{Parser, TOO_DEEP};
use crate::tree::{json_diag, json_node, Diag, LineTable};

pub struct Parsed {
    pub tree: tree::Node,
    pub diags: Vec<Diag>,
}

/// Parses one Bench file from UTF-16 code units; never panics on bad input.
pub fn parse_units(src: &[u16], lines: &LineTable) -> Parsed {
    let lexed = lexer::lex(src, lines, 0, src.len());
    let lex_diags = lexed.diags;
    let mut p = Parser::new(src, lexed.tokens, lines, Vec::new());
    let tree = p.parse_file();
    let mut all = lex_diags;
    all.append(&mut p.diags);
    all.sort_by_key(|d| d.start);
    Parsed { tree, diags: all }
}

pub fn parse_json(src: &[u16]) -> String {
    let lines = LineTable::new(src);
    let r = parse_units(src, &lines);
    let mut out = String::with_capacity(src.len() * 40);
    out.push_str(if r.diags.is_empty() { "{\"ok\":true,\"tree\":" } else { "{\"ok\":false,\"tree\":" });
    json_node(&mut out, &lines, &r.tree);
    out.push_str(",\"diagnostics\":[");
    for (i, d) in r.diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_diag(&mut out, &lines, d);
    }
    out.push_str("]}");
    out
}

/// Parses `iters` times without serializing; returns the node-bearing diag count (to defeat dead-code removal).
pub fn parse_only_count(src: &[u16], iters: u32) -> u32 {
    let mut n = 0;
    for _ in 0..iters {
        let lines = LineTable::new(src);
        let r = parse_units(src, &lines);
        n += r.diags.len() as u32 + r.tree.props.len() as u32;
    }
    n
}

#[allow(dead_code)]
const _: &str = TOO_DEEP;

// ---- raw wasm exports ----

static mut RESULT: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn bp_alloc(units: usize) -> *mut u16 {
    let mut v: Vec<u16> = Vec::with_capacity(units.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub extern "C" fn bp_free(ptr: *mut u16, units: usize) {
    unsafe { drop(Vec::from_raw_parts(ptr, 0, units.max(1))) }
}

#[no_mangle]
pub extern "C" fn bp_parse(ptr: *const u16, units: usize) -> *const u8 {
    let src = unsafe { std::slice::from_raw_parts(ptr, units) };
    let json = parse_json(src);
    #[allow(static_mut_refs)]
    unsafe {
        RESULT = json.into_bytes();
        RESULT.as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn bp_result_len() -> usize {
    #[allow(static_mut_refs)]
    unsafe {
        RESULT.len()
    }
}

#[no_mangle]
pub extern "C" fn bp_parse_only(ptr: *const u16, units: usize, iters: u32) -> u32 {
    let src = unsafe { std::slice::from_raw_parts(ptr, units) };
    parse_only_count(src, iters)
}
