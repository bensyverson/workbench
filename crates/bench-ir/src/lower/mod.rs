//! Lowering, first order: from bench-check's checked tree to a [`Program`].
//!
//! It starts from entry points and makes the functions they reach, one copy per type arguments
//! (monomorphization, demand driven). It reads the checker's side tables and never re-derives a
//! type or a resolution. Not here: lambdas and the core's higher-order functions (leaf Z2u2WW),
//! which are reported as [`LowerError`]s, never lowered wrongly.
//!
//! Layout: `mod.rs` the driver, the types and the instances; `fx.rs` one function body's state;
//! `expr.rs`, `stmt.rs`, `place.rs`, `call.rs` the constructs.

mod call;
mod constval;
pub mod core_bodies;
mod defun;
mod derived;
mod expr;
mod fnval;
mod fx;
mod gpu;
mod hof;
mod lift;
mod names;
mod namevalue;
mod place;
mod program;
mod shape;
mod stmt;

use crate::build::FuncBuilder;
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{Case, Field, FloatTy, IntTy, TypeId};
use bench_check::ty::{self, TyKind};
use bench_check::{Checked, DeclInfo, DeclRef, FileId, TyId};
use bench_syntax::ast::Decl;
use fx::Fx;
pub use gpu::GpuSlot;
use shape::Shape;
use std::collections::{HashMap, HashSet};
use wb_base::Span;

/// Why a program was not lowered: a form this pass does not lower (`unsupported`), or a state
/// the checked tree should never be in (`internal`, a kit bug).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LowerError {
    pub internal: bool,
    pub message: String,
    pub span: SrcSpan,
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.internal { "internal" } else { "unsupported" };
        write!(f, "{kind}: {} {}", self.message, self.span)
    }
}

pub(crate) type R<T> = Result<T, LowerError>;

/// How much host stack lowering may use below its entry call, in bytes. Lowering recurses on the
/// host stack, one level per nested expression. The parser caps one tree's nesting at 150, but a
/// field default or constant is lowered inside the expression that uses it, so a chain of records
/// each defaulting to the next is as deep as the chain is long. A byte budget, not a count of
/// levels, because a level costs a few hundred bytes in a release build and over ten thousand in
/// a debug build, and the page's stack is small. Past it lowering reports a `LowerError` that is
/// not internal (the explicit-stack alternative would turn every construct inside out).
pub const STACK_BUDGET: usize = 768 * 1024;

/// The address of a local, the stack's depth in a form that compares (the stack grows down on
/// every target the kit builds for, wasm's shadow stack included).
pub(crate) fn stack_mark() -> usize {
    let probe = 0u8;
    std::hint::black_box(&probe) as *const u8 as usize
}

/// What a type parameter was given: the IR type, by the checker's `Param` type.
pub(crate) type Subst = HashMap<TyId, TypeId>;

/// Which checked program a declaration is in: yours, or the core's higher-order bodies
/// (`core_bodies.bench`, checked as a file of its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Src {
    User,
    Core,
}

/// One function copy: a declaration, the types its type parameters stand for, the shape of each
/// function value it takes, and (for a core body) the failure it passes up.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct InstKey {
    pub src: Src,
    pub decl: DeclRef,
    pub args: Vec<TypeId>,
    pub shapes: Vec<Shape>,
    pub fails: Option<TypeId>,
    /// For a hook of a `language` block: its index in the block's `hooks` (`decl` is the block).
    pub hook: Option<u32>,
}

/// What is left to lower: a function copy or a lifted lambda.
pub(crate) enum Work {
    Inst(FuncId, InstKey),
    Lambda(FuncId, Shape),
}

