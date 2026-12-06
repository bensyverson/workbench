//! The LIR engine: bench-rt's `Engine` over the LIR interpreter, with the shared codec
//! (`crate::codec`) between `Val`s and the entry wrapper's args and result areas (`entry_abi`).
//! The host owns the blocks the codec makes for the arguments (the wrapper drops them) and drops
//! the blocks of what it read back, so a finished run leaves no live block (`live_blocks`).

use super::NotCompiled;
use super::arith::host_math;
use super::entry::entry_abi;
use crate::codec::{Codec, CodecMem};
use crate::interp::{Imports, LirError, NoImports, Returned};
use crate::layout::align_up;
use crate::lir::{self, Const, Import, Mem};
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
}

/// The interpreter's memory as a codec's: blocks come from the program's own `rt_alloc`.
struct MachineMem<'m, 'p>(&'m mut Machine<'p>);

impl CodecMem for MachineMem<'_, '_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.0.region().load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.0.region_mut().store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        let alloc = self.0.runtime_ids()?.alloc;
        match self.0.call(alloc, &[Const::I32(size as i32)], &mut NoImports) {
            Ok(Returned::Value(v)) => match v.as_slice() {
                [Const::I32(p)] => Some(*p as u32),
                _ => None,
            },
            _ => None,
        }
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.0.region().bytes(addr, len).map(<[u8]>::to_vec)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.0
            .region_mut()
            .bytes_mut(addr, bytes.len() as u32)?
            .copy_from_slice(bytes);
        Some(())
    }
}

struct Host;

impl Imports for Host {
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
        })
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
        }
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
        if crate::codec::write_params(&mut MachineMem(&mut m), &self.lir.params, &self.params).is_none() {
            return fail(Self::internal(), none);
        }
        let res_off = align_up(abi.args_size, 16);
        let Some(base) = m.region_mut().chunk(res_off + abi.result_size + 16) else {
            return fail(Self::internal(), none);
        };
        let res_at = base + res_off;
        m.region_mut().write_u32(base, args.len() as u32);
        for (v, (ty, off)) in args.iter().zip(&abi.params) {
            if codec.write(&mut MachineMem(&mut m), *ty, v, base + off).is_none() {
                return fail(Self::internal(), none);
            }
        }
        let run = m.call(
            wrapper,
            &[Const::I32(base as i32), Const::I32(res_at as i32)],
            &mut Host,
        );
        let counts = m.region().counts();
        self.copies = m.region().copies();
        self.inouts.clear();
        let mut owned: Vec<(TypeId, u32)> = Vec::new();
        let mut read = |ty: TypeId, off: u32, m: &mut Machine| {
            let mut mm = MachineMem(m);
            let v = codec.read(&mm, ty, res_at + off)?;
            codec.pointers(&mm, ty, res_at + off, &mut owned)?;
            let _ = &mut mm;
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
