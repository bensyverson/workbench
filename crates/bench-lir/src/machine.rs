//! The interpreter's step loop. Frames and control live on the heap, so no program, however deep
//! its calls or its blocks, grows the host stack.

use bench_rt::{Budget, Trap, TrapKind};

use crate::interp::{Imports, LirError, MAX_FRAMES, MAX_STACK_WORDS, RT_CHUNK, Returned, Run};
use crate::lir::*;
use crate::ops;
use crate::region::Region;
use crate::run_block as rb;

/// Runs a program's functions over a region.
pub struct Machine<'p> {
    prog: &'p Program,
    region: Region,
    limit: u32,
    /// The site of the latest `Enter`: where a frame ceiling reports its depth trap.
    last_enter: Option<SiteId>,
}

/// A position in a block.
struct Ctl {
    block: BlockId,
    pc: usize,
    label: Option<Label>,
    is_loop: bool,
}

struct Frame<'p> {
    func: &'p Func,
    base: usize,
    ctl: Vec<Ctl>,
}

/// Why the step loop stopped short.
enum Stop {
    Trap(TrapKind, SiteId),
    Internal(String),
}

impl From<String> for Stop {
    fn from(s: String) -> Stop {
        Stop::Internal(s)
    }
}

fn internal<T>(msg: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Internal(msg.into()))
}

/// What to do after a statement.
enum Next {
    Go,
    /// Return from the current frame with these values (the status already first).
    Return(Vec<u64>),
    /// Call a function with these arguments.
    Call(FuncId, Vec<u64>),
}

impl<'p> Machine<'p> {
    pub fn new(prog: &'p Program) -> Machine<'p> {
        Machine {
            prog,
            region: Region::default(),
            limit: crate::region::DEFAULT_LIMIT,
            last_enter: None,
        }
    }

    /// Caps each run's memory at `bytes` (default [`crate::region::DEFAULT_LIMIT`]); a chunk past
    /// it is an internal error.
    pub fn with_memory_limit(mut self, bytes: u32) -> Machine<'p> {
        self.limit = bytes;
        self.region = Region::default().with_limit(bytes);
        self
    }

