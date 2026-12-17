//! The machine: budgets, frames, and calling a declared function or a function value.

use bench_check::{Checked, CheckedFile, DeclInfo, DeclRef, ExprInfo, FileId, LocalKind, Res, TyId, TyKind};
use bench_rt::value::{FuncVal, Val};
use bench_rt::{Budget, CoreHost, Flow, Meter, R, Trap, TrapKind};
use bench_syntax::ast::{BlockId, Body, Decl, ExprId, ExprKind};
use std::rc::Rc;
use wb_base::{OrderedMap, Span};

/// One activation: the locals of the declaration being run (a lambda shares its enclosing
/// declaration's numbering).
pub(crate) struct Frame<'a> {
    pub fid: FileId,
    pub file: &'a CheckedFile,
    pub locals: Vec<Val>,
}

impl<'a> Frame<'a> {
    pub fn new(ck: &'a Checked, fid: FileId, nlocals: usize) -> Frame<'a> {
        // Not `vec![Val::Unit; n]`, which clones the value into each slot: a large frame is
        // made on every call.
        let mut locals = Vec::with_capacity(nlocals);
        locals.resize_with(nlocals, || Val::Unit);
        Frame {
            fid,
            file: ck.file(fid),
            locals,
        }
    }
    pub fn info(&self, e: ExprId) -> Option<&'a ExprInfo> {
        self.file.expr(e)
    }
    pub fn span(&self, e: ExprId) -> Span {
        self.file.parsed.ast[e].span
    }
}

/// A type a typed name carries, and the Program (its `let`'s name) that declared it.
pub(crate) type DeclaredType = (Rc<String>, TyId);

pub(crate) struct Machine<'a> {
    pub ck: &'a Checked,
    /// Whether any record has an `out <port> = <path>` field, so writes must refresh it.
    pub has_derived: bool,
    pub consts: OrderedMap<DeclRef, Val>,
    /// For each top-level param, the reference to it that a read of its `let` gives
    /// (`Rec::index`), so a Param stored in a field is an id `set_param` reaches.
    pub param_refs: OrderedMap<DeclRef, Val>,
    pub meter: Meter,
    /// Where the stack stood when the run began (an address), and how far below it the
    /// evaluator may go before it traps `depth` instead of overflowing.
    pub stack_base: usize,
    pub stack_limit: usize,
    /// Where each builder item and chain was written: a `Site` is an index here (`[check.site]`).
    pub sites: Vec<(FileId, Span)>,
    /// For a record item's site id, the site of each of the record's fields (`[settle.site-paths]`).
    pub item_sites: std::collections::HashMap<i64, Vec<Val>>,
    /// The name of the top-level `let` being computed: the `name` of the builder values its chain
    /// makes (`[value.name]`, `[settle.value-name]`).
    pub building: Option<Rc<String>>,
    /// The `let` being computed, and every `(let, param)` pair where a read of a param's value ran
    /// while it was (through any function it called): what [`crate::Program::param_reads`] reports.
    pub building_decl: Option<DeclRef>,
    pub param_reads: Vec<(DeclRef, usize)>,
    /// The types a typed name carries, by kind and text, one per Program that declares it (`nametype.rs`).
    pub name_types: OrderedMap<(DeclRef, String), Vec<DeclaredType>>,
    /// The Programs that declare each name of a kind a Program declares, typed or not, by kind and
    /// text: what `<Name>(<text>)` looks up (`[settle.name-from-text]`).
    pub declared_names: OrderedMap<(DeclRef, String), Vec<Rc<String>>>,
    /// The Program whose builder value the running function was handed, when its arguments say
    /// (`nametype.rs`): a write under an untyped name is checked against that Program's types.
    pub program: Option<Rc<String>>,
    /// Set while the data files are built (`files.rs`): a default there ran before a constant it reads was built (the order is `Checked::const_order`, so only a bug),
    /// and `unready` says one read a constant that has no value yet.
    pub files_phase: bool,
    pub unready: std::cell::Cell<bool>,
    /// True while a `ui` entry runs under `call_ui` (a view, panel, extent, preview or action a
    /// host reads): only there does a gesture constructor keep a value raw (`eval_string`).
    pub in_ui: bool,
    /// The host's own functions (`HostCalls`), when it declared any.
    pub host: Option<Rc<dyn bench_rt::HostCalls + 'a>>,
}

