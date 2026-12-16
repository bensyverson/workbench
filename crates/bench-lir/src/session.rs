//! Resident sessions: a running Program's hooks over one region that outlives each call, with
//! `p` and the state kept in homes in that region ([the slice 2 plan](../../../project/2026-12-06-bench-wasm-slice2-plan.md),
//! sections 6 and 7; this crate's README, "Resident sessions"). Written once over [`ResidentHost`],
//! the memory and the entry calls of one backend: the LIR interpreter (`LirSession`) and the
//! compiled engine (bench-wasm's `Compiler`) share it.
//!
//! A *home* is a value in memory format (what a list item or an argument slot holds), so a hook
//! call copies the home's bytes into its args area and a `step`'s state comes back from the result
//! area by copying its bytes into the home: no codec, no `Val`. Value parameters are borrowed by
//! the callee but the entry wrapper drops what the host made, so the session adds one count to the
//! blocks a home lends (`lend`) and the wrapper's drop takes it back; the state `inout` is moved
//! into the call and out again. The run block's counters start over each call; the allocator's
//! state and the live-block count are the session's. A trap or a throw discards the session: the
//! region is freed and every later call is refused.

use crate::codec::{Codec, CodecMem, write_params};
use crate::layout::align_up;
use crate::lir::{self, Mem};
use crate::lower::{EntryAbi, entry_abi};
use crate::reader::{LayoutReader, Lays};
use crate::run_block as rb;
use bench_check::{Checked, FileId, TyId};
use bench_ir::{Program, TypeId};
use bench_rt::{Budget, Counts, Execution, Internal, ParamId, RunError, Trap, TrapKind, Val};
use std::rc::Rc;
use wb_base::Span;

/// How a hook's entry wrapper ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The wrapper's status (`rb::STATUS_*`).
    Status(i32),
    /// Compiled code threw: nothing it wrote can be trusted.
    Threw,
    /// The host could not make the call (a bug).
    Internal,
}

/// A Program's hooks on a backend that keeps `p` and the state resident: the surface a run drives,
/// whether the backend is the LIR interpreter ([`crate::LirSession`]) or a host's own.
pub trait HookSession {
    /// [`Resident::call`].
    fn call(&mut self, hook: &str, ports: Vec<Val>, budget: Budget, checked: Option<&Checked>) -> Called;
    /// [`Resident::discarded`].
    fn discarded(&self) -> bool;
    /// [`Resident::state`].
    fn state(&self) -> Option<Val>;
    /// [`Resident::set_state`].
    fn set_state(&mut self, state: &Val) -> bool;
    /// [`Resident::hash`].
    fn hash(&self, ck: &Checked, ty: TyId) -> Result<[u8; 32], String>;
    /// [`Resident::set_builder`].
    fn set_builder(&mut self, p: &Val) -> bool;
    /// [`Resident::set_param`].
    fn set_param(&mut self, id: ParamId, value: &Val) -> bool;
    /// Why the backend itself failed (a process that crashed or stopped answering), when the last
    /// internal error was its doing.
    fn failure(&self) -> Option<String> {
        None
    }
}

/// A host's compiled backend outside the core (the C engine's child process): what a run opens
/// its sessions on, and what runs one function of a program.
pub trait Backend: std::fmt::Debug {
    /// A session over `ir`'s `hooks`; an error says why the backend cannot run the program.
    fn open(&self, ir: Rc<Program>, hooks: &[&str]) -> Result<Box<dyn HookSession>, String>;
    /// One call of the entry `func` of `ir`; an error says why the backend cannot run it.
    fn run(
        &self,
        ir: &Program,
        func: &str,
        args: Vec<Val>,
        budget: Budget,
        checked: Option<&Checked>,
    ) -> Result<Execution, String>;
}