pub(crate) struct Lowerer<'a> {
    pub c: &'a Checked,
    /// The core's higher-order bodies, checked.
    pub cores: &'a Checked,
    pub prog: Program,
    nominal: HashMap<DeclRef, TypeId>,
    /// Each record type with `out <port> = <path>` fields: their indexes and paths.
    pub(crate) derived: HashMap<TypeId, derived::Derived>,
    names: HashSet<String>,
    instances: HashMap<InstKey, FuncId>,
    pub(crate) lifted: HashMap<Shape, FuncId>,
    pub(crate) work: Vec<Work>,
    /// The copy being lowered, and for each copy the one that first asked for it: a chain of
    /// copies that grows a shape each time is a recursion that would not end (`defun.rs`).
    pub(crate) current: Option<usize>,
    pub(crate) insts: Vec<defun::InstInfo>,
    pub(crate) unions: Vec<defun::Union>,
    pub(crate) choice_unions: HashMap<defun::ChoiceKey, usize>,
    pub(crate) dyn_params: HashMap<(Src, DeclRef, Vec<TypeId>, usize), usize>,
    /// The Program (a top-level `let` of a language's root builder) whose hooks are being lowered:
    /// the types its typed names carry (`constval.rs`, `name_type_table`).
    pub(crate) program: Option<DeclRef>,
    /// The constant table of each typed kind's name types.
    pub(crate) name_type_tables: HashMap<DeclRef, ConstId>,
    /// The IR type of each kind of name's value (`namevalue.rs`).
    pub(crate) name_values: HashMap<DeclRef, TypeId>,
    /// A closure union per signature, for function values held in data (`defun.rs`).
    pub(crate) data_unions: HashMap<(Vec<TypeId>, TypeId, Option<TypeId>), usize>,
    /// Per file: the expressions used as a `T` that are typed `T?` (flow proved them present).
    narrow: Vec<HashSet<bench_syntax::ast::ExprId>>,
    narrow_core: Vec<HashSet<bench_syntax::ast::ExprId>>,
    /// [`stack_mark`] at the entry of [`lower`].
    stack_top: usize,
    /// How far below `stack_top` lowering may go.
    stack_budget: usize,
    /// bench-eval's program, built the first time a constant is used: it computes each
    /// constant once, and the IR holds those values.
    /// `Some(None)`: building it trapped, so no constant has a value here (`Constant::value`).
    eval: Option<Option<bench_eval::Program<'a>>>,
    /// The host's own bench-eval program (`lower_program_with`): its constants are the IR's, and
    /// none is built here.
    given: Option<&'a bench_eval::Program<'a>>,
    /// The IR constant made for each source constant.
    const_ids: HashMap<DeclRef, ConstId>,
    /// The constant list of a data name kind's names, and the constant map of its entries.
    name_consts: HashMap<DeclRef, ConstId>,
    entry_consts: HashMap<DeclRef, ConstId>,
    /// For each builder record type, the IR field each declared field went to (`None`: a
    /// function-valued field, which the record omits).
    pub(crate) slots: HashMap<TypeId, Vec<Option<u32>>>,
}

/// The last field of a builder record's IR type: the Program's name (`p.name`).
pub(crate) const BUILDER_NAME_FIELD: &str = "$name";

/// Lowers the program's entry points: each name is a non-generic function of the entry file.
/// The verifier is the caller's to run (the tests do, after every lowering).
pub fn lower(c: &Checked, entries: &[&str]) -> Result<Program, LowerError> {
    lower_in(c, entries, STACK_BUDGET)
}

/// Like [`lower`], for a host that knows its stack: lowering refuses (a `LowerError` that is not
/// internal) once it has used `stack_budget` bytes below this call. A worker thread or a test
/// with a small stack passes less than its stack; [`STACK_BUDGET`] assumes the host has more.
pub fn lower_in(c: &Checked, entries: &[&str], stack_budget: usize) -> Result<Program, LowerError> {
    lower_for(c, entries, stack_budget, None, None, None)
}

/// Lowers the hooks (or functions) `entries` of the Program named `program`, a top-level `pub let`
/// of a language's root builder (`[settle.program-def]`): its value is the constant a host passes as
/// `p`, and its typed names' types are what a write under an untyped name is checked against. A
/// function-valued field (`p.curve(x)`) is a closure union over the lambdas the constants hold.
pub fn lower_program(c: &Checked, program: &str, entries: &[&str]) -> Result<Program, LowerError> {
    let Some(d) = program::find_program(c, program) else {
        return Err(LowerError {
            internal: false,
            message: format!("no Program named {program} (a `pub let` of a language's root builder)"),
            span: SrcSpan::new(0, 0, 0),
        });
    };
    lower_for(c, entries, STACK_BUDGET, Some(d), None, None)
}