    /// A machine over a region a session keeps between calls (its chunks and run block as the
    /// last call left them); [`Machine::into_region`] gives it back.
    pub fn resume(prog: &'p Program, region: Region) -> Machine<'p> {
        Machine {
            prog,
            region,
            limit: crate::region::DEFAULT_LIMIT,
            last_enter: None,
        }
    }

    pub fn into_region(self) -> Region {
        self.region
    }

    /// Starts a run: a fresh region (every chunk of the last run freed) with the run block set
    /// for `budget`.
    pub fn begin(&mut self, budget: Budget) {
        self.region = Region::new(budget).with_limit(self.limit);
        self.last_enter = None;
        self.region.place_data(&self.prog.data);
    }

    /// The program's runtime (its prelude's function ids), if it has one.
    pub fn runtime_ids(&self) -> Option<crate::lir::Runtime> {
        self.prog.runtime.clone()
    }

    pub fn region(&self) -> &Region {
        &self.region
    }

    pub fn region_mut(&mut self) -> &mut Region {
        &mut self.region
    }

    /// `begin`, then `call`, then the counts.
    pub fn run(&mut self, func: FuncId, args: &[Const], budget: Budget, imports: &mut dyn Imports) -> Run {
        self.begin(budget);
        let result = self.call(func, args, imports);
        let counts = self.region.counts();
        bench_rt::credit_steps(counts.steps);
        Run { result, counts }
    }

    /// Calls `func` with `args` inside the current run (counts and region carry on).
    pub fn call(&mut self, func: FuncId, args: &[Const], imports: &mut dyn Imports) -> Result<Returned, LirError> {
        let prog = self.prog;
        let Some(f) = prog.func(func) else {
            return Err(LirError::Internal(format!("no function f{}", func.0)));
        };
        let tys: Vec<ScalarTy> = args.iter().map(|a| a.ty()).collect();
        if tys != f.param_tys() {
            return Err(LirError::Internal(format!(
                "{} takes {:?}, given {tys:?}",
                f.name,
                f.param_tys()
            )));
        }
        let bits = args.iter().map(|a| ops::to_bits(*a)).collect();
        match self.exec(func, bits, imports) {
            Ok(mut vals) => {
                let status = if f.status && !vals.is_empty() {
                    vals.remove(0) as u32 as i32
                } else {
                    rb::STATUS_OK
                };
                let out = f.results.iter().zip(vals).map(|(t, v)| ops::from_bits(*t, v)).collect();
                Ok(if status == rb::STATUS_FAILED {
                    Returned::Failed(out)
                } else {
                    Returned::Value(out)
                })
            }
            Err(Stop::Internal(m)) => Err(LirError::Internal(m)),
            Err(Stop::Trap(kind, site)) => {
                let Some(s) = prog.sites.get(site.0 as usize) else {
                    return Err(LirError::Internal(format!("no site s{}", site.0)));
                };
                let mut t = Trap::new(kind, s.at.file, s.at.range);
                t.function = s.function.clone();
                Err(LirError::Trap(t))
            }
        }
    }

    fn enter_frame(
        &mut self,
        frames: &mut Vec<Frame<'p>>,
        locals: &mut Vec<u64>,
        func: FuncId,
        args: Vec<u64>,
    ) -> Result<(), Stop> {
        let Some(f) = self.prog.func(func) else {
            return internal(format!("no function f{}", func.0));
        };
        if args.len() != f.params as usize || f.params as usize > f.locals.len() {
            return internal(format!("{}: {} arguments", f.name, args.len()));
        }
        if frames.len() >= MAX_FRAMES || locals.len() + f.locals.len() > MAX_STACK_WORDS {
            // A depth budget past the engine's ceiling traps depth at the ceiling. Only counted
            // code has a site to report; uncounted runaway recursion stays internal.
            return match self.last_enter {
                Some(site) => Err(self.trap(TrapKind::Depth, site)),
                None => internal("too many frames"),
            };
        }
        let base = locals.len();
        locals.extend(args);
        locals.resize(base + f.locals.len(), 0);
        frames.push(Frame {
            func: f,
            base,
            ctl: vec![Ctl {
                block: f.body,
                pc: 0,
                label: None,
                is_loop: false,
            }],
        });
        Ok(())
    }

    fn exec(&mut self, func: FuncId, args: Vec<u64>, imports: &mut dyn Imports) -> Result<Vec<u64>, Stop> {
        let mut frames: Vec<Frame<'p>> = Vec::new();
        let mut locals: Vec<u64> = Vec::new();
        self.enter_frame(&mut frames, &mut locals, func, args)?;
        loop {
            let Some(fr) = frames.last_mut() else {
                return internal("no frame");
            };
            let f = fr.func;
            let Some(top) = fr.ctl.last_mut() else {
                return internal("no control");
            };
            let Some(block) = f.block(top.block) else {
                return internal(format!("{}: no block b{}", f.name, top.block.0));
            };
            let next = match block.get(top.pc) {
                None => {
                    fr.ctl.pop();
                    if !fr.ctl.is_empty() {
                        continue;
                    }
                    if !f.results.is_empty() {
                        return internal(format!("{} ends without a return", f.name));
                    }
                    Next::Return(if f.status { vec![0] } else { vec![] })
                }
                Some(stmt) => {
                    top.pc += 1;
                    let base = fr.base;
                    self.step(fr, &mut locals, base, stmt, imports)?
                }
            };
            match next {
                Next::Go => {}
                Next::Call(callee, args) => self.enter_frame(&mut frames, &mut locals, callee, args)?,
                Next::Return(vals) => {
                    let Some(done) = frames.pop() else {
                        return internal("no frame");
                    };
                    locals.truncate(done.base);
                    let Some(caller) = frames.last_mut() else {
                        return Ok(vals);
                    };
                    deliver(caller, &mut locals, done.func, vals)?;
                }
            }
        }
    }

    fn rb_u32(&self, off: u32) -> u32 {
        self.region.read_u32(self.region.run_block() + off)
    }

    fn rb_set_u32(&mut self, off: u32, v: u32) {
        let at = self.region.run_block() + off;
        self.region.write_u32(at, v);
    }

    fn trap(&mut self, kind: TrapKind, site: SiteId) -> Stop {
        let block = self.region.run_block();
        if rb::record_trap(&mut self.region, block, Some(kind), site.0).is_none() {
            return Stop::Internal("the run block is outside memory".into());
        }
        Stop::Trap(kind, site)
    }

    /// How a `Halt` ends the run: the trap the run block records, or an internal error when it
    /// records none (a chunk refused before any Bench operation set its site).
    fn halted(&self) -> Stop {
        let code = self.rb_u32(rb::TRAP_KIND);
        match rb::trap_kind(code) {
            Some(kind) => Stop::Trap(kind, SiteId(self.rb_u32(rb::TRAP_SITE))),
            None => Stop::Internal("the region is out of memory".into()),
        }
    }

    /// A run-block operation's answer as the step loop's: a trap it recorded, or memory it could
    /// not reach.
    fn block_op(r: Option<Result<(), TrapKind>>, site: SiteId) -> Result<(), Stop> {
        match r {
            Some(Ok(())) => Ok(()),
            Some(Err(kind)) => Err(Stop::Trap(kind, site)),
            None => internal("the run block is outside memory"),
        }
    }

    fn runtime(&self) -> Result<&'p Runtime, Stop> {
        self.prog
            .runtime
            .as_ref()
            .ok_or_else(|| Stop::Internal("a heap operation with no prelude".into()))
    }

