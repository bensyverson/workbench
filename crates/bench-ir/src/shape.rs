//! A program's shape: what a compiled module of some of its entries depends on, printed without
//! spans or params' build-time values, with the spans kept aside in the order the printer met
//! them. The compiled engine's cache keys on the text, so a slider's edit of a param's literal
//! (which changes that param's build-time value and moves every later span of the file) finds
//! the module it made before; the lowering keeps both in tables a host can rewrite
//! (`bench_lir::rebase`).

use crate::ir::*;
use crate::print::{Mask, function, type_def, value};
use crate::span::SrcSpan;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Write;

/// What a compiled module of some entries depends on, printed, and the spans the print left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// The entries, the functions they reach (with their parameter defaults), the constants those
    /// read, every param and every type and file: no span (a `@` marks where each was) and no
    /// param's build-time value (a `?`). Two programs whose texts are equal lower to the same
    /// code, but for the sites' spans and the params' build-time values.
    pub text: String,
    /// Every span the text leaves out, in the order the printer met them: the spans of two
    /// programs whose texts are equal correspond one for one.
    pub spans: Vec<SrcSpan>,
}

/// The [`Shape`] of `entries` of `p`.
pub fn print_shape(p: &Program, entries: &[&str]) -> Shape {
    // The lowering's own spans: the one it reports a refusal at, and each entry's charge (`0..0`
    // of its file).
    let spans = RefCell::new(vec![SrcSpan::new(0, 0, 0)]);
    let mut out = String::new();
    let mut todo: Vec<FuncId> = Vec::new();
    out.push_str("entries\n");
    for name in entries {
        let Some(idx) = p.entries.iter().position(|(n, _)| n == name) else {
            let _ = writeln!(out, "  {name} missing");
            continue;
        };
        let f = p.entries[idx].1;
        let file = p.entry_files.get(idx).copied().unwrap_or(0);
        spans.borrow_mut().push(SrcSpan::new(file, 0, 0));
        let _ = writeln!(out, "  {name} = f{} file {file} @", f.0);
        todo.push(f);
        for (j, d) in p.entry_defaults.get(idx).into_iter().flatten().enumerate() {
            if let Some(d) = d {
                let _ = writeln!(out, "  {name} default {j} = f{}", d.0);
                todo.push(*d);
            }
        }
    }
    let (funcs, consts) = reached(p, todo);
    out.push_str("files\n");
    for (i, f) in p.files.iter().enumerate() {
        let _ = writeln!(out, "  {i} {f}");
    }
    out.push_str("types\n");
    for (id, ty) in p.types.iter() {
        let _ = writeln!(out, "  t{} = {}", id.0, type_def(p, id, ty));
    }
    out.push_str("consts\n");
    for i in consts {
        let Some(c) = p.consts.get(i as usize) else {
            let _ = writeln!(out, "  c{i} missing");
            continue;
        };
        let mask = if p.params.iter().any(|d| d.konst.0 == i) {
            Mask::ParamConst
        } else {
            Mask::Refs
        };
        let v = c
            .value
            .as_ref()
            .map_or_else(|| "<traps>".to_string(), |v| value(v, mask));
        let _ = writeln!(out, "  c{i} {}: {} = {v}", c.name, p.types.show(c.ty));
    }
    out.push_str("params\n");
    for d in &p.params {
        let _ = writeln!(out, "  param#{} = c{}", d.id.0, d.konst.0);
    }
    for i in funcs {
        if let Some(f) = p.funcs.get(i as usize) {
            out.push('\n');
            function(p, FuncId(i), f, &Default::default(), Some(&spans), &mut out);
        }
    }
    Shape {
        text: out,
        spans: spans.into_inner(),
    }
}

/// The constants' initializers of `p` and the functions they call, printed with every span: what
/// a host's memo of the initializers' outcome depends on, which a [`Shape`] leaves out (an
/// initializer no entry reads is not in it, and a param's holds its literal).
pub fn print_inits(p: &Program) -> String {
    let opts = crate::print::PrintOptions { expr_spans: true };
    let mut out = String::new();
    let mut todo = Vec::new();
    for (c, f) in &p.inits {
        let _ = writeln!(out, "init c{} = f{}", c.0, f.0);
        todo.push(*f);
    }
    let (funcs, _) = reached(p, todo);
    for i in funcs {
        if let Some(f) = p.funcs.get(i as usize) {
            function(p, FuncId(i), f, &opts, None, &mut out);
        }
    }
    out
}

/// The functions `roots` reach by calls and the constants those read, with every param's
/// constant (the lowering writes each into its param table): a superset of what a lowering of
/// them reads, since every expression of a function counts, reached by its statements or not.
fn reached(p: &Program, mut todo: Vec<FuncId>) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let mut funcs = BTreeSet::new();
    let mut consts: BTreeSet<u32> = p.params.iter().map(|d| d.konst.0).collect();
    while let Some(f) = todo.pop() {
        if !funcs.insert(f.0) {
            continue;
        }
        for e in p.funcs.get(f.index()).map_or(&[][..], |f| f.exprs.as_slice()) {
            match &e.kind {
                ExprKind::Call { func, .. } => todo.push(*func),
                ExprKind::Const(c) => {
                    consts.insert(c.0);
                }
                _ => {}
            }
        }
    }
    (funcs, consts)
}