/// Like [`lower_program`], with the constants `eval` computed: a host that built the program
/// itself (with params set at build, `Program::build_with_params`, or under its own budget) gets
/// an IR whose constants and params are that build's, and no second build of the constants.
/// `eval` must be built from `c`. The program has no initializers (`Program::inits` is empty):
/// its constants are `eval`'s, which an initializer run again would not give for a param `eval`
/// was built with, and no engine computes them again per call.
pub fn lower_program_with<'a>(
    c: &'a Checked,
    program: &str,
    entries: &[&str],
    eval: &'a bench_eval::Program<'a>,
) -> Result<Program, LowerError> {
    let Some(d) = program::find_program(c, program) else {
        return Err(LowerError {
            internal: false,
            message: format!("no Program named {program} (a `pub let` of a language's root builder)"),
            span: SrcSpan::new(0, 0, 0),
        });
    };
    let mut prog = lower_for(c, entries, STACK_BUDGET, Some(d), Some(eval), None)?;
    prog.inits.clear();
    Ok(prog)
}

/// Lowers the file with no entry point but each function value the checker saw flow into a `gpu`
/// place (`CheckedFile::gpu_sites`): the program, and each site's lifted function. The `gpu` slot
/// check (`check_gpu_slots`) asks `needs_of` of them. The verifier is the caller's to run.
pub fn lower_gpu_slots(c: &Checked) -> Result<(Program, Vec<GpuSlot>), LowerError> {
    let mut slots = Vec::new();
    let p = lower_for(c, &[], STACK_BUDGET, None, None, Some(&mut slots))?;
    Ok((p, slots))
}