    fn step(
        &mut self,
        fr: &mut Frame<'p>,
        locals: &mut [u64],
        base: usize,
        stmt: &'p Stmt,
        imports: &mut dyn Imports,
    ) -> Result<Next, Stop> {
        let f = fr.func;
        let val = |o: &Operand| -> Result<u64, Stop> {
            match o {
                Operand::Const(c) => Ok(ops::to_bits(*c)),
                Operand::Local(l) if (l.0 as usize) < f.locals.len() => Ok(locals[base + l.0 as usize]),
                Operand::Local(l) => internal(format!("{}: no local l{}", f.name, l.0)),
            }
        };
        let addr = |o: &Operand, off: u32| -> Result<u32, Stop> {
            (val(o)? as u32)
                .checked_add(off)
                .ok_or_else(|| Stop::Internal("an address past 4 GiB".into()))
        };
        let oob = || Stop::Internal(format!("{}: an access outside memory", f.name));
        match stmt {
            Stmt::Set { dst, op } => {
                let v = match op {
                    Op::Move(a) => val(a)?,
                    Op::Un(k, ty, a) => ops::un(*k, *ty, val(a)?)?,
                    Op::Bin(k, ty, a, c) => ops::bin(*k, *ty, val(a)?, val(c)?)?,
                    Op::Convert { from, to, signed, a } => ops::convert(*from, *to, *signed, val(a)?)?,
                    Op::Reinterpret { a, .. } => val(a)?,
                    Op::Select { cond, a, b } => {
                        if val(cond)? as u32 != 0 {
                            val(a)?
                        } else {
                            val(b)?
                        }
                    }
                    Op::Load { mem, addr: a, offset } => self.region.load(*mem, addr(a, *offset)?).ok_or_else(oob)?,
                    Op::RunBlock => u64::from(self.region.run_block()),
                };
                set(locals, base, f, *dst, v)?;
            }
            Stmt::Store {
                mem,
                addr: a,
                offset,
                value,
            } => {
                let at = addr(a, *offset)?;
                let v = val(value)?;
                self.region.store(*mem, at, v).ok_or_else(oob)?;
            }
            Stmt::Copy { dst, src, len } => {
                let (d, s, n) = (val(dst)? as u32, val(src)? as u32, val(len)? as u32);
                self.region.copy(d, s, n).ok_or_else(oob)?;
            }
            Stmt::Fill { dst, byte, len } => {
                let (d, v, n) = (val(dst)? as u32, val(byte)? as u8, val(len)? as u32);
                self.region.fill(d, v, n).ok_or_else(oob)?;
            }
            Stmt::Call { dsts, callee, args } => {
                let args = args.iter().map(val).collect::<Result<Vec<_>, _>>()?;
                match callee {
                    Callee::Func(id) => return Ok(Next::Call(*id, args)),
                    Callee::Import(id) => {
                        let Some(imp) = self.prog.imports.get(id.0 as usize) else {
                            return internal(format!("no import i{}", id.0));
                        };
                        let out = self.import(imp, &args, imports)?;
                        if dsts.len() != out.len() {
                            return internal(format!("{}: wrong result count", imp.name));
                        }
                        if imp.status && out.first().map(|s| *s as u32 as i32) == Some(rb::STATUS_TRAPPED) {
                            // The import wrote the record; a kind of 0 is its internal error.
                            let site = SiteId(self.rb_u32(rb::TRAP_SITE));
                            return match rb::trap_kind(self.rb_u32(rb::TRAP_KIND)) {
                                Some(kind) => Err(Stop::Trap(kind, site)),
                                None => internal(format!("{}: an internal error", imp.name)),
                            };
                        }
                        for (d, v) in dsts.iter().zip(out) {
                            set(locals, base, f, *d, v)?;
                        }
                    }
                }
            }
            Stmt::Block { label, body } | Stmt::Loop { label, body } => fr.ctl.push(Ctl {
                block: *body,
                pc: 0,
                label: Some(*label),
                is_loop: matches!(stmt, Stmt::Loop { .. }),
            }),
            Stmt::If { cond, then, els } => {
                let pick = if val(cond)? as u32 != 0 { Some(*then) } else { *els };
                if let Some(block) = pick {
                    fr.ctl.push(Ctl {
                        block,
                        pc: 0,
                        label: None,
                        is_loop: false,
                    });
                }
            }
            Stmt::Br(label) => branch(fr, *label)?,
            Stmt::BrIf { cond, label } => {
                if val(cond)? as u32 != 0 {
                    branch(fr, *label)?;
                }
            }
            Stmt::BrTable { index, labels, default } => {
                let i = val(index)? as u32 as usize;
                branch(fr, *labels.get(i).unwrap_or(default))?;
            }
            Stmt::Return(vals) | Stmt::Fail(vals) => {
                let mut out = Vec::with_capacity(vals.len() + 1);
                if f.status {
                    out.push(u64::from(matches!(stmt, Stmt::Fail(_))));
                }
                for v in vals {
                    out.push(val(v)?);
                }
                return Ok(Next::Return(out));
            }
            Stmt::Tick(site) => {
                let at = self.region.run_block() + rb::STEPS_LEFT;
                let left = self.region.read_u64(at);
                self.region.write_u64(at, left.wrapping_sub(1));
                if left == 0 {
                    return Err(self.trap(TrapKind::Steps, *site));
                }
                // the heartbeat, on the steps left as compiled code counts them (bench-wasm's `tick`)
                if left & (bench_rt::BEAT_STEPS - 1) == 0 {
                    bench_rt::beat();
                }
            }
            Stmt::Enter(site) => {
                self.last_enter = Some(*site);
                let depth = self.rb_u32(rb::DEPTH);
                if u64::from(depth) + 1 > u64::from(self.rb_u32(rb::DEPTH_LIMIT)) {
                    return Err(self.trap(TrapKind::Depth, *site));
                }
                self.rb_set_u32(rb::DEPTH, depth + 1);
                let peak = self.rb_u32(rb::PEAK).max(depth + 1);
                self.rb_set_u32(rb::PEAK, peak);
            }
            Stmt::Leave => {
                let Some(d) = self.rb_u32(rb::DEPTH).checked_sub(1) else {
                    return internal(format!("{}: leave below depth 0", f.name));
                };
                self.rb_set_u32(rb::DEPTH, d);
            }
            Stmt::Charge { n, site } => {
                let n = u64::from(val(n)? as u32);
                let block = self.region.run_block();
                Self::block_op(rb::charge(&mut self.region, block, n, site.0), *site)?;
            }
            Stmt::Reserve { n, site } => {
                let n = u64::from(val(n)? as u32);
                let block = self.region.run_block();
                Self::block_op(rb::reserve(&mut self.region, block, n, site.0), *site)?;
            }
            Stmt::Hold => self.rb_set_u32(rb::HELD, 0),
            Stmt::Site(site) => self.rb_set_u32(rb::ALLOC_SITE, site.0.wrapping_add(1)),
            Stmt::Halt => return Err(self.halted()),
            Stmt::Settle(site) => {
                let block = self.region.run_block();
                Self::block_op(rb::settle(&mut self.region, block, site.0), *site)?;
            }
            Stmt::TrapIf { cond, kind, site } => {
                if val(cond)? as u32 != 0 {
                    return Err(self.trap(*kind, *site));
                }
            }
            Stmt::Alloc { size, .. } => {
                return Ok(Next::Call(self.runtime()?.alloc, vec![val(size)?]));
            }
            Stmt::Dup(v) => return Ok(Next::Call(self.runtime()?.dup, vec![val(v)?])),
            Stmt::Drop { value, heap } => {
                let args = vec![val(value)?, u64::from(heap.0)];
                return Ok(Next::Call(self.runtime()?.drop, args));
            }
            Stmt::Unique { value, heap, .. } => {
                let Some(u) = self.runtime()?.unique.get(heap.0 as usize) else {
                    return internal(format!("no heap h{}", heap.0));
                };
                return Ok(Next::Call(*u, vec![val(value)?]));
            }
        }
        Ok(Next::Go)
    }