/// What a session needs of its backend: memory the codec can use, the run block's address, the
/// hooks' wrappers, the runtime's `rt_drop`, and a region it may free whole.
pub trait ResidentHost: CodecMem {
    /// The run block's address.
    fn block(&self) -> u32;
    /// Calls hook `i`'s entry wrapper with `(args, result)`.
    fn call_hook(&mut self, i: usize, args: u32, result: u32) -> Ended;
    /// `rt_drop(p, heap)`.
    fn drop_block(&mut self, p: u32, heap: u32) -> Option<()>;
    /// A zeroed, 16-aligned chunk of the session's region that stays until it is freed.
    fn chunk(&mut self, min: u32) -> Option<u32>;
    /// Frees the region whole: every chunk the session or its module's `rt_chunk` made.
    fn free_region(&mut self);
    /// `[at, at + len)`, of a chunk just made, is written only through this host: no call and no
    /// drop writes it. A host that pays to reach its memory may keep a copy of it.
    fn host_only(&mut self, _at: u32, _len: u32) {}
    /// One more count on each of the counted blocks at `blocks`; an immortal one (count 0) is left
    /// alone.
    fn lend_blocks(&mut self, blocks: &[u32]) -> Option<()> {
        for &p in blocks {
            let n = CodecMem::load(self, Mem::I32, p)?;
            if n != 0 {
                self.store(Mem::I32, p, n + 1)?;
            }
        }
        Some(())
    }
}

/// Why a session could not be opened.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenError {
    /// A hook is not an entry of the program, or the program holds no Program value.
    Program(String),
    /// A type cannot be laid out, or the region has no room.
    Memory(String),
    /// The lowering refuses a form of the program (the per-program fallback).
    NotCompiled(crate::lower::NotCompiled),
    /// The lowered program does not verify (`crate::verify`): a lowering bug, refused before it runs.
    Unverified(Vec<crate::verify::Finding>),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Program(s) | OpenError::Memory(s) => write!(f, "{s}"),
            OpenError::NotCompiled(n) => write!(f, "{n}"),
            OpenError::Unverified(found) => match found.first() {
                Some(first) => write!(
                    f,
                    "the lowered LIR does not verify ({} findings), first {} in function {:?}: {}",
                    found.len(),
                    first.rule.code(),
                    first.func,
                    first.message
                ),
                None => write!(f, "the lowered LIR does not verify"),
            },
        }
    }
}

/// Why a hook call gave no value.
#[derive(Clone, Debug)]
pub enum CallError {
    /// A trap, a bad call or an internal error: the session is discarded after a trap or an
    /// internal error, and untouched after a bad call (no such hook, wrong arity).
    Run(RunError),
    /// Compiled code threw (its stack ran out): the session is discarded.
    Threw,
    /// The session was discarded by an earlier call.
    Discarded,
    /// The call's budget is past what the session was opened for (a compiled stack's bound).
    Over(String),
}

/// What a finished call gives back.
#[derive(Clone, Debug)]
pub struct Done {
    /// The hook's value (`clock`, `text`); unit for `init` and `step`, whose product is the state.
    pub value: Val,
    /// The other `inout`s' final values in parameter order (event outputs, the `Rng`), the state's
    /// own left out.
    pub inouts: Vec<Val>,
}

/// A call's result and what it counted (also when it trapped).
#[derive(Clone, Debug)]
pub struct Called {
    pub result: Result<Done, CallError>,
    pub counts: Counts,
}

struct Hook {
    name: String,
    abi: EntryAbi,
    /// The position of the state and of `p` among the parameters, if the hook has them.
    state: Option<usize>,
    p: usize,
    args_at: u32,
    res_at: u32,
}

/// The state of one session: where its homes and areas are, and what it knows of the program.
pub struct Resident {
    ir: Rc<Program>,
    lir: Rc<lir::Program>,
    hooks: Vec<Hook>,
    state_ty: TypeId,
    state_home: u32,
    /// Whether `init` has put a state in the home.
    has_state: bool,
    p_home: u32,
    p_ty: TypeId,
    /// Scratch the size of `p`, made when `p` is first written again.
    p_spare: Option<u32>,
    /// Scratch the size of a state, where `set_state` writes before it lets go of the old one.
    spare: u32,
    block: u32,
    lays: Lays,
    params: Vec<(ParamId, u64)>,
    discarded: bool,
}