fn lower_for<'a>(
    c: &'a Checked,
    entries: &[&str],
    stack_budget: usize,
    program: Option<DeclRef>,
    given: Option<&'a bench_eval::Program<'a>>,
    slots: Option<&mut Vec<GpuSlot>>,
) -> Result<Program, LowerError> {
    let cores = core_bodies::shared();
    if !cores.ok() {
        return Err(LowerError {
            internal: true,
            message: format!("the core's bodies do not check: {:?}", cores.diagnostics),
            span: SrcSpan::new(0, 0, 0),
        });
    }
    let mut lw = Lowerer {
        cores: &cores,
        lifted: HashMap::new(),
        current: None,
        insts: Vec::new(),
        unions: Vec::new(),
        choice_unions: HashMap::new(),
        dyn_params: HashMap::new(),
        data_unions: HashMap::new(),
        name_values: HashMap::new(),
        name_type_tables: HashMap::new(),
        program,
        narrow_core: cores
            .files
            .iter()
            .map(|f| f.narrow_uses.iter().copied().collect())
            .collect(),
        stack_top: stack_mark(),
        stack_budget,
        eval: None,
        given,
        const_ids: HashMap::new(),
        name_consts: HashMap::new(),
        entry_consts: HashMap::new(),
        slots: HashMap::new(),
        c,
        prog: Program {
            files: c.files.iter().map(|f| f.path.clone()).collect(),
            ..Program::default()
        },
        nominal: HashMap::new(),
        derived: HashMap::new(),
        names: HashSet::new(),
        instances: HashMap::new(),
        work: Vec::new(),
        narrow: c
            .files
            .iter()
            .map(|f| f.narrow_uses.iter().copied().collect())
            .collect(),
    };
    for name in entries {
        let span = SrcSpan::new(0, 0, 0);
        // For a Program the entries are its hooks, so a hook wins over a function of the entry file
        // with its name (`fn text` beside `text` in a block); without one, a function does.
        if (program.is_some() || lw.find_fn(FileId(0), name).is_none())
            && let Some((lang, h, at)) = lw.find_hook(name)
        {
            let id = lw.instance_of(Src::User, lang, Vec::new(), Vec::new(), None, Some(h));
            lw.prog.entries.push((name.to_string(), id));
            lw.prog.entry_files.push(lang.file.0);
            lw.prog.entry_spans.push(src_span(lang.file, at));
            lw.prog.entry_defaults.push(Vec::new());
            continue;
        }
        let Some(decl) = lw.find_fn(FileId(0), name) else {
            return Err(LowerError {
                internal: false,
                message: format!("no function named {name} in the entry file"),
                span,
            });
        };
        if let Some(DeclInfo::Fn(sig)) = c.decl(decl)
            && sig.params.iter().any(|p| lw.is_func(Src::User, p.ty))
        {
            return Err(LowerError {
                internal: false,
                message: format!("{name} takes a function, which a host cannot pass: an entry point takes values"),
                span,
            });
        }
        let id = lw.instance(Src::User, decl, Vec::new(), Vec::new(), None);
        lw.prog.entries.push((name.to_string(), id));
        lw.prog.entry_files.push(0);
        let head = c.file(decl.file).parsed.file.decls[decl.index as usize].head().span;
        lw.prog.entry_spans.push(src_span(decl.file, head));
        let defaults = lw.lower_entry_defaults(decl, name)?;
        lw.prog.entry_defaults.push(defaults);
    }
    lw.lower_const_inits()?;
    if let Some(d) = program {
        let span = src_span(d.file, c.file(d.file).parsed.file.decls[d.index as usize].head().span);
        let Some(DeclInfo::Const { ty }) = c.decl(d) else {
            return Err(LowerError {
                internal: true,
                message: "a Program that is no constant".into(),
                span,
            });
        };
        let want = lw.ir_ty(*ty, &Subst::new(), span)?;
        let cid = lw.const_id(d, want, span)?;
        lw.prog.program = Some((lw.decl_name(d).to_string(), cid));
    }
    if let Some(out) = slots {
        *out = lw.lift_gpu_sites();
    }
    loop {
        while let Some(w) = lw.work.pop() {
            match w {
                Work::Inst(id, key) => {
                    lw.current = lw.insts.iter().position(|i| i.func == id);
                    let f = Fx::lower_function(&mut lw, id, &key)?;
                    lw.prog.funcs[id.index()] = f;
                }
                Work::Lambda(id, shape) => {
                    lw.current = lw.insts.iter().position(|i| i.func == id);
                    let f = Fx::lower_lambda(&mut lw, id, &shape)?;
                    lw.prog.funcs[id.index()] = f;
                }
            }
        }
        if !lw.finish_unions()? {
            break;
        }
    }
    Ok(lw.prog)
}

impl<'a> Lowerer<'a> {
    fn find_fn(&self, file: FileId, name: &str) -> Option<DeclRef> {
        let f = self.c.file(file);
        f.parsed.file.decls.iter().enumerate().find_map(|(i, d)| match d {
            Decl::Fn(fd) if fd.head.name == name => Some(DeclRef { file, index: i as u32 }),
            _ => None,
        })
    }

    /// The hook called `name`: of a Program's own language when one is being lowered (as
    /// `bench_eval::Program::hook_of` finds it), else the first `language` block with it
    /// (`Program::hook`). The block and the hook's index in it.
    fn find_hook(&self, name: &str) -> Option<(DeclRef, u32, Span)> {
        // A Program's own language comes first (`Program::hook_of`): files that hold several
        // languages, as a workbench's parts do, give each part its own hooks.
        let own = self.program.and_then(|d| match self.c.decl(d) {
            Some(bench_check::DeclInfo::Const { ty }) => match self.c.types.kind(*ty) {
                bench_check::TyKind::Record(b) => self.c.languages.iter().find(|l| l.root == *b),
                _ => None,
            },
            _ => None,
        });
        let mut langs = self.c.languages.iter().filter(|l| own.is_none_or(|o| o.decl == l.decl));
        langs.find_map(|l| {
            let h = l.hooks.iter().find(|h| h.name == name)?;
            Some((l.decl, h.index, h.span))
        })
    }