/// A machine with its checked program taken off (`held.rs`): every field but `ck`, so a
/// `HeldProgram` that owns its `Checked` can keep the machine between calls and lend it a borrow
/// of the `Checked` for each one.
pub(crate) struct Loose {
    has_derived: bool,
    consts: OrderedMap<DeclRef, Val>,
    param_refs: OrderedMap<DeclRef, Val>,
    meter: Meter,
    stack_base: usize,
    stack_limit: usize,
    sites: Vec<(FileId, Span)>,
    item_sites: std::collections::HashMap<i64, Vec<Val>>,
    building: Option<Rc<String>>,
    building_decl: Option<DeclRef>,
    param_reads: Vec<(DeclRef, usize)>,
    name_types: OrderedMap<(DeclRef, String), Vec<DeclaredType>>,
    declared_names: OrderedMap<(DeclRef, String), Vec<Rc<String>>>,
    program: Option<Rc<String>>,
    files_phase: bool,
    unready: std::cell::Cell<bool>,
    in_ui: bool,
}

impl Loose {
    /// The machine again, on `ck` (the `Checked` it was taken off).
    pub fn attach(self, ck: &Checked) -> Machine<'_> {
        Machine {
            ck,
            has_derived: self.has_derived,
            consts: self.consts,
            param_refs: self.param_refs,
            meter: self.meter,
            stack_base: self.stack_base,
            stack_limit: self.stack_limit,
            sites: self.sites,
            item_sites: self.item_sites,
            building: self.building,
            building_decl: self.building_decl,
            param_reads: self.param_reads,
            name_types: self.name_types,
            declared_names: self.declared_names,
            program: self.program,
            files_phase: self.files_phase,
            unready: self.unready,
            in_ui: self.in_ui,
            host: None,
        }
    }
}

/// An address on the stack now. Taking a local's address is safe; `black_box` keeps the
/// compiler from dropping the local.
#[inline(always)]
pub(crate) fn stack_here() -> usize {
    let marker = 0u8;
    std::hint::black_box(&marker) as *const u8 as usize
}

/// What a call hands back: the value or failure, and the final value of each `inout` parameter
/// (by position) for the caller to store in its place.
pub(crate) struct Called {
    pub r: R,
    pub inouts: Vec<(usize, Val)>,
}

/// The most of `bytes` the evaluator may use: the rest is for what runs between two checks.
fn stack_limit(bytes: usize) -> usize {
    bytes.saturating_sub(bench_rt::STACK_BASE / 2)
}

impl<'a> Machine<'a> {
    pub fn new(ck: &'a Checked, budget: Budget) -> Machine<'a> {
        Machine {
            ck,
            has_derived: ck.files.iter().flat_map(|f| f.decls.iter()).any(
                |d| matches!(d, bench_check::DeclInfo::Record { fields } if fields.iter().any(|f| f.derived.is_some())),
            ),
            consts: OrderedMap::new(),
            param_refs: OrderedMap::new(),
            meter: Meter::new(budget),
            stack_base: stack_here(),
            stack_limit: stack_limit(bench_rt::default_stack_bytes(&budget)),
            sites: Vec::new(),
            item_sites: std::collections::HashMap::new(),
            building: None,
            building_decl: None,
            param_reads: Vec::new(),
            name_types: OrderedMap::new(),
            declared_names: OrderedMap::new(),
            program: None,
            files_phase: false,
            unready: std::cell::Cell::new(false),
            in_ui: false,
            host: None,
        }
    }

    /// Takes the checked program off: what `Loose::attach` puts back.
    pub fn detach(self) -> Loose {
        Loose {
            has_derived: self.has_derived,
            consts: self.consts,
            param_refs: self.param_refs,
            meter: self.meter,
            stack_base: self.stack_base,
            stack_limit: self.stack_limit,
            sites: self.sites,
            item_sites: self.item_sites,
            building: self.building,
            building_decl: self.building_decl,
            param_reads: self.param_reads,
            name_types: self.name_types,
            declared_names: self.declared_names,
            program: self.program,
            files_phase: self.files_phase,
            unready: self.unready,
            in_ui: self.in_ui,
        }
    }

    /// The stack the host gives the run, in bytes (default: `Budget::stack_bytes`).
    pub fn set_stack_bytes(&mut self, bytes: usize) {
        self.stack_limit = stack_limit(bytes);
    }

    /// True once the evaluator has used up its stack: the caller traps `depth`.
    #[inline(always)]
    pub fn stack_spent(&self) -> bool {
        self.stack_base.abs_diff(stack_here()) > self.stack_limit
    }

    /// Starts a call: the counts start over under `budget`.
    pub fn reset(&mut self, budget: Budget) {
        self.meter.reset(budget);
        self.stack_base = stack_here();
    }

    /// An internal error at `span`: the checked tree has a shape this interpreter does not run.
    pub fn internal(&self, fid: FileId, span: Span) -> Flow {
        Flow::Internal(bench_rt::Internal { file: fid, span })
    }

    pub fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow {
        Flow::Trap(Box::new(Trap::new(kind, fid, span)))
    }

    /// One step: a loop pass or a call.
    pub fn tick(&mut self, fid: FileId, span: Span) -> R<()> {
        self.meter.tick().map_err(|k| self.trap_at(fid, k, span))
    }

    /// A counted function is entered: one level of depth.
    pub fn enter(&mut self, fid: FileId, span: Span) -> R<()> {
        self.meter.enter().map_err(|k| self.trap_at(fid, k, span))
    }

    pub fn kind(&self, t: TyId) -> &'a TyKind {
        let ck: &'a Checked = self.ck;
        ck.types.kind(ck.types.optional_inner(t).unwrap_or(t))
    }

