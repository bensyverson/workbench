//! A resident session on the LIR interpreter: the hooks of a Program lowered once as entries of
//! one module, a region that outlives each call, `p` and the state in homes (see [`crate::session`]).
//! It is what the compiled engine's session is held to natively, and the engine `cargo test` runs
//! a Program's hooks on.

use crate::codec::CodecMem;
use crate::interp::{LirError, NoImports, Returned};
use crate::lir::{self, Const, FuncId, Mem};
use crate::lower::{self, Host};
use crate::machine::Machine;
use crate::region::{RUN_BLOCK_AT, Region};
use crate::session::{Called, Ended, OpenError, Resident, ResidentHost};
use bench_check::{Checked, TyId};
use bench_ir::Program;
use bench_rt::{Budget, ParamId, Val};
use std::rc::Rc;

/// The hooks of one Program on the LIR interpreter, state resident in the session's region.
pub struct LirSession {
    lir: Rc<lir::Program>,
    res: Resident,
    region: Region,
    wrappers: Vec<FuncId>,
    drop: FuncId,
}

struct NativeHost<'a, 'p> {
    m: &'a mut Machine<'p>,
    wrappers: &'a [FuncId],
    drop: FuncId,
}

impl CodecMem for NativeHost<'_, '_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.m.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.m.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        self.m.alloc(size)
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.m.read_bytes(addr, len)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.m.write_bytes(addr, bytes)
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        self.m.with_block(at, items_at, unit, f)
    }
}

impl ResidentHost for NativeHost<'_, '_> {
    fn block(&self) -> u32 {
        RUN_BLOCK_AT
    }

    fn call_hook(&mut self, i: usize, args: u32, result: u32) -> Ended {
        let Some(w) = self.wrappers.get(i) else {
            return Ended::Internal;
        };
        let r = self
            .m
            .call(*w, &[Const::I32(args as i32), Const::I32(result as i32)], &mut Host);
        match r {
            Ok(Returned::Value(_)) => Ended::Status(crate::run_block::STATUS_OK),
            Ok(Returned::Failed(_)) => Ended::Status(crate::run_block::STATUS_FAILED),
            Err(LirError::Trap(_)) => Ended::Status(crate::run_block::STATUS_TRAPPED),
            Err(LirError::Internal(_)) => Ended::Internal,
        }
    }

    fn drop_block(&mut self, p: u32, heap: u32) -> Option<()> {
        self.m
            .call(
                self.drop,
                &[Const::I32(p as i32), Const::I32(heap as i32)],
                &mut NoImports,
            )
            .ok()
            .map(|_| ())
    }

    fn chunk(&mut self, min: u32) -> Option<u32> {
        self.m.region_mut().chunk(min)
    }

    fn free_region(&mut self) {
        *self.m.region_mut() = Region::default();
    }
}

impl crate::session::HookSession for LirSession {
    fn call(&mut self, hook: &str, ports: Vec<Val>, budget: Budget, checked: Option<&Checked>) -> Called {
        LirSession::call(self, hook, ports, budget, checked)
    }
    fn discarded(&self) -> bool {
        LirSession::discarded(self)
    }
    fn state(&self) -> Option<Val> {
        LirSession::state(self)
    }
    fn set_state(&mut self, state: &Val) -> bool {
        LirSession::set_state(self, state)
    }
    fn hash(&self, ck: &Checked, ty: TyId) -> Result<[u8; 32], String> {
        LirSession::hash(self, ck, ty)
    }
    fn set_builder(&mut self, p: &Val) -> bool {
        self.with_host(|res, h| res.set_builder(h, p))
    }
    fn set_param(&mut self, id: ParamId, value: &Val) -> bool {
        LirSession::set_param(self, id, value)
    }
}

impl LirSession {
    /// Lowers `hooks` of `ir` (a program lowered for a Program: `bench_ir::lower_program_with`) as
    /// entries of one module and opens a session over them. `p` is the Program's value as the IR
    /// holds it.
    pub fn open(ir: Rc<Program>, hooks: &[&str]) -> Result<LirSession, OpenError> {
        let lir = lower::lower(&ir, hooks).map_err(OpenError::NotCompiled)?;
        LirSession::open_lowered(ir, lir, hooks)
    }