    pub fn decl_name(&self, d: DeclRef) -> &str {
        &self.c.file(d.file).parsed.file.decls[d.index as usize].head().name
    }

    /// The checked program a declaration of `src` is in.
    pub fn checked(&self, src: Src) -> &'a Checked {
        match src {
            Src::User => self.c,
            Src::Core => self.cores,
        }
    }

    /// The function copy for `decl` at `args` and `shapes`, queued for lowering the first time it
    /// is asked for.
    pub fn instance(
        &mut self,
        src: Src,
        decl: DeclRef,
        args: Vec<TypeId>,
        shapes: Vec<Shape>,
        fails: Option<TypeId>,
    ) -> FuncId {
        self.instance_of(src, decl, args, shapes, fails, None)
    }

    /// Like [`Lowerer::instance`]; `hook` makes the copy of one hook of the `language` block `decl`.
    pub fn instance_of(
        &mut self,
        src: Src,
        decl: DeclRef,
        args: Vec<TypeId>,
        shapes: Vec<Shape>,
        fails: Option<TypeId>,
        hook: Option<u32>,
    ) -> FuncId {
        let key = InstKey {
            src,
            decl,
            args,
            shapes,
            fails,
            hook,
        };
        if let Some(id) = self.instances.get(&key) {
            return *id;
        }
        let id = FuncId(self.prog.funcs.len() as u32);
        let unit = self.prog.types.unit();
        let decl_ast = &self.checked(src).file(decl.file).parsed.file.decls[decl.index as usize];
        let name = match (hook, decl_ast) {
            (Some(h), Decl::Language { hooks, .. }) => {
                hooks.get(h as usize).map_or(String::new(), |f| f.head.name.clone())
            }
            _ => decl_ast.head().name.clone(),
        };
        let b = FuncBuilder::new(&name, unit, SrcSpan::new(0, 0, 0));
        self.prog.funcs.push(b.finish());
        self.instances.insert(key.clone(), id);
        self.insts.push(defun::InstInfo {
            func: id,
            key: Some(key.clone()),
            parent: self.current,
        });
        self.work.push(Work::Inst(id, key));
        id
    }

    /// Refuses to go deeper once lowering has used its stack budget ([`STACK_BUDGET`]); the
    /// recursions are expressions and the type of a record that holds a record that holds one.
    pub fn check_stack(&self, at: SrcSpan) -> R<()> {
        if self.stack_top.saturating_sub(stack_mark()) > self.stack_budget {
            return Err(LowerError {
                internal: false,
                message: "this nests too deeply to lower (a long chain of records, field defaults or constants inside one another?)"
                    .to_string(),
                span: at,
            });
        }
        Ok(())
    }

    /// An IR type for a checker type; `subst` gives each type parameter's IR type.
    pub fn ir_ty(&mut self, t: TyId, subst: &Subst, at: SrcSpan) -> R<TypeId> {
        self.ir_ty_in(self.c, t, subst, at)
    }

    /// Like [`Lowerer::ir_ty`], for a type of another checked program (the core bodies').
    pub fn ir_ty_in(&mut self, c: &'a Checked, t: TyId, subst: &Subst, at: SrcSpan) -> R<TypeId> {
        let bad = |what: &str| LowerError {
            internal: true,
            message: format!("type {what} reached lowering"),
            span: at,
        };
        self.check_stack(at)?;
        Ok(match c.types.kind(t).clone() {
            TyKind::Error => return Err(bad("error")),
            TyKind::Never => return Err(bad("never")),
            // A workbench handle is the checker's and the composition's, never run by a backend.
            TyKind::Handle(_) => return Err(bad("handle")),
            // A name is its identifier's text at run time (`[name.text]`), in bench-eval too: a name
            // kind and a typed name lower to `string`, and a number range to its base type (the
            // range bounds what a builder, a param or a conversion accepts, not how a value is
            // held).
            // A key path is its address, a string, at run time (`[path.value]`).
            TyKind::NameKind(_) | TyKind::TypedName(..) | TyKind::Path(_) | TyKind::Control(_) => {
                self.prog.types.str_()
            }
            TyKind::Range { base, .. } => self.ir_ty_in(c, base, subst, at)?,
            TyKind::NameValue(d) | TyKind::Entry(d) => {
                if !self.name_values.contains_key(&d) {
                    self.check_name_forms(d, at)?;
                }
                self.name_value_ty(d)
            }
            TyKind::Unit => self.prog.types.unit(),
            TyKind::Int(i) => {
                let i = int_ty(i);
                self.prog.types.int(i)
            }
            TyKind::Float(f) => {
                let f = float_ty(f);
                self.prog.types.float(f)
            }
            TyKind::Bool => self.prog.types.bool_(),
            TyKind::String => self.prog.types.str_(),
            TyKind::Char => self.prog.types.char_(),
            TyKind::Bytes => self.prog.types.bytes(),
            TyKind::Vec(n) => self.prog.types.vec(n, FloatTy::F64),
            TyKind::VecF(n) => self.prog.types.vec(n, FloatTy::F32),
            TyKind::List { elem, max } => {
                let e = self.ir_ty_in(c, elem, subst, at)?;
                self.prog.types.list(e, max.map(saturated))
            }
            TyKind::Map(k, v, max) => {
                let (k, v) = (self.ir_ty_in(c, k, subst, at)?, self.ir_ty_in(c, v, subst, at)?);
                self.prog.types.map_max(k, v, max.map(saturated))
            }
            TyKind::Set(e) => {
                let e = self.ir_ty_in(c, e, subst, at)?;
                self.prog.types.set(e)
            }
            TyKind::Tuple(items) => {
                let mut out = Vec::new();
                for i in items {
                    out.push(self.ir_ty_in(c, i, subst, at)?);
                }
                self.prog.types.tuple(out)
            }
            TyKind::Optional(inner) => {
                let i = self.ir_ty_in(c, inner, subst, at)?;
                self.prog.types.opt(i)
            }
            // A function value held in data (a record, a union case, a collection) is a value of the
            // closure union of its signature (`defun.rs`, `data_union`).
            TyKind::Func { ref params, ret, .. } => {
                let higher = |x: &TyId| matches!(c.types.kind(*x), TyKind::Func { .. });
                if params.iter().any(higher) || higher(&ret) {
                    return Err(LowerError {
                        internal: false,
                        message: "a function value whose signature holds a function".into(),
                        span: at,
                    });
                }
                let src = if std::ptr::eq(c, self.cores) {
                    Src::Core
                } else {
                    Src::User
                };
                let sig = self.fn_sig(src, t, subst, at)?;
                let u = self.data_union(sig, at);
                self.unions[u].ty
            }
            TyKind::Param(_) => match subst.get(&t) {
                Some(t) => *t,
                None => return Err(bad("parameter with no argument")),
            },
            TyKind::Record(d) | TyKind::Enum(d) | TyKind::Union(d) => self.nominal_ty(d, at)?,
            // The view package's `Value<T>` is what a view gives a Control with `to:` (`[control.to]`):
            // a value of the `ui` block's render, which bench-eval runs and no backend lowers.
            TyKind::RecordOf(..) => {
                return Err(LowerError {
                    internal: false,
                    message: "a `Value<T>` record, which only a view makes".into(),
                    span: at,
                });
            }
        })
    }

    /// A declaration's entry, made and defined once. Its name is the declaration's, qualified
    /// with its file when another declaration already took it.
    fn nominal_ty(&mut self, d: DeclRef, at: SrcSpan) -> R<TypeId> {
        if let Some(t) = self.nominal.get(&d) {
            return Ok(*t);
        }
        let c = self.c;
        let mut name = self.decl_name(d).to_string();
        if !self.names.insert(name.clone()) {
            name = format!("{}@{}", name, c.file(d.file).path);
            self.names.insert(name.clone());
        }
        let info = c.decl(d).cloned();
        let empty = Subst::new();
        match info {
            Some(DeclInfo::Record { fields }) => {
                let is_param = d.file == c.core_file && matches!(self.decl_name(d), "ParamF64" | "ParamInt");
                let kind = if is_param {
                    crate::types::RecordKind::Param
                } else {
                    crate::types::RecordKind::Plain
                };
                let id = self.prog.types.declare_record_of(d, &name, kind);
                self.nominal.insert(d, id);
                let mut fs = Vec::new();
                // A builder value is build-time data. Its function-valued fields are closure unions
                // over the lambdas the program's constants hold (`defun.rs`). The Program's name
                // (`p.name`, `[value.name]`) is kept as a last field; the chain's site and the
                // field sites are not (`site` is build-time only).
                let is_builder = self.c.builders.contains_key(&d);
                let mut slots: Vec<Option<u32>> = Vec::new();
                for f in &fields {
                    // A field that cannot lower (a number range) leaves the record undefined: it
                    // is forgotten, so a later use is refused again, never read half made.
                    match self.ir_ty(f.ty, &empty, at) {
                        Ok(t) => {
                            slots.push(Some(fs.len() as u32));
                            fs.push(Field::new(&f.name, t));
                        }
                        Err(e) => {
                            self.nominal.remove(&d);
                            return Err(e);
                        }
                    }
                }
                if is_builder {
                    let s = self.prog.types.str_();
                    fs.push(Field::new(BUILDER_NAME_FIELD, s));
                    self.slots.insert(id, slots);
                }
                self.prog.types.define_record(id, fs);
                let derived: derived::Derived = fields
                    .iter()
                    .enumerate()
                    .filter_map(|(i, f)| f.derived.as_ref().map(|p| (i as u32, p.clone())))
                    .collect();
                if !derived.is_empty() {
                    self.derived.insert(id, derived);
                }
                Ok(id)
            }
            Some(DeclInfo::Enum { members }) => {
                let ms: Vec<&str> = members.iter().map(String::as_str).collect();
                let id = self.prog.types.enum_(d, &name, &ms);
                self.nominal.insert(d, id);
                Ok(id)
            }
            Some(DeclInfo::Union { cases }) => {
                let id = self.prog.types.declare_union(d, &name);
                self.nominal.insert(d, id);
                let mut cs = Vec::new();
                for case in &cases {
                    let mut fs = Vec::new();
                    for f in &case.fields {
                        match self.ir_ty(f.ty, &empty, at) {
                            Ok(t) => fs.push(Field::new(&f.name, t)),
                            Err(e) => {
                                self.nominal.remove(&d);
                                return Err(e);
                            }
                        }
                    }
                    cs.push(Case::new(&case.name, fs));
                }
                self.prog.types.define_cases(id, cs);
                Ok(id)
            }
            _ => Err(LowerError {
                internal: true,
                message: format!("{name} is not a record, enum or union"),
                span: at,
            }),
        }
    }
}

fn int_ty(i: ty::IntTy) -> IntTy {
    match i {
        ty::IntTy::Int => IntTy::I32,
        ty::IntTy::U8 => IntTy::U8,
        ty::IntTy::U16 => IntTy::U16,
        ty::IntTy::I16 => IntTy::I16,
        ty::IntTy::U32 => IntTy::U32,
        ty::IntTy::I64 => IntTy::I64,
        ty::IntTy::U64 => IntTy::U64,
    }
}

/// A `max` as the IR holds it: one past 32 bits is no limit a value can reach, not a smaller one.
fn saturated(max: u64) -> u32 {
    u32::try_from(max).unwrap_or(u32::MAX)
}

fn float_ty(f: ty::FloatTy) -> FloatTy {
    match f {
        ty::FloatTy::F64 => FloatTy::F64,
        ty::FloatTy::F32 => FloatTy::F32,
    }
}

pub(crate) fn src_span(file: FileId, s: Span) -> SrcSpan {
    SrcSpan { file, range: s }
}
