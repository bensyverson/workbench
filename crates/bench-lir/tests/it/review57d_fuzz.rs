//! Review 57d: a differential fuzz of `reuse_locals` over every control form. Random structured
//! functions (blocks, `If`, loops that count down and take `Br`/`BrIf` to their own label from any
//! depth, `Br`, `BrTable` and early `Return` leaving dead code behind, `Select`, calls with two
//! results, locals of three scalar types, reads of locals nobody wrote) run on the LIR interpreter
//! before and after the pass; the answers (value, trap, failure) must be the same.

use crate::common::*;
use bench_lir::reuse_locals::reuse_func_locals;
use bench_lir::verify::verify;
use bench_lir::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const TYS: [ScalarTy; 3] = [I32, I64, F64];

struct Gen {
    rng: Rng,
    /// Locals by type index in `TYS`.
    pool: [Vec<LocalId>; 3],
    /// Every enclosing label, loops' included (a branch to a loop's continues it).
    labels: Vec<Label>,
    max_depth: usize,
}

fn konst(t: ScalarTy, n: i32) -> Operand {
    Operand::Const(match t {
        I32 => Const::I32(n),
        I64 => Const::I64(n as i64),
        _ => Const::F64(n as f64),
    })
}

impl Gen {
    fn local(&mut self, t: usize) -> LocalId {
        let p = &self.pool[t];
        p[self.rng.below(p.len())]
    }
    fn operand(&mut self, t: usize) -> Operand {
        if self.rng.below(6) == 0 {
            konst(TYS[t], self.rng.below(7) as i32 - 3)
        } else {
            self.local(t).into()
        }
    }
    fn label(&mut self) -> Option<Label> {
        if self.labels.is_empty() {
            None
        } else {
            Some(self.labels[self.rng.below(self.labels.len())])
        }
    }
    fn dst(&mut self, b: &mut FuncBuilder, t: usize) -> LocalId {
        if self.rng.below(4) == 0 {
            let l = b.local(TYS[t]);
            self.pool[t].push(l);
            l
        } else {
            self.local(t)
        }
    }
    fn rets(&mut self) -> Vec<Operand> {
        (0..3).map(|t| self.operand(t)).collect()
    }
    fn simple(&mut self, b: &mut FuncBuilder) {
        let t = self.rng.below(3);
        let ty = TYS[t];
        match self.rng.below(8) {
            0..=2 => {
                let kinds: &[BinKind] = match t {
                    0 => &[BinKind::Add, BinKind::Sub, BinKind::Xor, BinKind::Mul, BinKind::LtS],
                    1 => &[BinKind::Add, BinKind::Sub, BinKind::Xor, BinKind::Mul],
                    _ => &[BinKind::Add, BinKind::Sub],
                };
                let kind = kinds[self.rng.below(kinds.len())];
                let (x, y) = (self.operand(t), self.operand(t));
                let d = self.dst(b, t);
                b.set(d, Op::Bin(kind, ty, x, y));
            }
            3 => {
                let x = self.operand(t);
                let d = self.dst(b, t);
                b.set(d, Op::Move(x));
            }
            4 => {
                let (c, x, y) = (self.operand(0), self.operand(t), self.operand(t));
                let d = self.dst(b, t);
                b.set(d, Op::Select { cond: c, a: x, b: y });
            }
            5 => {
                let (from, to) = [(0, 1), (1, 0), (0, 2)][self.rng.below(3)];
                let a = self.operand(from);
                let d = self.dst(b, to);
                b.set(
                    d,
                    Op::Convert {
                        from: TYS[from],
                        to: TYS[to],
                        signed: true,
                        a,
                    },
                );
            }
            6 => {
                // A call with two results; the callee is function 1.
                let a = self.operand(0);
                let d0 = self.dst(b, 0);
                let d1 = if self.rng.below(5) == 0 { d0 } else { self.dst(b, 0) };
                b.emit(Stmt::Call {
                    dsts: vec![d0, d1],
                    callee: Callee::Func(FuncId(1)),
                    args: vec![a],
                });
            }
            _ => {
                let x = self.local(t);
                b.set(x, Op::Bin(BinKind::Add, ty, x.into(), x.into()));
            }
        }
    }
    fn body(&mut self, b: &mut FuncBuilder, depth: usize, len: usize) {
        for _ in 0..len {
            let r = self.rng.below(if depth < self.max_depth { 14 } else { 8 });
            match r {
                0..=4 | 7 => self.simple(b),
                5 => {
                    if let Some(label) = self.label() {
                        let cond = self.operand(0);
                        b.emit(Stmt::BrIf { cond, label });
                    }
                }
                6 => {
                    if self.rng.below(3) == 0 {
                        if let Some(l) = self.label() {
                            b.emit(Stmt::Br(l));
                        }
                    } else if self.rng.below(2) == 0 {
                        let vs = self.rets();
                        b.emit(if self.rng.below(5) == 0 {
                            Stmt::Fail(vs)
                        } else {
                            Stmt::Return(vs)
                        });
                    } else if !self.labels.is_empty() {
                        let n = self.rng.below(3);
                        let labels: Vec<Label> = (0..n).map(|_| self.label().unwrap()).collect();
                        let default = self.label().unwrap();
                        let index = self.operand(0);
                        b.emit(Stmt::BrTable { index, labels, default });
                    }
                }
                8 | 9 => {
                    let cond = self.operand(0);
                    let n = 1 + self.rng.below(3);
                    let has_else = self.rng.below(2) == 0;
                    let then = b.sub(|b| self.body(b, depth + 1, n));
                    let els = if has_else {
                        Some(b.sub(|b| self.body(b, depth + 1, n)))
                    } else {
                        None
                    };
                    b.emit(Stmt::If { cond, then, els });
                }
                10 | 11 => {
                    let n = 1 + self.rng.below(4);
                    b.block(|b, out| {
                        self.labels.push(out);
                        self.body(b, depth + 1, n);
                        self.labels.pop();
                    });
                }
                _ => {
                    // block OUT { loop TOP { c -= 1; br_if (c <= 0) OUT; body; [br TOP] } }
                    let counter = b.let_(I32, Op::Move(konst(I32, 1 + self.rng.below(3) as i32)));
                    let n = 1 + self.rng.below(5);
                    let again = self.rng.below(3) != 0;
                    b.block(|b, out| {
                        self.labels.push(out);
                        b.loop_(|b, top| {
                            b.emit(Stmt::Tick(SiteId(0)));
                            b.set(counter, Op::Bin(BinKind::Sub, I32, counter.into(), konst(I32, 1)));
                            let done = b.let_(I32, Op::Bin(BinKind::LeS, I32, counter.into(), konst(I32, 0)));
                            b.emit(Stmt::BrIf {
                                cond: done.into(),
                                label: out,
                            });
                            self.labels.push(top);
                            self.body(b, depth + 1, n);
                            self.labels.pop();
                            if again {
                                b.emit(Stmt::Br(top));
                            }
                        });
                        self.labels.pop();
                    });
                }
            }
        }
    }
}

