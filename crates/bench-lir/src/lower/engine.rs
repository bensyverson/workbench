//! The LIR engine: bench-rt's `Engine` over the LIR interpreter, with the shared codec
//! (`crate::codec`) between `Val`s and the entry wrapper's args and result areas (`entry_abi`).
//! The host owns the blocks the codec makes for the arguments (the wrapper drops them) and drops
//! the blocks of what it read back, so a finished run leaves no live block (`live_blocks`).

use super::NotCompiled;
use super::arith::host_math;
use super::entry::entry_abi;
use crate::bridge::Bridge;
use crate::codec::Codec;
use crate::interp::{Imports, LirError, NoImports, Returned};
use crate::layout::align_up;
use crate::lir::{self, Const, Import};
use crate::machine::Machine;
use bench_check::{Checked, FileId};
use bench_ir::{Program, TypeId};
use bench_rt::{Budget, Engine, Execution, Internal, Outcome, RunError, Val};
use std::rc::Rc;
use wb_base::Span;

pub struct LirEngine<'p> {
    ir: &'p Program,
    lir: Rc<lir::Program>,
    checked: Option<&'p Checked>,
    inouts: Vec<(usize, Val)>,
    live: Option<u32>,
    copies: u32,
    /// The params the host set (`set_param`), as their table bits; the rest keep their build value.
    params: Vec<(bench_rt::ParamId, u64)>,
    inits: InitMemo,
    /// The primitive bridge, when the program calls `rt_prim`.
    bridge: Option<Rc<Bridge>>,
}

/// The LIR engine's imports: bench-math's functions, and the program's primitive bridge.
pub(crate) struct Host<'b>(pub(crate) Option<&'b Bridge>);

impl Imports for Host<'_> {
    fn bridge(&self) -> Option<&Bridge> {
        self.0
    }

    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        let xs: Vec<f64> = args
            .iter()
            .map(|c| match c {
                Const::F64(x) => Ok(*x),
                _ => Err(format!("{} takes f64s", import.name)),
            })
            .collect::<Result<_, _>>()?;
        host_math(&import.name, &xs)
            .map(|r| vec![Const::F64(r)])
            .ok_or_else(|| format!("no import {}", import.name))
    }
}