fn internal() -> RunError {
    RunError::Internal(Internal {
        file: FileId(0),
        span: Span::new(0, 0),
    })
}

fn codec(ir: &Program) -> Codec<'_> {
    Codec {
        types: &ir.types,
        params: &ir.params,
    }
}

/// Where a session puts its homes and the hooks' areas, offsets in its one chunk of `total` bytes:
/// the state's home, a spare the state's size, `p`'s home, then each hook's args and result areas.
struct Plan {
    specs: Vec<Hook>,
    state_ty: TypeId,
    p_ty: TypeId,
    state_size: u32,
    total: u32,
}

fn plan(ir: &Program, hooks: &[&str]) -> Result<Plan, OpenError> {
    let mut specs = Vec::new();
    for name in hooks {
        let fid = ir
            .entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, f)| *f)
            .ok_or_else(|| OpenError::Program(format!("no hook {name}")))?;
        let abi = entry_abi(ir, fid).map_err(|e| OpenError::Program(e.to_string()))?;
        let state = matches!(*name, "step" | "text").then_some(0);
        specs.push(Hook {
            name: name.to_string(),
            abi,
            state,
            p: usize::from(state.is_some()),
            args_at: 0,
            res_at: 0,
        });
    }
    let ty_of = |h: &Hook, i: usize| -> Option<TypeId> { h.abi.params.get(i).map(|(t, _)| *t) };
    let state_ty = specs
        .iter()
        .find(|s| s.name == "init")
        .map(|s| s.abi.result.0)
        .or_else(|| specs.iter().find(|s| s.state.is_some()).and_then(|s| ty_of(s, 0)))
        .ok_or_else(|| OpenError::Program("no init or step hook, so no state".into()))?;
    let p_ty = specs
        .iter()
        .find_map(|s| ty_of(s, s.p))
        .ok_or_else(|| OpenError::Program("no hook takes the Program".into()))?;
    let sized = |t: TypeId| {
        crate::layout::layout(&ir.types, t)
            .map(|l| align_up(l.size.max(1), 16))
            .map_err(|e| OpenError::Memory(format!("{e:?}")))
    };
    let (state_size, p_size) = (sized(state_ty)?, sized(p_ty)?);
    let mut total = 2 * state_size + p_size;
    for s in &mut specs {
        s.args_at = total;
        total += align_up(s.abi.args_size, 16);
        s.res_at = total;
        total += align_up(s.abi.result_size.max(1), 16);
    }
    Ok(Plan {
        specs,
        state_ty,
        p_ty,
        state_size,
        total,
    })
}

/// The bytes a session over `ir`'s `hooks` asks its region for when it opens (the homes and the
/// hooks' areas, one chunk), and whether writing `p` into its home allocates (its type holds a
/// pointer). [`crate::footprint`] reads it.
pub fn session_bytes(ir: &Program, hooks: &[&str]) -> Result<(u32, bool), OpenError> {
    let plan = plan(ir, hooks)?;
    let p_points = crate::layout::layout(&ir.types, plan.p_ty)
        .map(|l| l.shape.has_pointers())
        .map_err(|e| OpenError::Memory(format!("{e:?}")))?;
    Ok((plan.total, p_points))
}

