//! Lowering from bench-ir to the LIR, for the forms that hold no heap value: scalars, vectors,
//! records, tuples, optionals, unions and closure unions (flattened to slots by the layout
//! function), control, counted calls, failure and `inout` as value-result. Anything else is
//! [`NotCompiled`] (a program with one is not compiled, the per-program fallback); lowering never
//! reports an internal error.
//!
//! **Where counts are charged.** A counted function is charged by its *caller* (`Tick`, `Enter`,
//! the call, `Leave`), at the call's span, so the span is the call's without the callee knowing it;
//! the sum is what bench-eval charges at the callee's entry, after its arguments. A core body's
//! traps and the charges of the calls it makes are reported at the user's call that entered it, so
//! a core function is lowered once per entering span (`Lowerer::inst`). Every function has a
//! status (a later pass may drop it from functions that cannot trap or fail).
//!
//! **Result slots.** A function returns its result's slots, then its failure's slots, then each
//! `inout` parameter's slots; the unused part is zero. The two do not share slots.

mod arith;
mod emit;
mod engine;
mod entry;
mod expr;
mod fx;
mod shape;
mod stmt;

pub use engine::LirEngine;
pub use entry::{EntryAbi, entry_abi};

use crate::layout::{Layout, layout};
use crate::lir::{self, Import, ImportId, ScalarTy, Site, SiteId};
use bench_ir::{FuncId, Program, SrcSpan, TypeId};
use bench_rt::TrapKind;
use std::collections::HashMap;
use std::rc::Rc;

/// A form the lowering does not compile, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotCompiled {
    pub form: String,
    pub span: SrcSpan,
}

impl NotCompiled {
    pub fn new(form: impl Into<String>, span: SrcSpan) -> NotCompiled {
        NotCompiled {
            form: form.into(),
            span,
        }
    }
}

impl std::fmt::Display for NotCompiled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "not compiled: {} {}", self.form, self.span)
    }
}

pub(crate) type R<T> = Result<T, NotCompiled>;

/// Lowers the entries (source names of `p.entries`) and everything they reach.
pub fn lower(p: &Program, entries: &[&str]) -> Result<lir::Program, NotCompiled> {
    let mut lw = Lowerer::new(p);
    for name in entries {
        lw.entry(name)?;
    }
    lw.drain()?;
    lw.finish()
}

pub(crate) struct Lowerer<'p> {
    pub ir: &'p Program,
    pub out: lir::Program,
    layouts: HashMap<TypeId, Rc<Layout>>,
    sites: HashMap<(Vec<&'static str>, SrcSpan, String), SiteId>,
    imports: HashMap<String, ImportId>,
    insts: HashMap<(FuncId, Option<SrcSpan>), lir::FuncId>,
    queue: Vec<(FuncId, Option<SrcSpan>, lir::FuncId)>,
}

pub(crate) fn none_span() -> SrcSpan {
    SrcSpan::new(0, 0, 0)
}

impl<'p> Lowerer<'p> {
    fn new(ir: &'p Program) -> Lowerer<'p> {
        Lowerer {
            ir,
            out: lir::Program::default(),
            layouts: HashMap::new(),
            sites: HashMap::new(),
            imports: HashMap::new(),
            insts: HashMap::new(),
            queue: Vec::new(),
        }
    }

    pub fn lay(&mut self, ty: TypeId, at: SrcSpan) -> R<Rc<Layout>> {
        if let Some(l) = self.layouts.get(&ty) {
            return Ok(l.clone());
        }
        let l = layout(&self.ir.types, ty).map_err(|e| NotCompiled::new(format!("type ({e:?})"), at))?;
        let l = Rc::new(l);
        self.layouts.insert(ty, l.clone());
        Ok(l)
    }

    /// A trap site: the kinds it can raise, where bench-eval reports them, and the function.
    pub fn site(&mut self, kinds: &[TrapKind], at: SrcSpan, function: &str) -> SiteId {
        let key = (
            kinds.iter().map(|k| k.code()).collect::<Vec<_>>(),
            at,
            function.to_string(),
        );
        if let Some(s) = self.sites.get(&key) {
            return *s;
        }
        let id = self.out.add_site(Site {
            kinds: kinds.to_vec(),
            at,
            function: function.to_string(),
        });
        self.sites.insert(key, id);
        id
    }

    pub fn import(&mut self, name: &str, params: &[ScalarTy], results: &[ScalarTy]) -> ImportId {
        if let Some(i) = self.imports.get(name) {
            return *i;
        }
        let id = self.out.add_import(Import {
            module: "bench_math".into(),
            name: name.to_string(),
            params: params.to_vec(),
            results: results.to_vec(),
        });
        self.imports.insert(name.to_string(), id);
        id
    }

    /// The LIR function for IR function `f` (one per entering span for a core body), queued for
    /// lowering the first time it is asked for.
    pub fn inst(&mut self, f: FuncId, entered_at: SrcSpan) -> lir::FuncId {
        let core = self.ir.funcs.get(f.index()).is_some_and(|g| g.core);
        let key = (f, core.then_some(entered_at));
        if let Some(id) = self.insts.get(&key) {
            return *id;
        }
        let id = self.out.add_func(lir::Func {
            name: String::new(),
            params: 0,
            locals: Vec::new(),
            results: Vec::new(),
            status: true,
            blocks: vec![Vec::new()],
            body: lir::BlockId(0),
        });
        self.insts.insert(key, id);
        self.queue.push((f, key.1, id));
        id
    }

    fn drain(&mut self) -> R<()> {
        while let Some((f, ctx, id)) = self.queue.pop() {
            let func = fx::lower_function(self, f, ctx)?;
            self.out.funcs[id.0 as usize] = func;
        }
        Ok(())
    }

    fn finish(mut self) -> R<lir::Program> {
        self.out.heaps = crate::layout::heap_table(&self.ir.types, &[])
            .map_err(|e| NotCompiled::new(format!("heap table ({e:?})"), none_span()))?;
        crate::prelude::add_prelude(&mut self.out)
            .map_err(|e| NotCompiled::new(format!("prelude ({e:?})"), none_span()))?;
        Ok(self.out)
    }
}