/// The function `f(i32, i64, i32, f64) -> (i32, i64, f64)` of `seed`, and the callee `g`.
fn random_program(seed: u64, max_depth: usize) -> Program {
    let mut callee = FuncBuilder::new("g", &[I32], &[I32, I32], false);
    let a = callee.let_(I32, Op::Bin(BinKind::Add, I32, callee.param(0).into(), konst(I32, 1)));
    let c = callee.let_(I32, Op::Bin(BinKind::Mul, I32, callee.param(0).into(), konst(I32, 3)));
    callee.emit(Stmt::Return(vec![a.into(), c.into()]));
    let mut b = FuncBuilder::new("f", &[I32, I64, I32, F64], &[I32, I64, F64], true);
    let mut g = Gen {
        rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        pool: [vec![b.param(0), b.param(2)], vec![b.param(1)], vec![b.param(3)]],
        labels: Vec::new(),
        max_depth,
    };
    for t in 0..3 {
        for _ in 0..(1 + g.rng.below(5)) {
            let l = b.local(TYS[t]);
            g.pool[t].push(l);
        }
    }
    let len = 3 + g.rng.below(14);
    g.body(&mut b, 0, len);
    let vs = g.rets();
    b.emit(Stmt::Return(vs));
    let mut p = program(vec![b.finish(), callee.finish()]);
    site(&mut p, &[bench_rt::TrapKind::Steps], 0, "f");
    p
}

fn calls() -> Vec<Vec<Const>> {
    [(0, 0, 0), (1, 5, 0), (0, 1, 3), (2, -5, 7), (-3, 7, 1)]
        .iter()
        .map(|(a, b, c)| {
            vec![
                Const::I32(*a),
                Const::I64(*b),
                Const::I32(*c),
                Const::F64(*a as f64 + 0.5),
            ]
        })
        .collect()
}

/// Seeds `lo..hi` at one depth; the first disagreement panics with both programs.
fn fuzz(lo: u64, hi: u64, depth: usize) {
    for seed in lo..hi {
        let p = random_program(seed, depth);
        assert_eq!(
            verify(&p),
            vec![],
            "generator, seed {seed}:\n{}",
            print::print_program(&p)
        );
        let mut q = p.clone();
        reuse_func_locals(&mut q.funcs[0]);
        assert_eq!(verify(&q), vec![], "pass broke verify, seed {seed}");
        for args in calls() {
            let small = bench_rt::Budget { steps: 5_000, ..big() };
            let (x, y) = (run_with(&p, "f", &args, small), run_with(&q, "f", &args, small));
            assert_eq!(
                x.result,
                y.result,
                "seed {seed} depth {depth} args {args:?}\nbefore:\n{}\nafter:\n{}",
                print::print_program(&p),
                print::print_program(&q)
            );
        }
    }
}

#[test]
fn fuzz_shallow() {
    fuzz(1, 4000, 2);
}

#[test]
fn fuzz_deep() {
    fuzz(1, 4000, 4);
}