impl Resident {
    /// A session over `lir` (the lowering of `ir`'s `hooks`, in that order, as entries) in `h`'s
    /// region: the homes and the hooks' areas are made, `p` is written into its home.
    pub fn open<H: ResidentHost>(
        h: &mut H,
        ir: Rc<Program>,
        lir: Rc<lir::Program>,
        hooks: &[&str],
        p: &Val,
    ) -> Result<Resident, OpenError> {
        let mem = |what: &str| OpenError::Memory(what.to_string());
        let Plan {
            mut specs,
            state_ty,
            p_ty,
            state_size,
            total,
            ..
        } = plan(&ir, hooks)?;
        let base = h.chunk(total).ok_or_else(|| mem("no room for the session's region"))?;
        for s in &mut specs {
            s.args_at += base;
            s.res_at += base;
        }
        let lays = Lays::new(&ir.types, state_ty).ok_or_else(|| mem("the state's type cannot be laid out"))?;
        let (state_home, spare, p_home) = (base, base + state_size, base + 2 * state_size);
        // the homes and the spare, ahead of the hooks' areas: only the session writes them
        h.host_only(base, specs.first().map_or(total, |s| s.args_at - base));
        codec(&ir)
            .write(h, p_ty, p, p_home)
            .ok_or_else(|| mem("the Program's value could not be written"))?;
        Ok(Resident {
            ir,
            lir,
            hooks: specs,
            state_ty,
            state_home,
            has_state: false,
            p_home,
            p_ty,
            p_spare: None,
            spare,
            block: h.block(),
            lays,
            params: Vec::new(),
            discarded: false,
        })
    }

    /// Whether an earlier call trapped or threw (the region is gone).
    pub fn discarded(&self) -> bool {
        self.discarded
    }

    /// Frees the region and refuses every later call.
    pub fn discard<H: ResidentHost>(&mut self, h: &mut H) {
        if !self.discarded {
            self.discarded = true;
            self.has_state = false;
            h.free_region();
        }
    }