    pub fn decl(&self, d: DeclRef) -> &'a Decl {
        &self.ck.file(d.file).parsed.file.decls[d.index as usize]
    }

    /// The slot of `d`'s first parameter. A lambda in a parameter default is numbered before the
    /// parameters (the checker numbers locals in the order it meets them), so they do not
    /// always start at slot 0.
    fn first_param_slot(&self, d: DeclRef) -> usize {
        self.ck.file(d.file).bodies.get(d.index as usize).map_or(0, |b| {
            b.locals
                .iter()
                .position(|l| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam))
                .unwrap_or(0)
        })
    }

    pub fn nlocals(&self, d: DeclRef) -> usize {
        self.ck
            .file(d.file)
            .bodies
            .get(d.index as usize)
            .map_or(0, |b| b.locals.len())
    }

    /// Evaluates a default (`ParamSig::default`, a field's default) in its declaring file.
    pub fn eval_default(&mut self, d: DeclRef, e: ExprId) -> R {
        if d.file == self.ck.core_file {
            return self.core_default(e);
        }
        let mut fr = Frame::new(self.ck, d.file, self.nlocals(d));
        self.eval(&mut fr, e)
    }

    /// A default of a kit record (`Report`'s `level: Level = .error`, `tip: String? = none`): the
    /// checker does not check the core file's bodies, so these two forms are read from the tree.
    fn core_default(&mut self, e: ExprId) -> R {
        let core = self.ck.core_file;
        let file = self.ck.file(core);
        match &file.parsed.ast[e].kind {
            ExprKind::Dot { name, args: None } => {
                for (i, d) in file.parsed.file.decls.iter().enumerate() {
                    if let Decl::Enum { members, .. } = d
                        && let Some(m) = members.iter().position(|m| &m.name == name)
                    {
                        let decl = DeclRef {
                            file: core,
                            index: i as u32,
                        };
                        return Ok(Val::Enum(decl, m as u32));
                    }
                }
                Err(self.internal(core, file.parsed.ast[e].span))
            }
            ExprKind::None => Ok(Val::None),
            _ => Err(self.internal(core, file.parsed.ast[e].span)),
        }
    }

    /// Calls the declared function `d`. `args` may be shorter than the parameters: the rest take
    /// their defaults. `site` is where the call stands, for a depth or step trap.
    pub fn call_fn(&mut self, d: DeclRef, mut args: Vec<Val>, site: (FileId, Span)) -> Called {
        let fail = |f: Flow| Called {
            r: Err(f),
            inouts: Vec::new(),
        };
        let (Decl::Fn(f), Some(DeclInfo::Fn(sig))) = (self.decl(d), self.ck.decl(d)) else {
            return fail(self.internal(site.0, site.1));
        };
        for p in sig.params.iter().skip(args.len()) {
            let v = match p.default {
                Some(e) => self.eval_default(d, e),
                None => Ok(Val::None),
            };
            match v {
                Ok(v) => args.push(v),
                Err(e) => return fail(e),
            }
        }
        // Charged on entry, after the arguments and defaults are evaluated.
        if let Err(f) = self.tick(site.0, site.1) {
            return fail(f);
        }
        if let Err(f) = self.enter(site.0, site.1) {
            return fail(f);
        }
        let mut fr = Frame::new(self.ck, d.file, self.nlocals(d));
        let base = self.first_param_slot(d);
        let outer = self.enter_program(&args);
        for (i, a) in args.into_iter().enumerate() {
            if let Some(slot) = fr.locals.get_mut(base + i) {
                *slot = a;
            }
        }
        let r = self.run_block(&mut fr, f.body);
        self.program = outer;
        self.meter.leave();
        let inouts = sig
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.inout)
            .map(|(i, _)| (i, std::mem::replace(&mut fr.locals[base + i], Val::Unit)))
            .collect();
        Called {
            r: finish(r.map(|()| Val::Unit)),
            inouts,
        }
    }

    /// Calls hook `h` of the `language` block `lang`: the hooks share the block's locals, so the
    /// frame is the block's and the parameters start at the hook's first slot.
    pub fn call_hook(
        &mut self,
        lang: DeclRef,
        h: &bench_check::HookInfo,
        args: Vec<Val>,
        site: (FileId, Span),
    ) -> Called {
        let fail = |f: Flow| Called {
            r: Err(f),
            inouts: Vec::new(),
        };
        let Decl::Language { hooks, .. } = self.decl(lang) else {
            return fail(self.internal(site.0, site.1));
        };
        let Some(f) = hooks.get(h.index as usize) else {
            return fail(self.internal(site.0, site.1));
        };
        if let Err(f) = self.tick(site.0, site.1) {
            return fail(f);
        }
        if let Err(f) = self.enter(site.0, site.1) {
            return fail(f);
        }
        let mut fr = Frame::new(self.ck, lang.file, self.nlocals(lang));
        let base = h.first_local as usize;
        let outer = self.enter_program(&args);
        for (i, a) in args.into_iter().enumerate() {
            if let Some(slot) = fr.locals.get_mut(base + i) {
                *slot = a;
            }
        }
        let r = self.run_block(&mut fr, f.body);
        self.program = outer;
        self.meter.leave();
        let inouts = h
            .sig
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.inout)
            .map(|(i, _)| (i, std::mem::replace(&mut fr.locals[base + i], Val::Unit)))
            .collect();
        Called {
            r: finish(r.map(|()| Val::Unit)),
            inouts,
        }
    }

    /// Calls the function entry `e` (a view, panel, frame extent or preview) of the `ui` block `ui`:
    /// the entries share the block's locals, so the frame is the block's and the parameters start
    /// at the entry's first slot.
    pub fn call_ui(
        &mut self,
        ui: DeclRef,
        e: &bench_check::UiEntryInfo,
        args: Vec<Val>,
        site: (FileId, Span),
    ) -> Called {
        let fail = |f: Flow| Called {
            r: Err(f),
            inouts: Vec::new(),
        };
        let Decl::Ui { entries, .. } = self.decl(ui) else {
            return fail(self.internal(site.0, site.1));
        };
        let body = match entries.get(e.index as usize) {
            Some(
                bench_syntax::ast::UiEntry::Fn(f)
                | bench_syntax::ast::UiEntry::Frame(f)
                | bench_syntax::ast::UiEntry::Action(f),
            ) => f.body,
            Some(bench_syntax::ast::UiEntry::Preview { f, .. }) => f.body,
            _ => return fail(self.internal(site.0, site.1)),
        };
        if let Err(f) = self.tick(site.0, site.1) {
            return fail(f);
        }
        if let Err(f) = self.enter(site.0, site.1) {
            return fail(f);
        }
        let mut fr = Frame::new(self.ck, ui.file, self.nlocals(ui));
        let base = e.first_local as usize;
        let outer = self.enter_program(&args);
        for (i, a) in args.into_iter().enumerate() {
            if let Some(slot) = fr.locals.get_mut(base + i) {
                *slot = a;
            }
        }
        // A gesture constructor keeps a value raw only while a `ui` entry runs here.
        let outer_ui = self.in_ui;
        self.in_ui = true;
        let r = self.run_block(&mut fr, body);
        self.in_ui = outer_ui;
        self.program = outer;
        self.meter.leave();
        // an action's work record is its one `inout` parameter: the slice hands it back for the next
        let inouts = e
            .sig
            .iter()
            .flat_map(|s| s.params.iter().enumerate())
            .filter(|(_, p)| p.inout)
            .map(|(i, _)| (i, std::mem::replace(&mut fr.locals[base + i], Val::Unit)))
            .collect();
        Called {
            r: finish(r.map(|()| Val::Unit)),
            inouts,
        }
    }

    /// Runs a function body; a `return` arrives as `Err(Flow::Return)`.
    fn run_block(&mut self, fr: &mut Frame<'a>, b: BlockId) -> R<()> {
        self.exec_block(fr, b)
    }

    /// Calls a function value: a named function, a core function or a lambda.
    pub fn call_value(&mut self, f: &Val, mut args: Vec<Val>, site: (FileId, Span)) -> R {
        let Val::Func(func) = f else {
            return Err(self.internal(site.0, site.1));
        };
        let func: Rc<FuncVal> = func.clone();
        match &*func {
            FuncVal::Fn(d) => self.call_fn(*d, args, site).r,
            FuncVal::Core(d) => {
                // A core function is no step, and no depth.
                self.core_by_value(*d, &mut args, site)
            }
            FuncVal::Lambda {
                file,
                expr,
                captures,
                nlocals,
            } => {
                self.tick(site.0, site.1)?;
                self.enter(site.0, site.1)?;
                let mut fr = Frame::new(self.ck, *file, *nlocals);
                for (id, v) in captures {
                    fr.locals[id.0 as usize] = v.clone();
                }
                let ast = &fr.file.parsed.ast;
                let ExprKind::Lambda { body, .. } = &ast[*expr].kind else {
                    return Err(self.internal(site.0, site.1));
                };
                let Some(Res::Lambda(li)) = fr.info(*expr).map(|i| &i.res) else {
                    return Err(self.internal(site.0, site.1));
                };
                for (id, v) in li.params.iter().zip(args) {
                    fr.locals[id.0 as usize] = v;
                }
                let r = match body {
                    Body::Expr(e) => self.eval(&mut fr, *e),
                    Body::Block(b) => self.exec_block(&mut fr, *b).map(|()| Val::Unit),
                };
                self.meter.leave();
                finish(r)
            }
        }
    }
}

