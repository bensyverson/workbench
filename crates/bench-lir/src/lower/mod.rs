//! Lowering from bench-ir to the LIR: scalars, vectors, records, tuples, optionals, unions and
//! closure unions (flattened to slots by the layout function), lists and strings (counted blocks,
//! see `own.rs` for the reference rules), control, counted calls, failure and `inout` as
//! value-result, recursive types (boxes, `boxed.rs`), and maps, sets and `Bytes` (`maps.rs`,
//! `map_fn.rs`). Anything else is [`NotCompiled`] (a program with one is not compiled, the
//! per-program fallback); lowering never reports an internal error.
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
mod arith64;
mod borrow;
mod boxed;
mod bridge;
mod data;
mod dec;
mod emit;
mod engine;
mod entry;
mod equal;
mod expr;
mod expr_heap;
mod find;
mod fmt;
mod fx;
mod hash;
mod helpers;
mod known;
mod list;
mod list_change;
mod list_prim;
mod map_fn;
mod maps;
mod memo;
mod own;
mod param;
mod place;
mod rebase;
mod rng;
mod shape;
mod slice;
mod stmt;
mod stmt_loops;
mod str_fn;
mod str_more;
mod str_port;
mod str_prim;

pub(crate) use engine::Host;
pub use engine::{InitMemo, LirEngine, init_error};
pub use entry::{EntryAbi, entry_abi};
#[doc(hidden)]
pub use equal::probe_eq;
#[doc(hidden)]
pub use hash::probe_key_hash;
pub use rebase::{build_bits, rebase};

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