    fn import(&mut self, imp: &Import, args: &[u64], imports: &mut dyn Imports) -> Result<Vec<u64>, Stop> {
        if imp.name == RT_CHUNK {
            let min = args.first().copied().unwrap_or(0) as u32;
            // 0 when refused: the prelude's allocator records `memory` and halts.
            return Ok(vec![u64::from(self.region.chunk(min).unwrap_or(0))]);
        }
        if imp.status && imp.name == RT_PRIM {
            let Some(bridge) = imports.bridge() else {
                return internal("rt_prim with no bridge");
            };
            let &[prim, site, a, r] = args else {
                return internal("rt_prim takes four arguments");
            };
            let block = self.region.run_block();
            let status = bridge.call(self, block, prim as u32, site as u32, a as u32, r as u32);
            return Ok(vec![u64::from(status as u32)]);
        }
        let consts: Vec<Const> = imp
            .params
            .iter()
            .zip(args)
            .map(|(t, v)| ops::from_bits(*t, *v))
            .collect();
        let out = imports.call(imp, &consts)?;
        Ok(out.into_iter().map(ops::to_bits).collect())
    }
}

/// The interpreter's memory as a codec's: blocks come from the program's own `rt_alloc`, called
/// as a nested run of the machine (also from inside a running call: the primitive bridge).
impl crate::codec::CodecMem for Machine<'_> {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        self.region.load(mem, addr)
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        self.region.store(mem, addr, bits)
    }
    fn alloc(&mut self, size: u32) -> Option<u32> {
        let alloc = self.prog.runtime.as_ref()?.alloc;
        match self.call(alloc, &[Const::I32(size as i32)], &mut crate::interp::NoImports) {
            Ok(Returned::Value(v)) => match v.as_slice() {
                [Const::I32(p)] => Some(*p as u32),
                _ => None,
            },
            _ => None,
        }
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.region.bytes(addr, len).map(<[u8]>::to_vec)
    }
    fn with_bytes(&self, addr: u32, len: u32, f: &mut dyn FnMut(&[u8])) -> Option<()> {
        f(self.region.bytes(addr, len)?);
        Some(())
    }
    fn with_block(&self, at: u32, items_at: u32, unit: u32, f: &mut dyn FnMut(u32, &[u8])) -> Option<()> {
        let n = self.region.load(Mem::I32, at.checked_add(4)?)? as u32;
        f(n, self.region.bytes(at.checked_add(items_at)?, n.checked_mul(unit)?)?);
        Some(())
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.region.bytes_mut(addr, bytes.len() as u32)?.copy_from_slice(bytes);
        Some(())
    }
}