impl<'p> LirEngine<'p> {
    /// Lowers `entries` of `ir`; a program with a form the lowering does not compile is refused.
    pub fn new(ir: &'p Program, entries: &[&str]) -> Result<LirEngine<'p>, NotCompiled> {
        Ok(LirEngine {
            ir,
            lir: Rc::new(super::lower(ir, entries)?),
            checked: None,
            inouts: Vec::new(),
            live: None,
            copies: 0,
            params: Vec::new(),
            inits: InitMemo::default(),
            bridge: None,
        }
        .with_bridge())
    }

    /// An engine over a program already lowered from `ir` (by [`super::lower`]), shared across
    /// engines so a sweep of calls lowers once.
    pub fn from_lowered(ir: &'p Program, lir: Rc<lir::Program>) -> LirEngine<'p> {
        LirEngine {
            ir,
            lir,
            checked: None,
            inouts: Vec::new(),
            live: None,
            copies: 0,
            params: Vec::new(),
            inits: InitMemo::default(),
            bridge: None,
        }
        .with_bridge()
    }

    fn with_bridge(mut self) -> Self {
        if !self.lir.prims.is_empty() {
            self.bridge = Some(Rc::new(Bridge::new(self.ir, &self.lir)));
        }
        self
    }

    /// Bridged calls per primitive over every run of this engine (`Bridge::calls`); empty when
    /// the program bridges none.
    pub fn bridge_calls(&self) -> Vec<(String, u64)> {
        self.bridge.as_ref().map(|b| b.calls()).unwrap_or_default()
    }

    /// Names a trap's function by the declaration that holds its span, as bench-eval does.
    pub fn with_checked(mut self, checked: &'p Checked) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn lir(&self) -> &lir::Program {
        &self.lir
    }

    /// The final value of each `inout` parameter of the last entry call, by position.
    pub fn inouts(&self) -> &[(usize, Val)] {
        &self.inouts
    }

    /// The live blocks the last run left, after its result was read out and released: zero unless
    /// a block leaked. `None` when the run trapped (its region is freed whole) or failed to start.
    pub fn live_blocks(&self) -> Option<u32> {
        self.live
    }

    /// How many times the constants' initializers ran for this engine's calls (one per distinct
    /// budget).
    pub fn init_runs(&self) -> u32 {
        self.inits.runs()
    }

    /// How many times a change copied a shared block (copy-on-write) in the last run.
    pub fn copies(&self) -> u32 {
        self.copies
    }

    fn internal() -> RunError {
        RunError::Internal(Internal {
            file: FileId(0),
            span: Span::new(0, 0),
        })
    }

    fn run(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        let fail = |e: RunError, counts| Execution { result: Err(e), counts };
        let none = bench_rt::Counts::default();
        let ir = self.ir;
        let Some(idx) = ir.entries.iter().position(|(n, _)| n == entry) else {
            return fail(RunError::NoSuchFunction(entry.to_string()), none);
        };
        let fid = ir.entries[idx].1;
        let (Some(func), Some(wrapper)) = (ir.funcs.get(fid.index()), self.lir.find_func(&format!("entry${entry}")))
        else {
            return fail(RunError::NoSuchFunction(entry.to_string()), none);
        };
        let defaults = (args.len()..func.params.len())
            .filter(|i| {
                ir.entry_defaults
                    .get(idx)
                    .and_then(|d| d.get(*i))
                    .copied()
                    .flatten()
                    .is_some()
            })
            .count();
        if args.len() > func.params.len() || args.len() + defaults != func.params.len() {
            return fail(
                RunError::Arity {
                    expected: func.params.len(),
                    got: args.len(),
                },
                none,
            );
        }
        if let Some(e) = self.inits.check(ir, self.checked, budget) {
            return fail(e, none);
        }
        let Ok(abi) = entry_abi(ir, fid) else {
            return fail(Self::internal(), none);
        };
        let codec = Codec {
            types: &ir.types,
            params: &ir.params,
        };
        self.live = None;
        let mut m = Machine::new(&self.lir);
        m.begin(budget);
        if crate::codec::write_params(&mut m, &self.lir, &self.params).is_none() {
            return fail(Self::internal(), none);
        }
        let res_off = align_up(abi.args_size, 16);
        let Some(base) = m.region_mut().chunk(res_off + abi.result_size + 16) else {
            return fail(Self::internal(), none);
        };
        let res_at = base + res_off;
        m.region_mut().write_u32(base, args.len() as u32);
        for (v, (ty, off)) in args.iter().zip(&abi.params) {
            if codec.write(&mut m, *ty, v, base + off).is_none() {
                return fail(Self::internal(), none);
            }
        }
        let run = m.call(
            wrapper,
            &[Const::I32(base as i32), Const::I32(res_at as i32)],
            &mut Host(self.bridge.as_deref()),
        );
        let counts = m.region().counts();
        bench_rt::credit_steps(counts.steps);
        self.copies = m.region().copies();
        self.inouts.clear();
        let mut owned: Vec<(TypeId, u32)> = Vec::new();
        let mut read = |ty: TypeId, off: u32, m: &mut Machine| {
            let v = codec.read(&*m, ty, res_at + off)?;
            codec.pointers(&*m, ty, res_at + off, &mut owned)?;
            Some(v)
        };
        let result = match run {
            Ok(Returned::Value(_)) => read(abi.result.0, abi.result.1, &mut m)
                .map(Outcome::Value)
                .ok_or_else(Self::internal),
            Ok(Returned::Failed(_)) => match abi.fail {
                Some((t, off)) => read(t, off, &mut m).map(Outcome::Failed).ok_or_else(Self::internal),
                None => Err(Self::internal()),
            },
            Err(LirError::Trap(t)) => Err(RunError::Trap(match self.checked {
                Some(c) => t.name_function(c),
                None => t,
            })),
            Err(LirError::Internal(_)) => Err(Self::internal()),
        };
        let ok = result.is_ok();
        if ok {
            for (i, t, off) in &abi.inouts {
                if let Some(v) = read(*t, *off, &mut m) {
                    self.inouts.push((*i, v));
                }
            }
            // Release what was read out; a block still live after that leaked.
            let (drop, heaps) = (m.runtime_ids().map(|r| r.drop), &self.lir.heaps);
            for (ty, p) in owned {
                if let (Some(drop), Some(h)) = (drop, heaps.iter().position(|h| h.ty == ty)) {
                    let _ = m.call(drop, &[Const::I32(p as i32), Const::I32(h as i32)], &mut NoImports);
                }
            }
            self.live = Some(m.region().live_blocks());
        }
        Execution { result, counts }
    }
}

/// What bench-eval's build of the program's constants gives under `budget`: the error of the
/// first initializer that traps, with no counts, or `None` (the counts then start over for the
/// run). Compiled code takes each constant as a value, so a host runs the initializers itself
/// (here, on the IR interpreter) before it calls in; a program with none costs nothing.
pub fn init_error(ir: &Program, checked: Option<&Checked>, budget: Budget) -> Option<RunError> {
    if ir.inits.is_empty() {
        return None;
    }
    let mut interp = match bench_ir::interp::Interp::new(ir) {
        Ok(i) => i,
        Err(e) => return Some(e),
    };
    if let Some(c) = checked {
        interp = interp.with_checked(c);
    }
    interp.init_constants(budget).err()
}

/// [`init_error`] remembered per budget. The outcome is a pure function of the program and the
/// budget, so a host keeps one of these per program (an engine, a cached module) and a later call
/// with a budget it has seen runs no initializer and builds no interpreter.
#[derive(Default)]
pub struct InitMemo {
    seen: std::cell::RefCell<std::collections::HashMap<(u64, u32, u64), Option<RunError>>>,
    runs: std::cell::Cell<u32>,
}

impl InitMemo {
    /// What the initializers give under `budget`, computed on first use.
    pub fn check(&self, ir: &Program, checked: Option<&Checked>, budget: Budget) -> Option<RunError> {
        if ir.inits.is_empty() {
            return None;
        }
        let key = (budget.steps, budget.depth, budget.cells);
        if let Some(r) = self.seen.borrow().get(&key) {
            return r.clone();
        }
        self.runs.set(self.runs.get() + 1);
        let r = init_error(ir, checked, budget);
        let mut seen = self.seen.borrow_mut();
        if seen.len() >= 256 {
            seen.clear();
        }
        seen.insert(key, r.clone());
        r
    }

    /// How many times the initializers actually ran (a test's counter).
    pub fn runs(&self) -> u32 {
        self.runs.get()
    }
}

impl Engine for LirEngine<'_> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        self.run(entry, args, budget)
    }

    fn set_param(&mut self, id: bench_rt::ParamId, value: Val) -> bool {
        let codec = Codec {
            types: &self.ir.types,
            params: &self.ir.params,
        };
        let Some(bits) = self
            .lir
            .params
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| codec.param_bits(s, &value))
        else {
            return false;
        };
        self.params.retain(|(p, _)| *p != id);
        self.params.push((id, bits));
        true
    }
}
