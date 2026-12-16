//! The engine behind bench-lir's `Backend`: a resident session (bench-lir's own `Resident`, over
//! the child's memory, so the homes, the trap records and the state hash are the interpreter's) and
//! one function's call.

use std::rc::Rc;

use bench_check::{Checked, FileId, TyId};
use bench_ir::Program;
use bench_lir::codec::{Codec, CodecMem};
use bench_lir::lir::{self, Mem};
use bench_lir::lower::{self, entry_abi};
use bench_lir::run_block as rb;
use bench_lir::session::{Backend, Called, Ended, HookSession, Resident, ResidentHost};
use bench_rt::{Budget, Counts, Execution, Internal, Outcome, ParamId, RunError, Trap, Val};
use wb_base::Span;

use crate::CEngine;
use crate::mem::ChildMem;

struct ChildSession {
    mem: ChildMem,
    res: Resident,
}

impl HookSession for ChildSession {
    fn call(&mut self, hook: &str, ports: Vec<Val>, budget: Budget, checked: Option<&Checked>) -> Called {
        self.res.call(&mut self.mem, hook, ports, budget, checked)
    }
    fn discarded(&self) -> bool {
        self.res.discarded()
    }
    fn state(&self) -> Option<Val> {
        self.res.state(&self.mem)
    }
    fn set_state(&mut self, state: &Val) -> bool {
        // a write has no answer of its own: ask for one, so that a child gone is found out here
        self.res.set_state(&mut self.mem, state) && self.mem.sync().is_some()
    }
    fn hash(&self, ck: &Checked, ty: TyId) -> Result<[u8; 32], String> {
        self.res.hash(&self.mem, ck, ty)
    }
    fn set_builder(&mut self, p: &Val) -> bool {
        self.res.set_builder(&mut self.mem, p) && self.mem.sync().is_some()
    }
    fn set_param(&mut self, id: ParamId, value: &Val) -> bool {
        self.res.set_param(id, value)
    }
    fn failure(&self) -> Option<String> {
        self.mem.failure()
    }
}

/// `ir`'s `entries` lowered to a verified LIR, one wrapper each.
fn lowered(ir: &Program, entries: &[&str]) -> Result<lir::Program, String> {
    let lir = lower::lower(ir, entries).map_err(|e| e.to_string())?;
    match bench_lir::verify::verify(&lir).first() {
        Some(f) => Err(format!("the lowered LIR does not verify: {}", f.message)),
        None => Ok(lir),
    }
}

fn internal() -> RunError {
    RunError::Internal(Internal {
        file: FileId(0),
        span: Span::new(0, 0),
    })
}

impl Backend for CEngine {
    fn open(&self, ir: Rc<Program>, hooks: &[&str]) -> Result<Box<dyn HookSession>, String> {
        let lir = lowered(&ir, hooks)?;
        let p = bench_ir::interp::Interp::new(&ir)
            .ok()
            .and_then(|it| it.program_value())
            .ok_or("the program holds no Program value")?;
        let mut mem = self.start(&lir, hooks)?;
        let res = Resident::open(&mut mem, ir, Rc::new(lir), hooks, &p)
            .map_err(|e| mem.failure().unwrap_or_else(|| e.to_string()))?;
        Ok(Box::new(ChildSession { mem, res }))
    }

    /// As bench-lir's `LirEngine` calls an entry, over the child's memory.
    fn run(
        &self,
        ir: &Program,
        func: &str,
        args: Vec<Val>,
        budget: Budget,
        checked: Option<&Checked>,
    ) -> Result<Execution, String> {
        let none = Counts::default();
        let refused = |e: RunError| {
            Ok(Execution {
                result: Err(e),
                counts: none,
            })
        };
        let Some(idx) = ir.entries.iter().position(|(n, _)| n == func) else {
            return refused(RunError::NoSuchFunction(func.to_string()));
        };
        let fid = ir.entries[idx].1;
        let Some(f) = ir.funcs.get(fid.index()) else {
            return refused(RunError::NoSuchFunction(func.to_string()));
        };
        let defaulted = |i: &usize| {
            ir.entry_defaults
                .get(idx)
                .and_then(|d| d.get(*i))
                .copied()
                .flatten()
                .is_some()
        };
        let defaults = (args.len()..f.params.len()).filter(defaulted).count();
        if args.len() > f.params.len() || args.len() + defaults != f.params.len() {
            return refused(RunError::Arity {
                expected: f.params.len(),
                got: args.len(),
            });
        }
        let lir = lowered(ir, &[func])?;
        if let Some(e) = lower::init_error(ir, checked, budget) {
            return refused(e);
        }
        let abi = entry_abi(ir, fid).map_err(|e| e.to_string())?;
        let mut mem = self.start(&lir, &[func])?;
        let codec = Codec {
            types: &ir.types,
            params: &ir.params,
        };
        let lost = |mem: &ChildMem| {
            mem.failure()
                .unwrap_or_else(|| "the C engine's memory refused an access".to_string())
        };
        mem.begin(budget).ok_or_else(|| lost(&mem))?;
        let res_off = abi.args_size.next_multiple_of(16);
        let base = mem.chunk(res_off + abi.result_size + 16).ok_or_else(|| lost(&mem))?;
        let res_at = base + res_off;
        mem.store(Mem::I32, base, args.len() as u64).ok_or_else(|| lost(&mem))?;
        for (v, (ty, off)) in args.iter().zip(&abi.params) {
            codec.write(&mut mem, *ty, v, base + off).ok_or_else(|| lost(&mem))?;
        }
        let ended = mem.call_hook(0, base, res_at);
        let field = |at: u32, m: Mem| CodecMem::load(&mem, m, mem.block() + at).unwrap_or(0);
        let Ended::Status(status) = ended else {
            return Err(lost(&mem));
        };
        let counts = Counts {
            steps: budget.steps.wrapping_sub(field(rb::STEPS_LEFT, Mem::I64)),
            depth: field(rb::PEAK, Mem::I32) as u32,
            cells: budget.cells.wrapping_sub(field(rb::CELLS_LEFT, Mem::I64)),
        };
        bench_rt::credit_steps(counts.steps);
        let read = |ty, off: u32| codec.read(&mem, ty, res_at + off);
        let result = match status {
            rb::STATUS_OK => read(abi.result.0, abi.result.1)
                .map(Outcome::Value)
                .ok_or_else(internal),
            rb::STATUS_FAILED => abi
                .fail
                .and_then(|(t, off)| read(t, off))
                .map(Outcome::Failed)
                .ok_or_else(internal),
            _ => {
                let kind = rb::trap_kind(field(rb::TRAP_KIND, Mem::I32) as u32);
                let site = field(rb::TRAP_SITE, Mem::I32) as usize;
                Err(match (kind, lir.sites.get(site)) {
                    (Some(kind), Some(s)) => {
                        let mut t = Trap::new(kind, s.at.file, s.at.range);
                        t.function = s.function.clone();
                        RunError::Trap(match checked {
                            Some(ck) => t.name_function(ck),
                            None => t,
                        })
                    }
                    _ => internal(),
                })
            }
        };
        Ok(Execution { result, counts })
    }
}