/// Writes a returning frame's values into the caller's locals: the call's `dsts`, or the `dst` of
/// the heap operation that called the prelude.
fn deliver(caller: &Frame<'_>, locals: &mut [u64], callee: &Func, vals: Vec<u64>) -> Result<(), Stop> {
    let Some(at) = caller.ctl.last() else {
        return internal("no control");
    };
    let stmt = caller.func.block(at.block).and_then(|b| b.get(at.pc.wrapping_sub(1)));
    let dsts: &[LocalId] = match stmt {
        Some(Stmt::Call { dsts, .. }) => dsts,
        Some(Stmt::Alloc { dst, .. } | Stmt::Unique { dst, .. }) => std::slice::from_ref(dst),
        Some(Stmt::Dup(_) | Stmt::Drop { .. }) => &[],
        _ => return internal("a return to no call"),
    };
    if dsts.len() != vals.len() {
        return internal(format!(
            "{}: {} results into {} locals",
            callee.name,
            vals.len(),
            dsts.len()
        ));
    }
    for (d, v) in dsts.iter().zip(vals) {
        set(locals, caller.base, caller.func, *d, v)?;
    }
    Ok(())
}

fn set(locals: &mut [u64], base: usize, f: &Func, dst: LocalId, v: u64) -> Result<(), Stop> {
    if dst.0 as usize >= f.locals.len() {
        return internal(format!("{}: no local l{}", f.name, dst.0));
    }
    locals[base + dst.0 as usize] = v;
    Ok(())
}

/// Unwinds control to `label`: a loop starts its next pass, a block is left.
fn branch(fr: &mut Frame<'_>, label: Label) -> Result<(), Stop> {
    let Some(i) = fr.ctl.iter().rposition(|c| c.label == Some(label)) else {
        return internal(format!("{}: no enclosing label L{}", fr.func.name, label.0));
    };
    fr.ctl.truncate(i + 1);
    if fr.ctl[i].is_loop {
        fr.ctl[i].pc = 0;
    } else {
        fr.ctl.pop();
    }
    Ok(())
}