/// Turns what a body ended in into what its call gives: `return` is the value, and a failure
/// raised inside (`fail`, `try`) is the call's failure.
pub(crate) fn finish(r: R) -> R {
    match r {
        Err(Flow::Return(v)) => Ok(v),
        Err(Flow::Raise(v)) => Err(Flow::Fail(v)),
        Err(Flow::Break) | Err(Flow::Continue) => Ok(Val::Unit),
        other => other,
    }
}

impl<'a> CoreHost for Machine<'a> {
    fn charge(&mut self, n: usize, fid: FileId, span: Span) -> R<()> {
        self.meter.charge(n).map_err(|k| self.trap_at(fid, k, span))
    }
    fn guard(&self, n: usize, fid: FileId, span: Span) -> R<()> {
        self.meter.guard(n).map_err(|k| self.trap_at(fid, k, span))
    }
    fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow {
        Machine::trap_at(self, fid, kind, span)
    }
    fn internal(&self, fid: FileId, span: Span) -> Flow {
        Machine::internal(self, fid, span)
    }
    fn call_value(&mut self, f: &Val, args: Vec<Val>, site: (FileId, Span)) -> R {
        Machine::call_value(self, f, args, site)
    }
    fn kind(&self, t: TyId) -> &TyKind {
        Machine::kind(self, t)
    }
    fn host_call(&mut self, name: &str, args: &[Val]) -> Option<Val> {
        let host = self.host.as_ref()?;
        host.handles(name).then(|| host.call(name, args))
    }
    fn core_name(&self, d: DeclRef) -> String {
        self.decl(d).head().name.clone()
    }
    // The trait's own `core_call` copies the name (`core_name` gives a `String`); the name
    // borrowed from the checked program costs no allocation on every primitive call.
    fn core_call(&mut self, d: DeclRef, args: &mut [Val], cx: &bench_rt::CoreCx) -> R {
        let name: &'a str = &self.decl(d).head().name;
        let pty = self.first_param_ty(d);
        self.core_call_named(name, pty, args, cx)
    }
    fn first_param_ty(&self, d: DeclRef) -> Option<TyId> {
        match self.ck.decl(d) {
            Some(DeclInfo::Fn(sig)) => sig.params.first().map(|p| p.ty),
            _ => None,
        }
    }
}