    /// The live value of a param for every later call (the table is written before each call):
    /// false, nothing changed, for a value that is not the param's own kind.
    pub fn set_param(&mut self, id: ParamId, value: &Val) -> bool {
        let c = codec(&self.ir);
        let Some(bits) = self
            .lir
            .params
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| c.param_bits(s, value))
        else {
            return false;
        };
        self.params.retain(|(p, _)| *p != id);
        self.params.push((id, bits));
        true
    }

    /// Value blocks live in the session's region: the homes' blocks, and nothing else between
    /// calls.
    pub fn live_blocks(&self, m: &dyn crate::codec::ReadMem) -> u32 {
        m.load(Mem::I32, self.block + rb::LIVE).unwrap_or(0) as u32
    }

    /// Copies `Unique` made over the session's calls.
    pub fn copies(&self, m: &dyn crate::codec::ReadMem) -> u32 {
        m.load(Mem::I32, self.block + rb::COPIES).unwrap_or(0) as u32
    }

    /// The state read out as a value (a checkpoint); `None` before `init` and after a discard.
    pub fn state(&self, m: &dyn crate::codec::ReadMem) -> Option<Val> {
        if self.discarded || !self.has_state {
            return None;
        }
        codec(&self.ir).read_shaped(m, self.state_ty, self.lays.root_shape(), self.state_home)
    }

    /// Puts `state` in the home (a checkpoint restored): the old state's blocks are let go of
    /// once the new one is written. False when it could not be written (a region out of room, a
    /// value that is not the state's type), and then the session is discarded: the write may have
    /// made blocks before it failed, and there is no telling which are whole, so the region goes
    /// with them rather than leaking them beside the old state.
    pub fn set_state<H: ResidentHost>(&mut self, h: &mut H, state: &Val) -> bool {
        if self.discarded {
            return false;
        }
        if codec(&self.ir).write(h, self.state_ty, state, self.spare).is_none() {
            self.discard(h);
            return false;
        }
        self.release_state(h);
        let size = self.size_of(self.state_ty);
        let (from, to) = (self.spare, self.state_home);
        self.copy(h, from, to, size);
        self.has_state = true;
        true
    }

    /// Puts `p` in its home for every later call, as [`set_state`](Self::set_state) puts a state: written aside,
    /// then the old value let go of. False when it could not be written, and the session is then discarded.
    pub fn set_builder<H: ResidentHost>(&mut self, h: &mut H, p: &Val) -> bool {
        if self.discarded {
            return false;
        }
        let size = self.size_of(self.p_ty);
        let spare = match self.p_spare {
            Some(at) => Some(at),
            None => h.chunk(size.max(1)),
        };
        let written = spare.filter(|&at| codec(&self.ir).write(h, self.p_ty, p, at).is_some());
        let Some(spare) = written else {
            self.discard(h);
            return false;
        };
        self.p_spare = Some(spare);
        let home = self.p_home;
        self.release(h, self.p_ty, home);
        self.copy(h, spare, home, size).is_some()
    }

    /// sha256 of the state's canonical binary form, read from the home by the layout reader
    /// (`bench_rt::binary::state_hash`'s bytes). `ty` is the state's type in `ck`.
    pub fn hash(&self, mem: &dyn crate::codec::ReadMem, ck: &Checked, ty: TyId) -> Result<[u8; 32], String> {
        if self.discarded || !self.has_state {
            return Err("the session holds no state".into());
        }
        let r = LayoutReader {
            types: &self.ir.types,
            lays: &self.lays,
            mem,
        };
        bench_rt::binary::state_hash_with(ck, ty, &r, self.lays.root_at(self.state_home))
    }

    /// The state's type and the address of its home: where a reader outside this crate (the C export's
    /// hash) finds the value in the session's memory.
    pub fn state_place(&self) -> (TypeId, u32) {
        (self.state_ty, self.state_home)
    }

    fn size_of(&self, t: TypeId) -> u32 {
        crate::layout::layout(&self.ir.types, t).map(|l| l.size).unwrap_or(0)
    }

    fn copy<H: ResidentHost>(&self, h: &mut H, from: u32, to: u32, len: u32) -> Option<()> {
        let bytes = h.read_bytes(from, len)?;
        h.write_bytes(to, &bytes)
    }

    /// Lets go of one count of every block the state home holds.
    fn release_state<H: ResidentHost>(&mut self, h: &mut H) {
        if self.has_state {
            let at = self.state_home;
            self.release(h, self.state_ty, at);
            self.has_state = false;
        }
    }

    /// Drops the counted pointers of the value of type `ty` at `at`.
    fn release<H: ResidentHost>(&self, h: &mut H, ty: TypeId, at: u32) {
        let mut owned = Vec::new();
        if codec(&self.ir).pointers(h, ty, at, &mut owned).is_none() {
            return;
        }
        for (t, p) in owned {
            if let Some(i) = self.lir.heaps.iter().position(|x| x.ty == t) {
                let _ = h.drop_block(p, i as u32);
            }
        }
    }

    /// One more count on every block a home lends to a call, which the entry wrapper then drops
    /// with the rest of the value arguments.
    fn lend<H: ResidentHost>(&self, h: &mut H, ty: TypeId, at: u32) -> Option<()> {
        let mut owned = Vec::new();
        codec(&self.ir).pointers(h, ty, at, &mut owned)?;
        let blocks: Vec<u32> = owned.into_iter().map(|(_, p)| p).collect();
        h.lend_blocks(&blocks)
    }

    /// Runs `hook` with `ports` (everything after the state and `p`: the step's event lists, value
    /// inputs, `Time`, the `Rng` and the event outputs' starting values) under `budget`. A trap, a
    /// throw or an internal error discards the session.
    pub fn call<H: ResidentHost>(
        &mut self,
        h: &mut H,
        hook: &str,
        ports: Vec<Val>,
        budget: Budget,
        checked: Option<&Checked>,
    ) -> Called {
        let none = Counts::default();
        let refuse = |e: CallError| Called {
            result: Err(e),
            counts: none,
        };
        if self.discarded {
            return refuse(CallError::Discarded);
        }
        let Some(i) = self.hooks.iter().position(|s| s.name == hook) else {
            return refuse(CallError::Run(RunError::NoSuchFunction(hook.to_string())));
        };
        let ir = self.ir.clone();
        let idx = ir.entries.iter().position(|(n, _)| n == hook).unwrap_or(0);
        let lead = self.hooks[i].p + 1;
        let nparams = self.hooks[i].abi.params.len();
        let defaults = (lead + ports.len()..nparams)
            .filter(|k| {
                ir.entry_defaults
                    .get(idx)
                    .and_then(|d| d.get(*k))
                    .copied()
                    .flatten()
                    .is_some()
            })
            .count();
        if lead + ports.len() > nparams || lead + ports.len() + defaults != nparams {
            return refuse(CallError::Run(RunError::Arity {
                expected: nparams,
                got: lead + ports.len(),
            }));
        }
        if self.hooks[i].state.is_some() && !self.has_state {
            return refuse(CallError::Run(RunError::NoSuchFunction(format!("{hook} before init"))));
        }
        match self.run(h, i, ports, budget, checked) {
            Ok(called) => called,
            Err(()) => {
                self.discard(h);
                Called {
                    result: Err(CallError::Run(internal())),
                    counts: none,
                }
            }
        }
    }

    /// A trap of the hook `i` itself, at its declaration: for an allocation no Bench operation
    /// asked for.
    fn hook_trap(&self, i: usize, kind: TrapKind) -> Option<Trap> {
        let name = &self.hooks.get(i)?.name;
        let idx = self.ir.entries.iter().position(|(n, _)| n == name)?;
        let at = self.ir.entry_spans.get(idx)?;
        let mut t = Trap::new(kind, at.file, at.range);
        t.function.clone_from(name);
        Some(t)
    }

    /// The call itself; `Err` is a host failure (memory refused an access), which discards.
    fn run<H: ResidentHost>(
        &mut self,
        h: &mut H,
        i: usize,
        ports: Vec<Val>,
        budget: Budget,
        checked: Option<&Checked>,
    ) -> Result<Called, ()> {
        let ir = self.ir.clone();
        let block = h.block();
        let c = codec(&ir);
        // The counters start over; the allocator's state and the live count stay.
        h.store(Mem::I64, block + rb::STEPS_LEFT, budget.steps).ok_or(())?;
        h.store(Mem::I64, block + rb::CELLS_LEFT, budget.cells).ok_or(())?;
        for (at, v) in [
            (rb::DEPTH, 0),
            (rb::PEAK, 0),
            (rb::DEPTH_LIMIT, u64::from(budget.depth)),
            (rb::HELD, u64::from(u32::MAX)),
            (rb::TRAP_KIND, 0),
            (rb::TRAP_SITE, 0),
            (rb::ALLOC_SITE, u64::from(rb::HOST_ALLOC_SITE)),
        ] {
            h.store(Mem::I32, block + at, v).ok_or(())?;
        }
        write_params(h, &self.lir, &self.params).ok_or(())?;
        let (args_at, res_at) = (self.hooks[i].args_at, self.hooks[i].res_at);
        let abi = self.hooks[i].abi.clone();
        let (state_pos, p_pos) = (self.hooks[i].state, self.hooks[i].p);
        let given = p_pos + 1 + ports.len();
        h.store(Mem::I32, args_at, given as u64).ok_or(())?;
        if let Some(k) = state_pos {
            let (ty, off) = abi.params[k];
            self.copy(h, self.state_home, args_at + off, self.size_of(ty))
                .ok_or(())?;
            // A value state is borrowed (the wrapper drops what it is lent); an `inout` one is
            // moved into the call and comes back in the result area.
            if abi.inouts.iter().all(|(pi, ..)| *pi != k) {
                self.lend(h, ty, self.state_home).ok_or(())?;
            }
        }
        let (pty, poff) = abi.params[p_pos];
        self.copy(h, self.p_home, args_at + poff, self.size_of(pty)).ok_or(())?;
        self.lend(h, pty, self.p_home).ok_or(())?;
        for (v, (ty, off)) in ports.iter().zip(&abi.params[p_pos + 1..]) {
            if c.write(h, *ty, v, args_at + off).is_none() {
                // The memory ran out under the host's own write, or the write failed some other way.
                let kind = CodecMem::load(h, Mem::I32, block + rb::TRAP_KIND).ok_or(())?;
                if rb::trap_kind(kind as u32) != Some(TrapKind::Memory) {
                    return Err(());
                }
                let t = self.hook_trap(i, TrapKind::Memory).ok_or(())?;
                self.discard(h);
                return Ok(Called {
                    result: Err(CallError::Run(RunError::Trap(t))),
                    counts: Counts::default(),
                });
            }
        }
        let ended = h.call_hook(i, args_at, res_at);
        let field = |h: &H, at: u32, mem: Mem| CodecMem::load(h, mem, block + at).unwrap_or(0);
        let counts = Counts {
            steps: budget.steps.wrapping_sub(field(h, rb::STEPS_LEFT, Mem::I64)),
            depth: field(h, rb::PEAK, Mem::I32) as u32,
            cells: budget.cells.wrapping_sub(field(h, rb::CELLS_LEFT, Mem::I64)),
        };
        bench_rt::credit_steps(counts.steps);
        let fail = |e: CallError| Called { result: Err(e), counts };
        let status = match ended {
            Ended::Status(s) => s,
            Ended::Threw => {
                self.discard(h);
                return Ok(fail(CallError::Threw));
            }
            Ended::Internal => return Err(()),
        };
        if status == rb::STATUS_TRAPPED {
            let kind = rb::trap_kind(field(h, rb::TRAP_KIND, Mem::I32) as u32);
            let site = field(h, rb::TRAP_SITE, Mem::I32) as usize;
            let unsited = site == (rb::HOST_ALLOC_SITE - 1) as usize;
            let e = match (kind, self.lir.sites.get(site)) {
                (Some(kind), None) if unsited => self.hook_trap(i, kind).map_or_else(internal, RunError::Trap),
                (Some(kind), Some(s)) => {
                    let mut t = Trap::new(kind, s.at.file, s.at.range);
                    t.function = s.function.clone();
                    RunError::Trap(match checked {
                        Some(ck) => t.name_function(ck),
                        None => t,
                    })
                }
                _ => internal(),
            };
            self.discard(h);
            return Ok(fail(CallError::Run(e)));
        }
        if status != rb::STATUS_OK {
            return Err(());
        }
        // Success: the state's new value comes back in the result area by bytes; the rest by the
        // codec, and what the codec read is let go of.
        let mut inouts = Vec::new();
        let mut owned: Vec<(TypeId, u32)> = Vec::new();
        let mut new_state = None;
        for (k, ty, off) in &abi.inouts {
            if Some(*k) == state_pos {
                new_state = Some(res_at + off);
            } else {
                inouts.push(c.read(h, *ty, res_at + off).ok_or(())?);
                c.pointers(h, *ty, res_at + off, &mut owned).ok_or(())?;
            }
        }
        let name = self.hooks[i].name.as_str();
        let size = self.size_of(self.state_ty);
        let value = if name == "init" {
            self.release_state(h);
            self.copy(h, res_at + abi.result.1, self.state_home, size).ok_or(())?;
            self.has_state = true;
            Val::Unit
        } else if state_pos.is_some() && name == "step" {
            if let Some(from) = new_state {
                self.copy(h, from, self.state_home, size).ok_or(())?;
            }
            Val::Unit
        } else {
            let v = c.read(h, abi.result.0, res_at + abi.result.1).ok_or(())?;
            c.pointers(h, abi.result.0, res_at + abi.result.1, &mut owned)
                .ok_or(())?;
            v
        };
        for (t, p) in owned {
            if let Some(hp) = self.lir.heaps.iter().position(|x| x.ty == t) {
                h.drop_block(p, hp as u32).ok_or(())?;
            }
        }
        Ok(Called {
            result: Ok(Done { value, inouts }),
            counts,
        })
    }
}