thread_local! {
    /// Primitives the lowering bridges though it has a native form (a test of the bridge itself).
    static FORCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Makes this thread's lowerings bridge every ported primitive (the bridge's own tests, until the
/// bridge is deleted: leaf `czgkt5`).
#[doc(hidden)]
pub fn force_bridge(on: bool) {
    FORCED.with(|f| f.set(on));
}

pub(crate) fn bridge_forced() -> bool {
    FORCED.with(std::cell::Cell::get)
}

/// Lowers the entries (source names of `p.entries`) and everything they reach.
pub fn lower(p: &Program, entries: &[&str]) -> Result<lir::Program, NotCompiled> {
    lower_at(p, entries, crate::region::DATA_BASE)
}

/// [`lower`] with the constants image addressed from `data_base`: the address the backend will
/// place `Program::data` at. The interpreter's memory fixes it at `region::DATA_BASE`; a backend
/// over another memory (the core's, where the image is in a chunk) names its own.
pub fn lower_at(p: &Program, entries: &[&str], data_base: u32) -> Result<lir::Program, NotCompiled> {
    lower_with(p, entries, data_base, &crate::pass::default_pipeline())
}

/// [`lower_at`] with the passes it runs after the lowering named: the interpreter and every
/// backend run what the pipeline leaves, so one pipeline serves them all. An empty one gives the
/// lowering's own output, which the parity tests start from to check each pass in turn.
pub fn lower_with(
    p: &Program,
    entries: &[&str],
    data_base: u32,
    pipeline: &[crate::pass::Pass],
) -> Result<lir::Program, NotCompiled> {
    let mut lw = Lowerer::new(p);
    lw.data_base = data_base;
    lw.out.data_base = data_base;
    lw.param_table()?;
    for name in entries {
        lw.entry(name)?;
    }
    lw.drain()?;
    let mut out = lw.finish()?;
    crate::pass::run(&mut out, pipeline);
    Ok(out)
}

pub(crate) struct Lowerer<'p> {
    pub ir: &'p Program,
    pub out: lir::Program,
    /// Where the backend places `out.data`.
    pub data_base: u32,
    layouts: HashMap<TypeId, Rc<Layout>>,
    sites: HashMap<(Vec<&'static str>, SrcSpan, String), SiteId>,
    imports: HashMap<String, ImportId>,
    insts: HashMap<(FuncId, Option<SrcSpan>), lir::FuncId>,
    queue: Vec<(FuncId, Option<SrcSpan>, lir::FuncId)>,
    /// The pointer types a function drops, dups or makes unique, in the order met: the first
    /// entries of the program's heap table, so a type's index is its `HeapId`.
    heap_types: Vec<TypeId>,
    /// String constants already in the data image, by text.
    strings: HashMap<String, u32>,
    str_eq: Option<lir::FuncId>,
    str_cat: Option<lir::FuncId>,
    /// The string functions of `str_fn.rs`, written on first use.
    str_fns: HashMap<str_fn::StrFn, lir::FuncId>,
    /// The bridge's import, once a primitive is bridged.
    bridge_import: Option<ImportId>,
    /// The primitive table's entries by name and types, and each entry's args and result areas.
    prim_index: HashMap<(String, Vec<TypeId>, TypeId), u32>,
    prim_areas: Vec<(u32, u32)>,
    /// Whether a type is boxed, and a boxed type's contents layout (`boxed.rs`).
    boxed: HashMap<TypeId, bool>,
    box_layouts: HashMap<TypeId, Rc<Layout>>,
    /// The equality driver (its body made at `finish`), and each list or box type's step.
    eq_driver: Option<lir::FuncId>,
    eq_steps: HashMap<TypeId, (lir::HeapId, lir::FuncId)>,
    str_cmp: Option<lir::FuncId>,
    /// The key hash: the driver (its body made at `finish`), each list or box type's step, and the
    /// string hash.
    hash_driver: Option<lir::FuncId>,
    hash_steps: HashMap<TypeId, (lir::HeapId, lir::FuncId)>,
    str_hash: Option<lir::FuncId>,
    /// Maps and sets (`map_fn.rs`): each type's layout facts and generated functions, and the
    /// functions every map type shares (`rt_index_put`, `rt_index_drop`, `rt_index_grow`).
    maps: HashMap<TypeId, Rc<map_fn::MapInfo>>,
    map_fns: HashMap<(TypeId, map_fn::MapFn), lir::FuncId>,
    index_put: Option<lir::FuncId>,
    index_drop: Option<lir::FuncId>,
    index_grow: Option<lir::FuncId>,
}

pub(crate) fn none_span() -> SrcSpan {
    SrcSpan::new(0, 0, 0)
}

impl<'p> Lowerer<'p> {
    fn new(ir: &'p Program) -> Lowerer<'p> {
        Lowerer {
            ir,
            out: lir::Program::default(),
            data_base: crate::region::DATA_BASE,
            layouts: HashMap::new(),
            sites: HashMap::new(),
            imports: HashMap::new(),
            insts: HashMap::new(),
            queue: Vec::new(),
            heap_types: Vec::new(),
            strings: HashMap::new(),
            str_eq: None,
            str_cat: None,
            str_fns: HashMap::new(),
            bridge_import: None,
            prim_index: HashMap::new(),
            prim_areas: Vec::new(),
            boxed: HashMap::new(),
            box_layouts: HashMap::new(),
            eq_driver: None,
            eq_steps: HashMap::new(),
            str_cmp: None,
            hash_driver: None,
            hash_steps: HashMap::new(),
            str_hash: None,
            maps: HashMap::new(),
            map_fns: HashMap::new(),
            index_put: None,
            index_drop: None,
            index_grow: None,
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
            status: false,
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

    /// Points every call of the `rt_grow` stand-in at the prelude's function.
    fn patch_runtime_calls(&mut self) {
        let Some(rt) = self.out.runtime.clone() else { return };
        for f in &mut self.out.funcs {
            for stmt in f.blocks.iter_mut().flatten() {
                if let lir::Stmt::Call {
                    callee: lir::Callee::Func(id),
                    ..
                } = stmt
                {
                    if *id == list::GROW {
                        *id = rt.grow;
                    } else if *id == equal::WALK_PUSH {
                        *id = rt.walk_push;
                    } else if *id == map_fn::RAW_ALLOC {
                        *id = rt.alloc_raw;
                    } else if *id == map_fn::RAW_FREE {
                        *id = rt.free_raw;
                    }
                }
            }
        }
    }

    fn finish(mut self) -> R<lir::Program> {
        self.build_eq_driver();
        self.build_hash_driver();
        self.out.heaps = crate::layout::heap_table(&self.ir.types, &self.heap_types)
            .map_err(|e| NotCompiled::new(format!("heap table ({e:?})"), none_span()))?;
        debug_assert!(self.heap_types.iter().zip(&self.out.heaps).all(|(t, h)| *t == h.ty));
        crate::prelude::add_prelude(&mut self.out)
            .map_err(|e| NotCompiled::new(format!("prelude ({e:?})"), none_span()))?;
        self.patch_runtime_calls();
        Ok(self.out)
    }
}