    /// As [`open`](Self::open), over `lir`, the hooks of `ir` already lowered (`lower::lower`). A program that does not
    /// verify is refused (`OpenError::Unverified`): a lowering bug falls back with its rule rather than running.
    pub fn open_lowered(ir: Rc<Program>, lir: lir::Program, hooks: &[&str]) -> Result<LirSession, OpenError> {
        let found = crate::verify::verify(&lir);
        if !found.is_empty() {
            return Err(OpenError::Unverified(found));
        }
        let lir = Rc::new(lir);
        let p = bench_ir::interp::Interp::new(&ir)
            .ok()
            .and_then(|it| it.program_value())
            .ok_or_else(|| OpenError::Program("the program holds no Program value".into()))?;
        let wrappers: Vec<FuncId> = hooks
            .iter()
            .map(|h| lir.find_func(&format!("entry${h}")))
            .collect::<Option<_>>()
            .ok_or_else(|| OpenError::Program("a hook has no entry wrapper".into()))?;
        let drop = lir
            .runtime
            .as_ref()
            .map(|r| r.drop)
            .ok_or_else(|| OpenError::Program("no runtime".into()))?;
        let mut m = Machine::new(&lir);
        m.begin(Budget::default());
        let mut host = NativeHost {
            m: &mut m,
            wrappers: &wrappers,
            drop,
        };
        let res = Resident::open(&mut host, ir, lir.clone(), hooks, &p)?;
        let region = m.into_region();
        Ok(LirSession {
            lir,
            res,
            region,
            wrappers,
            drop,
        })
    }

    fn with_host<R>(&mut self, f: impl FnOnce(&mut Resident, &mut NativeHost<'_, '_>) -> R) -> R {
        let lir = self.lir.clone();
        let mut m = Machine::resume(&lir, std::mem::take(&mut self.region));
        let r = f(
            &mut self.res,
            &mut NativeHost {
                m: &mut m,
                wrappers: &self.wrappers,
                drop: self.drop,
            },
        );
        self.region = m.into_region();
        r
    }

    /// Runs `hook` (`clock`, `init`, `step`, `text`) with `ports` under `budget`; a trap or a
    /// throw discards the session.
    pub fn call(&mut self, hook: &str, ports: Vec<Val>, budget: Budget, checked: Option<&Checked>) -> Called {
        self.with_host(|res, h| res.call(h, hook, ports, budget, checked))
    }

    pub fn discarded(&self) -> bool {
        self.res.discarded()
    }

    /// The state as a value, for a checkpoint or `state()`.
    pub fn state(&self) -> Option<Val> {
        self.res.state(&self.region)
    }

    /// Puts a state in force (a checkpoint restored).
    pub fn set_state(&mut self, state: &Val) -> bool {
        self.with_host(|res, h| res.set_state(h, state))
    }

    /// sha256 of the state's canonical binary form, read from the home by the layout reader.
    pub fn hash(&self, ck: &Checked, ty: TyId) -> Result<[u8; 32], String> {
        self.res.hash(&self.region, ck, ty)
    }

    /// The live value of a param for every later call; false for one that is not the param's.
    pub fn set_param(&mut self, id: ParamId, value: &Val) -> bool {
        self.res.set_param(id, value)
    }

    /// Value blocks live in the session's region.
    pub fn live_blocks(&self) -> u32 {
        self.res.live_blocks(&self.region)
    }

    /// Copies a change made over the session's calls (copy-on-write's counter).
    pub fn copies(&self) -> u32 {
        self.res.copies(&self.region)
    }

    /// The bytes of linear memory the session's region holds: the run block, the constants and
    /// every chunk it has taken (what a device must give it in one block).
    pub fn memory_len(&self) -> u32 {
        self.region.size()
    }

    /// The session's memory from address 0, and the state's type and home in it: what a reader that
    /// walks the state in place (the C export's hash) is handed.
    pub fn memory(&self) -> (&[u8], bench_ir::TypeId, u32) {
        let (ty, at) = self.res.state_place();
        (self.region.as_bytes(), ty, at)
    }

    /// The lowered program (a test's view of it).
    pub fn lir(&self) -> &lir::Program {
        &self.lir
    }
}
