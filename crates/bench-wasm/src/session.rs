//! Resident sessions on the compiled engine: a Program's hooks lowered once as the entries of one
//! module, a region that outlives each call, and `p` and the state in homes in it. The session's
//! logic is bench-lir's (`bench_lir::session`, which the LIR interpreter's `LirSession` runs too);
//! this file is the compiled side of it: the module's wrappers called through the core's table, the
//! region kept apart from every run's chunks (`Backend::region_open`).
//!
//! A module's run block holds one session's allocator state at a time, so each session keeps its
//! own copy of the block's bytes (`Live::image`) and the compiler swaps them when a different
//! session of the module is used (`bring_in`): under a hundred bytes, and only when sessions of
//! one module interleave (a rebuild's trial beside the build in force, a parked build a rewind
//! brings back). Everything else a session owns is in its own region. The module is cached under
//! the same kind of key as any other, with the hooks' names in place of the entry's.

use crate::engine::{Backend, Compiler, Why, fits_stack};
use bench_check::{Checked, TyId};
use bench_ir::Program;
use bench_lir::Mem;
use bench_lir::codec::{CodecMem, ReadMem};
use bench_lir::run_block as rb;
use bench_lir::session::{CallError, Called, Ended, OpenError, Resident, ResidentHost};
use bench_rt::{Budget, ParamId, RunError, Val};
use std::rc::Rc;

/// A session of a [`Compiler`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(pub u32);

/// What the compiler keeps of one session.
pub(crate) struct Live {
    key: String,
    region: u32,
    res: Resident,
    /// The deepest depth budget a call may carry: the one the session was opened for.
    max_depth: u32,
    /// The session's run block while another session of the module has the block: the counters,
    /// the allocator's bump pointer and free lists, the live count.
    image: Vec<u8>,
}

/// The core's memory and table as a session's host: one module's wrappers and `rt_alloc`/`rt_drop`.
struct WasmHost<'a> {
    b: &'a mut dyn Backend,
    first: u32,
    entries: u32,
    block: u32,
}

impl WasmHost<'_> {
    fn alloc_slot(&self) -> u32 {
        self.first + self.entries
    }
}

impl CodecMem for WasmHost<'_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.b.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.b.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        match self.b.call_alloc(self.alloc_slot(), size) {
            0 => None,
            p => Some(p),
        }
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.b.read_bytes(addr, len)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        self.b.read_block(at, items_at, unit)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.b.with_block(at, items_at, unit, f)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.b.write_bytes(addr, bytes)
    }
}

impl ResidentHost for WasmHost<'_> {
    fn block(&self) -> u32 {
        self.block
    }

    fn call_hook(&mut self, i: usize, args: u32, result: u32) -> Ended {
        let slot = self.first + i as u32;
        let status = self.b.call_entry(slot, args, result);
        match status.or_else(|| crate::engine::halted(&*self.b, self.block)) {
            Some(s) => Ended::Status(s),
            None => Ended::Threw,
        }
    }

    fn drop_block(&mut self, p: u32, heap: u32) -> Option<()> {
        self.b.call_drop(self.alloc_slot() + 1, p, heap);
        Some(())
    }

    fn chunk(&mut self, min: u32) -> Option<u32> {
        self.b.run_chunk(min)
    }

    fn free_region(&mut self) {
        // The region is freed by id by the compiler, which knows it; here it is the run's own
        // chunks that the call may have made, none of which a session keeps.
    }
}

/// The core's memory read through a shared borrow.
struct ReadBack<'a>(&'a dyn Backend);

impl ReadMem for ReadBack<'_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.0.load(mem, addr)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.0.read_bytes(addr, len)
    }
    fn read_block(&self, at: u32, items_at: u32, unit: u32) -> Option<(u32, Vec<u8>)> {
        self.0.read_block(at, items_at, unit)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.0.with_block(at, items_at, unit, f)
    }
}

