//! One function's body: its locals and its statements as instructions.

use bench_lir::{
    BlockId, Callee, Const, Func, FuncId, Label, LocalId, MAX_NEST, Mem, Op, Operand, Program, ScalarTy, Stmt,
};

use crate::leb;
use crate::opcodes::*;
use crate::{EncodeError, Strip};

/// What a function's body needs to know about its program.
pub struct Ctx<'a> {
    pub prog: &'a Program,
    /// Function imports come first in wasm's function index space.
    pub func_imports: u32,
    /// The function index of the heartbeat import (`crate::RT_BEAT`), which a tick calls.
    pub beat: u32,
    /// What a measurement leaves out of the code (nothing, in the product).
    pub strip: crate::Strip,
}

/// The locals the budget expansions use, appended after the function's own.
#[derive(Clone, Copy)]
pub struct Scratch {
    /// Two `i64`s and one `i32`.
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

pub struct Body<'a> {
    pub ctx: &'a Ctx<'a>,
    pub func: &'a Func,
    pub out: Vec<u8>,
    /// The enclosing wasm control constructs, innermost last: a block or loop knows its label, an
    /// `if` or an expansion's own `if` does not.
    labels: Vec<Option<Label>>,
    pub scratch: Scratch,
}

pub fn malformed<T>(what: impl Into<String>) -> Result<T, EncodeError> {
    Err(EncodeError::Malformed(what.into()))
}

/// The function's local declarations and code, as the code section holds them (without the size).
pub fn function_body(ctx: &Ctx<'_>, func: &Func) -> Result<Vec<u8>, EncodeError> {
    let n = func.locals.len() as u32;
    let scratch = Scratch {
        a: n,
        b: n + 1,
        c: n + 2,
    };
    let mut body = Body {
        ctx,
        func,
        out: Vec::new(),
        labels: Vec::new(),
        scratch,
    };
    let mut decl: Vec<(u32, u8)> = Vec::new();
    let extra: &[ScalarTy] = if func.status {
        &[ScalarTy::I64, ScalarTy::I64, ScalarTy::I32]
    } else {
        &[]
    };
    for t in func.locals.iter().skip(func.params as usize).chain(extra) {
        let t = val_type(*t);
        match decl.last_mut() {
            Some((count, last)) if *last == t => *count += 1,
            _ => decl.push((1, t)),
        }
    }
    let mut bytes = Vec::new();
    leb::write_u(&mut bytes, decl.len() as u64);
    for (count, t) in decl {
        leb::write_u(&mut bytes, u64::from(count));
        bytes.push(t);
    }
    body.block(func.body)?;
    // A function that falls off its end: a status function without results returns 0; one with
    // results cannot (L112), but an `if` whose arms both return leaves wasm unable to see that.
    if func.results.is_empty() {
        if func.status {
            body.i32_const(0);
        }
    } else {
        body.op(UNREACHABLE);
    }
    body.op(END);
    bytes.extend(body.out);
    Ok(bytes)
}

impl Body<'_> {
    pub fn op(&mut self, b: u8) {
        self.out.push(b);
    }

    pub fn u(&mut self, v: u64) {
        leb::write_u(&mut self.out, v);
    }

    pub fn i32_const(&mut self, v: i32) {
        self.op(I32_CONST);
        leb::write_s(&mut self.out, i64::from(v));
    }

    pub fn i64_const(&mut self, v: i64) {
        self.op(I64_CONST);
        leb::write_s(&mut self.out, v);
    }

    pub fn local_get(&mut self, i: u32) {
        self.op(LOCAL_GET);
        self.u(u64::from(i));
    }

    pub fn local_set(&mut self, i: u32) {
        self.op(LOCAL_SET);
        self.u(u64::from(i));
    }

    /// The run block's address.
    pub fn block_addr(&mut self) {
        self.op(GLOBAL_GET);
        self.u(0);
    }

    /// A memory instruction on the run block's field: the opcode, alignment and offset.
    pub fn memarg(&mut self, opcode: u8, align: u8, offset: u32) {
        self.op(opcode);
        self.op(align);
        self.u(u64::from(offset));
    }

    fn local(&self, l: LocalId) -> Result<u32, EncodeError> {
        if (l.0 as usize) < self.func.locals.len() {
            Ok(l.0)
        } else {
            malformed(format!("{}: no local l{}", self.func.name, l.0))
        }
    }

    pub fn operand(&mut self, o: &Operand) -> Result<(), EncodeError> {
        match o {
            Operand::Local(l) => {
                let i = self.local(*l)?;
                self.local_get(i);
            }
            Operand::Const(Const::I32(v)) => self.i32_const(*v),
            Operand::Const(Const::I64(v)) => self.i64_const(*v),
            Operand::Const(Const::F32(v)) => {
                self.op(F32_CONST);
                self.out.extend(v.to_bits().to_le_bytes());
            }
            Operand::Const(Const::F64(v)) => {
                self.op(F64_CONST);
                self.out.extend(v.to_bits().to_le_bytes());
            }
        }
        Ok(())
    }

    fn set(&mut self, l: LocalId) -> Result<(), EncodeError> {
        let i = self.local(l)?;
        self.local_set(i);
        Ok(())
    }

    /// The function index of a LIR function.
    fn func_index(&self, f: FuncId) -> Result<u64, EncodeError> {
        match self.ctx.prog.func(f) {
            Some(_) => Ok(u64::from(self.ctx.func_imports + f.0)),
            None => malformed(format!("no function f{}", f.0)),
        }
    }

    pub fn call_func(&mut self, f: FuncId) -> Result<(), EncodeError> {
        let at = self.func_index(f)?;
        self.op(CALL);
        self.u(at);
        Ok(())
    }

    /// Pushes the zeros that stand for this function's results, after its status, in a trap's
    /// early return.
    pub fn zeros(&mut self) {
        for t in self.func.results.clone() {
            match t {
                ScalarTy::I32 => self.i32_const(0),
                ScalarTy::I64 => self.i64_const(0),
                ScalarTy::F32 => {
                    self.op(F32_CONST);
                    self.out.extend([0; 4]);
                }
                ScalarTy::F64 => {
                    self.op(F64_CONST);
                    self.out.extend([0; 8]);
                }
            }
        }
    }

    /// `return` with status 2 and zeros for the results.
    pub fn return_trapped(&mut self) {
        self.i32_const(2);
        self.zeros();
        self.op(RETURN);
    }

    fn depth(&self, label: Label) -> Result<u64, EncodeError> {
        match self.labels.iter().rev().position(|l| *l == Some(label)) {
            Some(d) => Ok(d as u64),
            None => malformed(format!("{}: no enclosing label L{}", self.func.name, label.0)),
        }
    }

    /// Runs `inside` in a new `if`/`end` that has no label.
    pub fn if_unlabeled(
        &mut self,
        inside: impl FnOnce(&mut Self) -> Result<(), EncodeError>,
    ) -> Result<(), EncodeError> {
        self.op(IF);
        self.op(VOID);
        self.labels.push(None);
        inside(self)?;
        self.labels.pop();
        self.op(END);
        Ok(())
    }

    fn nest(&mut self, label: Option<Label>, opcode: u8, body: BlockId) -> Result<(), EncodeError> {
        if self.labels.len() >= MAX_NEST {
            return malformed("control nested too deep");
        }
        self.op(opcode);
        self.op(VOID);
        self.labels.push(label);
        self.block(body)?;
        self.labels.pop();
        self.op(END);
        Ok(())
    }

    fn block(&mut self, id: BlockId) -> Result<(), EncodeError> {
        let Some(stmts) = self.func.block(id) else {
            return malformed(format!("{}: no block b{}", self.func.name, id.0));
        };
        for s in stmts {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn mem_at(&mut self, opcode: u8, mem: Mem, offset: u32) {
        self.memarg(opcode, align_log2(mem), offset);
    }

    fn compute(&mut self, op: &Op) -> Result<(), EncodeError> {
        let mismatch = |what: &str| malformed(format!("an operation the LIR does not allow: {what}"));
        match op {
            Op::Move(a) => self.operand(a)?,
            Op::Un(k, ty, a) => {
                let Some(code) = un_op(*k, *ty) else {
                    return mismatch(&format!("{k:?} at {ty:?}"));
                };
                self.operand(a)?;
                self.op(code);
            }
            Op::Bin(k, ty, a, b) => {
                let Some(code) = bin_op(*k, *ty) else {
                    return mismatch(&format!("{k:?} at {ty:?}"));
                };
                self.operand(a)?;
                self.operand(b)?;
                self.op(code);
            }
            Op::Convert { from, to, signed, a } => {
                let Some(code) = convert_op(*from, *to, *signed) else {
                    return mismatch(&format!("convert {from:?} to {to:?}"));
                };
                self.operand(a)?;
                self.out.extend(code);
            }
            Op::Reinterpret { from, a } => {
                self.operand(a)?;
                self.op(reinterpret_op(*from));
            }
            Op::Select { cond, a, b } => {
                self.operand(a)?;
                self.operand(b)?;
                self.operand(cond)?;
                self.op(SELECT);
            }
            Op::Load { mem, addr, offset } => {
                self.operand(addr)?;
                self.mem_at(load_op(*mem), *mem, *offset);
            }
            Op::RunBlock => self.block_addr(),
        }
        Ok(())
    }

    fn call(&mut self, dsts: &[LocalId], callee: Callee, args: &[Operand]) -> Result<(), EncodeError> {
        for a in args {
            self.operand(a)?;
        }
        let status = match callee {
            Callee::Func(f) => {
                self.call_func(f)?;
                self.ctx.prog.func(f).is_some_and(|f| f.status)
            }
            Callee::Import(i) => {
                let Some(imp) = self.ctx.prog.imports.get(i.0 as usize) else {
                    return malformed(format!("no import i{}", i.0));
                };
                let status = imp.status;
                self.op(CALL);
                self.u(u64::from(i.0));
                status
            }
        };
        for d in dsts.iter().rev() {
            self.set(*d)?;
        }
        if status {
            // The callee that trapped already wrote the record: this function returns 2 at once.
            let Some(st) = dsts.first() else {
                return malformed("a status call with no destination for the status");
            };
            let st = self.local(*st)?;
            self.local_get(st);
            self.i32_const(2);
            self.op(I32_EQ);
            self.if_unlabeled(|b| {
                b.return_trapped();
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The recursive part: control nests, everything else is `leaf`. Kept small so a program
    /// nested to `MAX_NEST` costs little stack even unoptimized.
    fn stmt(&mut self, s: &Stmt) -> Result<(), EncodeError> {
        match s {
            Stmt::Block { label, body } => self.nest(Some(*label), BLOCK, *body),
            Stmt::Loop { label, body } => self.nest(Some(*label), LOOP, *body),
            Stmt::If { cond, then, els } => self.if_stmt(cond, *then, *els),
            _ => self.leaf(s),
        }
    }

    fn if_stmt(&mut self, cond: &Operand, then: BlockId, els: Option<BlockId>) -> Result<(), EncodeError> {
        if self.labels.len() >= MAX_NEST {
            return malformed("control nested too deep");
        }
        self.operand(cond)?;
        self.op(IF);
        self.op(VOID);
        self.labels.push(None);
        self.block(then)?;
        if let Some(e) = els {
            self.op(ELSE);
            self.block(e)?;
        }
        self.labels.pop();
        self.op(END);
        Ok(())
    }

    fn leaf(&mut self, s: &Stmt) -> Result<(), EncodeError> {
        match s {
            Stmt::Set { dst, op } => {
                self.compute(op)?;
                self.set(*dst)?;
            }
            Stmt::Store {
                mem,
                addr,
                offset,
                value,
            } => {
                self.operand(addr)?;
                self.operand(value)?;
                self.mem_at(store_op(*mem), *mem, *offset);
            }
            Stmt::Copy { dst, src, len } => {
                for o in [dst, src, len] {
                    self.operand(o)?;
                }
                self.out.extend([PREFIX, MEMORY_COPY, 0, 0]);
            }
            Stmt::Fill { dst, byte, len } => {
                for o in [dst, byte, len] {
                    self.operand(o)?;
                }
                self.out.extend([PREFIX, MEMORY_FILL, 0]);
            }
            Stmt::Call { dsts, callee, args } => self.call(dsts, *callee, args)?,
            Stmt::Br(label) => {
                let d = self.depth(*label)?;
                self.op(BR);
                self.u(d);
            }
            Stmt::BrIf { cond, label } => {
                let d = self.depth(*label)?;
                self.operand(cond)?;
                self.op(BR_IF);
                self.u(d);
            }
            Stmt::BrTable { index, labels, default } => {
                let depths = labels.iter().map(|l| self.depth(*l)).collect::<Result<Vec<_>, _>>()?;
                let default = self.depth(*default)?;
                self.operand(index)?;
                self.op(BR_TABLE);
                self.u(depths.len() as u64);
                for d in depths {
                    self.u(d);
                }
                self.u(default);
            }
            Stmt::Return(vals) | Stmt::Fail(vals) => {
                if self.func.status {
                    self.i32_const(i32::from(matches!(s, Stmt::Fail(_))));
                }
                for v in vals {
                    self.operand(v)?;
                }
                self.op(RETURN);
            }
            Stmt::Tick(_)
            | Stmt::Enter(_)
            | Stmt::Leave
            | Stmt::Charge { .. }
            | Stmt::Reserve { .. }
            | Stmt::Hold
            | Stmt::Settle(_)
                if self.ctx.strip.charges => {}
            Stmt::TrapIf { kind, .. } if self.ctx.strip.checks && Strip::is_arithmetic(*kind) => {}
            Stmt::Tick(site) => self.tick(*site)?,
            Stmt::Enter(site) => self.enter(*site)?,
            Stmt::Leave => self.leave(),
            Stmt::Charge { n, site } => self.charge(n, *site)?,
            Stmt::Reserve { n, site } => self.reserve(n, *site)?,
            Stmt::Hold => self.hold(),
            Stmt::Settle(site) => self.settle(*site)?,
            Stmt::Site(site) => self.alloc_site(*site),
            // The run ends: a trap out of the module, which the engine reads the run block's record
            // for (`engine::halted`).
            Stmt::Halt => self.op(UNREACHABLE),
            Stmt::TrapIf { cond, kind, site } => self.trap_if(cond, *kind, *site)?,
            Stmt::Block { .. } | Stmt::Loop { .. } | Stmt::If { .. } => {
                return malformed("control reached the leaf encoder");
            }
            Stmt::Alloc { dst, size } => {
                let rt = self.runtime()?;
                self.operand(size)?;
                self.call_func(rt.alloc)?;
                self.set(*dst)?;
            }
            Stmt::Dup(v) => {
                let rt = self.runtime()?;
                self.operand(v)?;
                self.call_func(rt.dup)?;
            }
            Stmt::Drop { value, heap } => {
                let rt = self.runtime()?;
                self.operand(value)?;
                self.i32_const(heap.0 as i32);
                self.call_func(rt.drop)?;
            }
            Stmt::Unique { dst, value, heap } => {
                let rt = self.runtime()?;
                let Some(u) = rt.unique.get(heap.0 as usize) else {
                    return malformed(format!("no heap h{}", heap.0));
                };
                self.operand(value)?;
                self.call_func(*u)?;
                self.set(*dst)?;
            }
        }
        Ok(())
    }

    fn runtime(&self) -> Result<bench_lir::Runtime, EncodeError> {
        match &self.ctx.prog.runtime {
            Some(rt) => Ok(rt.clone()),
            None => malformed("a heap statement in a program with no prelude"),
        }
    }
}