impl Compiler {
    /// Opens a session on the hooks of `ir` (a program lowered for a Program), lowered as entries
    /// of one module, for calls under a depth budget of at most `depth`. Refused with the reason
    /// the program must run another way: a form the lowering does not compile, a depth budget over
    /// the compiled ceiling or stack, or no room.
    pub fn session_open(&mut self, ir: Rc<Program>, hooks: &[&str], depth: u32) -> Result<SessionId, Why> {
        if depth > self.ceiling {
            return Err(Why::Depth {
                budget: depth,
                ceiling: self.ceiling,
            });
        }
        let label = format!("session:{}", hooks.join(","));
        let key = self.ensure_with(&label, &ir, hooks)?;
        self.park_current(&key);
        let m = self
            .cache
            .get_mut(&key)
            .ok_or_else(|| Why::Instantiate("the module was evicted".into()))?;
        if !fits_stack(depth, m.locals, self.stack) {
            return Err(Why::Stack {
                budget: depth,
                locals: m.locals,
                stack: self.stack,
            });
        }
        let p = bench_ir::interp::Interp::new(&ir)
            .ok()
            .and_then(|it| it.program_value())
            .ok_or_else(|| Why::Instantiate("the program holds no Program value".into()))?;
        let region = self.backend.region_open();
        if region == 0 {
            return Err(Why::Resources("the backend keeps no session regions".into()));
        }
        // A fresh run block: the allocator starts empty, the counters at the budget's defaults.
        let mut zero = vec![0u8; rb::SIZE as usize];
        zero[rb::HELD as usize..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
        let (first, entries, block, prog) = (m.first, m.entries, m.block, m.prog.clone());
        if self.backend.write_bytes(block, &zero).is_none() {
            self.backend.region_free(region);
            return Err(Why::Resources("the run block is not writable".into()));
        }
        self.backend.region_select(region);
        let mut host = WasmHost {
            b: self.backend.as_mut(),
            first,
            entries,
            block,
        };
        let opened = Resident::open(&mut host, ir, prog, hooks, &p);
        self.backend.region_select(0);
        let res = match opened {
            Ok(r) => r,
            Err(e) => {
                self.backend.region_free(region);
                return Err(match e {
                    OpenError::NotCompiled(n) => Why::NotCompiled(n.to_string()),
                    other => Why::Instantiate(format!("session: {other}")),
                });
            }
        };
        let id = self.next_session;
        self.next_session += 1;
        if let Some(m) = self.cache.get_mut(&key) {
            m.session = Some(id);
        }
        self.sessions.insert(
            id,
            Live {
                key,
                region,
                res,
                max_depth: depth,
                image: Vec::new(),
            },
        );
        Ok(SessionId(id))
    }

    /// Runs `hook` of the session with `ports` under `budget`. A trap, a throw or an internal
    /// error discards the session: its region is freed, its module is free for another session,
    /// and every later call says [`CallError::Discarded`].
    pub fn session_call(
        &mut self,
        id: SessionId,
        hook: &str,
        ports: Vec<Val>,
        budget: Budget,
        checked: Option<&Checked>,
    ) -> Called {
        let gone = |e| Called {
            result: Err(e),
            counts: Default::default(),
        };
        if !self.sessions.get(&id.0).is_none_or(|l| l.res.discarded()) && !self.bring_in(id.0) {
            return gone(CallError::Run(RunError::Internal(bench_rt::Internal {
                file: bench_check::FileId(0),
                span: wb_base::Span::new(0, 0),
            })));
        }
        let Some(live) = self.sessions.get_mut(&id.0) else {
            return gone(CallError::Discarded);
        };
        if budget.depth > live.max_depth {
            return gone(CallError::Over(format!(
                "the depth budget {} is over the {} the session was opened for",
                budget.depth, live.max_depth
            )));
        }
        let Some(m) = self.cache.get(&live.key) else {
            return gone(CallError::Run(RunError::Internal(bench_rt::Internal {
                file: bench_check::FileId(0),
                span: wb_base::Span::new(0, 0),
            })));
        };
        self.backend.region_select(live.region);
        let mut host = WasmHost {
            b: self.backend.as_mut(),
            first: m.first,
            entries: m.entries,
            block: m.block,
        };
        let called = live.res.call(&mut host, hook, ports, budget, checked);
        self.backend.region_select(0);
        if live.res.discarded() {
            self.backend.region_free(live.region);
            let key = live.key.clone();
            if let Some(m) = self.cache.get_mut(&key).filter(|m| m.session == Some(id.0)) {
                m.session = None;
            }
        }
        called
    }

    /// The session's state as a value (a checkpoint); `None` before `init` and after a discard.
    pub fn session_state(&self, id: SessionId) -> Option<Val> {
        let live = self.sessions.get(&id.0)?;
        live.res.state(&ReadBack(self.backend.as_ref()))
    }

    /// Puts `state` in force (a checkpoint restored).
    pub fn session_set_state(&mut self, id: SessionId, state: &Val) -> bool {
        if !self.sessions.get(&id.0).is_none_or(|l| l.res.discarded()) && !self.bring_in(id.0) {
            return false;
        }
        let Some(live) = self.sessions.get_mut(&id.0) else {
            return false;
        };
        let Some(m) = self.cache.get(&live.key) else {
            return false;
        };
        self.backend.region_select(live.region);
        let mut host = WasmHost {
            b: self.backend.as_mut(),
            first: m.first,
            entries: m.entries,
            block: m.block,
        };
        let was_discarded = live.res.discarded();
        let done = live.res.set_state(&mut host, state);
        self.backend.region_select(0);
        if live.res.discarded() && !was_discarded {
            // A write that failed discarded the session: the region goes, and the block is free.
            self.backend.region_free(live.region);
            let key = live.key.clone();
            if let Some(m) = self.cache.get_mut(&key).filter(|m| m.session == Some(id.0)) {
                m.session = None;
            }
        }
        done
    }

    /// The `p` of every later call of the session. False when it could not be written, which discards the session.
    pub fn session_set_builder(&mut self, id: SessionId, p: &Val) -> bool {
        if !self.sessions.get(&id.0).is_none_or(|l| l.res.discarded()) && !self.bring_in(id.0) {
            return false;
        }
        let Some(live) = self.sessions.get_mut(&id.0) else {
            return false;
        };
        let Some(m) = self.cache.get(&live.key) else {
            return false;
        };
        self.backend.region_select(live.region);
        let mut host = WasmHost {
            b: self.backend.as_mut(),
            first: m.first,
            entries: m.entries,
            block: m.block,
        };
        let was_discarded = live.res.discarded();
        let done = live.res.set_builder(&mut host, p);
        self.backend.region_select(0);
        if live.res.discarded() && !was_discarded {
            self.backend.region_free(live.region);
            let key = live.key.clone();
            if let Some(m) = self.cache.get_mut(&key).filter(|m| m.session == Some(id.0)) {
                m.session = None;
            }
        }
        done
    }

    /// sha256 of the state's canonical binary form, read from the module's memory by the layout
    /// reader; `ty` is the state's type in `ck`.
    pub fn session_hash(&self, id: SessionId, ck: &Checked, ty: TyId) -> Result<[u8; 32], String> {
        let live = self.sessions.get(&id.0).ok_or("no such session")?;
        live.res.hash(&ReadBack(self.backend.as_ref()), ck, ty)
    }

    /// The live value of a param for every later call of the session.
    pub fn session_set_param(&mut self, id: SessionId, param: ParamId, value: &Val) -> bool {
        self.sessions
            .get_mut(&id.0)
            .is_some_and(|l| l.res.set_param(param, value))
    }

    /// Value blocks live in the session's region (the homes' blocks, between calls).
    pub fn session_live_blocks(&mut self, id: SessionId) -> Option<u32> {
        // The count is in the run block, which another session of the module may have; a
        // discarded session's block is gone with it.
        if self.sessions.get(&id.0)?.res.discarded() || !self.bring_in(id.0) {
            return None;
        }
        let live = self.sessions.get(&id.0)?;
        Some(live.res.live_blocks(&ReadBack(self.backend.as_ref())))
    }

    /// Copies a change made over the session's calls (copy-on-write's counter).
    pub fn session_copies(&mut self, id: SessionId) -> Option<u32> {
        if self.sessions.get(&id.0)?.res.discarded() || !self.bring_in(id.0) {
            return None;
        }
        let live = self.sessions.get(&id.0)?;
        Some(live.res.copies(&ReadBack(self.backend.as_ref())))
    }

    /// Whether a call trapped or threw and the region is gone (an unknown id is discarded too).
    pub fn session_discarded(&self, id: SessionId) -> bool {
        self.sessions.get(&id.0).is_none_or(|l| l.res.discarded())
    }

    /// Ends the session: its region is freed and its module is free for another.
    pub fn session_close(&mut self, id: SessionId) {
        let Some(live) = self.sessions.remove(&id.0) else {
            return;
        };
        if !live.res.discarded() {
            self.backend.region_free(live.region);
        }
        // Only the holder lets go: a discarded session's id may outlive a newer one on the module.
        if let Some(m) = self.cache.get_mut(&live.key).filter(|m| m.session == Some(id.0)) {
            m.session = None;
        }
    }

    /// How many sessions are open (closed ones are gone; a discarded one stays until closed).
    pub fn open_sessions(&self) -> usize {
        self.sessions.len()
    }

    /// Whether a session that can still be called uses the module cached under `key`.
    pub(crate) fn module_in_use(&self, key: &str) -> bool {
        self.sessions.values().any(|l| l.key == key && !l.res.discarded())
    }

    /// Saves the run block of the module's current session (if any) into that session's image and
    /// leaves none current, so the block may be written.
    fn park_current(&mut self, key: &str) {
        let Some(m) = self.cache.get_mut(key) else {
            return;
        };
        let (block, current) = (m.block, m.session.take());
        let Some(cur) = current else {
            return;
        };
        if let Some(bytes) = self.backend.read_bytes(block, rb::SIZE)
            && let Some(l) = self.sessions.get_mut(&cur)
        {
            l.image = bytes;
        }
    }

    /// Makes `id`'s run block the module's: the current session's bytes are saved, `id`'s written.
    fn bring_in(&mut self, id: u32) -> bool {
        let Some(key) = self.sessions.get(&id).map(|l| l.key.clone()) else {
            return false;
        };
        if self.cache.get(&key).is_some_and(|m| m.session == Some(id)) {
            return true;
        }
        self.park_current(&key);
        let (Some(live), Some(m)) = (self.sessions.get(&id), self.cache.get_mut(&key)) else {
            return false;
        };
        if live.image.len() != rb::SIZE as usize || self.backend.write_bytes(m.block, &live.image).is_none() {
            return false;
        }
        m.session = Some(id);
        true
    }

    pub(crate) fn close_all_sessions(&mut self) {
        let ids: Vec<u32> = self.sessions.keys().copied().collect();
        for id in ids {
            self.session_close(SessionId(id));
        }
    }
}
