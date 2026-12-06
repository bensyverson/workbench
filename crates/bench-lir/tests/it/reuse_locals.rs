//! The reuse-locals pass (`bench_lir::reuse_locals`): locals of one type whose live ranges are
//! disjoint share a slot. Every case runs the function before and after on the LIR interpreter and
//! requires the same answers, so a range cut one position short (a loop's back edge, a read of an
//! unwritten zero, a branch past a definition) changes a result and fails.

use crate::common::*;
use bench_lir::reuse_locals::reuse_func_locals;
use bench_lir::verify::verify;
use bench_lir::*;

fn bin(k: BinKind, ty: ScalarTy, a: impl Into<Operand>, b: impl Into<Operand>) -> Op {
    Op::Bin(k, ty, a.into(), b.into())
}

fn add(a: impl Into<Operand>, b: impl Into<Operand>) -> Op {
    bin(BinKind::Add, I32, a, b)
}

fn k(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

/// A program of these functions with one steps site (id 0), which `lp` ticks.
fn prog(funcs: Vec<Func>) -> Program {
    let mut p = program(funcs);
    site(&mut p, &[bench_rt::TrapKind::Steps], 0, "f");
    p
}

/// A loop that is charged a step per pass, so a wrong pass that makes it endless traps instead of
/// hanging the suite.
fn lp(b: &mut FuncBuilder, fill: impl FnOnce(&mut FuncBuilder, Label)) {
    b.loop_(|b, top| {
        b.emit(Stmt::Tick(SiteId(0)));
        fill(b, top);
    });
}

/// Runs `f` (named `f`) on each argument list before and after the pass; they must agree. Returns
/// the local counts before and after.
fn check(f: Func, calls: &[Vec<Const>]) -> (usize, usize) {
    let before = f.locals.len();
    let mut g = f.clone();
    reuse_func_locals(&mut g);
    let (p, q) = (prog(vec![f]), prog(vec![g.clone()]));
    assert_eq!(
        verify(&q),
        vec![],
        "the pass broke the program:\n{}",
        print::print_program(&q)
    );
    for args in calls {
        let small = bench_rt::Budget { steps: 20_000, ..big() };
        let (x, y) = (run_with(&p, "f", args, small), run_with(&q, "f", args, small));
        assert_eq!(
            x.result,
            y.result,
            "args {args:?}\nbefore:\n{}\nafter:\n{}",
            print::print_program(&p),
            print::print_program(&q)
        );
    }
    assert_eq!(g.params, p.funcs[0].params);
    assert_eq!(g.param_tys(), p.funcs[0].param_tys());
    (before, g.locals.len())
}

fn ret(b: &mut FuncBuilder, ls: &[LocalId]) {
    b.emit(Stmt::Return(ls.iter().map(|l| (*l).into()).collect()));
}

fn ints(ns: &[i32]) -> Vec<Const> {
    ns.iter().map(|n| Const::I32(*n)).collect()
}

#[test]
fn a_chain_of_temporaries_shares_one_slot() {
    // Each temporary dies where the next is born (read, then written, in one statement).
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let t1 = b.let_(I32, add(b.param(0), k(1)));
    let t2 = b.let_(I32, add(t1, k(2)));
    let t3 = b.let_(I32, add(t2, k(3)));
    let t4 = b.let_(I32, add(t3, k(4)));
    ret(&mut b, &[t4]);
    assert_eq!(check(b.finish(), &[ints(&[5])]), (5, 1));
}

#[test]
fn overlapping_locals_keep_their_own_slots() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let x = b.let_(I32, add(b.param(0), k(1)));
    let y = b.let_(I32, add(b.param(0), k(2)));
    let z = b.let_(I32, add(x, y));
    ret(&mut b, &[z]);
    // x and y are live together; z may take x's or y's slot (read in its own statement).
    assert_eq!(check(b.finish(), &[ints(&[5])]), (4, 2));
}

#[test]
fn locals_of_different_types_never_share() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let a = b.let_(I32, add(b.param(0), k(1)));
    let c = b.let_(
        I64,
        Op::Convert {
            from: I32,
            to: I64,
            signed: true,
            a: a.into(),
        },
    );
    let d = b.let_(I64, bin(BinKind::Add, I64, c, Operand::Const(Const::I64(1))));
    let e = b.let_(
        I32,
        Op::Convert {
            from: I64,
            to: I32,
            signed: true,
            a: d.into(),
        },
    );
    ret(&mut b, &[e]);
    let (before, after) = check(b.finish(), &[ints(&[5])]);
    assert_eq!(before, 5);
    assert_eq!(after, 2, "one i32 slot and one i64 slot");
}

#[test]
fn the_parameters_stay_first_and_a_dead_one_gives_its_slot_away() {
    let mut b = FuncBuilder::new("f", &[I32, I64, I32], &[I32], true);
    let t = b.let_(I32, add(b.param(2), k(1)));
    ret(&mut b, &[t]);
    let f = b.finish();
    let mut g = f.clone();
    reuse_func_locals(&mut g);
    assert_eq!(g.params, 3);
    assert_eq!(g.param_tys(), [I32, I64, I32]);
    // t takes param 2's slot (its last read is t's own definition); it cannot take the i64's.
    assert_eq!(g.locals, vec![I32, I64, I32]);
    check(f, &[vec![Const::I32(1), Const::I64(2), Const::I32(3)]]);
}

#[test]
fn the_arms_of_an_if_share() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let out = b.local(I32);
    b.if_else(
        b.param(0),
        |b| {
            let t = b.let_(I32, add(k(10), k(1)));
            let u = b.let_(I32, add(t, t));
            b.set(out, Op::Move(u.into()));
        },
        |b| {
            let t = b.let_(I32, add(k(20), k(2)));
            let u = b.let_(I32, add(t, t));
            b.set(out, Op::Move(u.into()));
        },
    );
    ret(&mut b, &[out]);
    let (before, after) = check(b.finish(), &[ints(&[0]), ints(&[1])]);
    assert_eq!(before, 6);
    assert!(after <= 3, "{after}");
}

#[test]
fn a_loop_extends_a_value_read_on_the_next_pass() {
    // `x` is written once, before the loop, and read once per pass, at the loop's top. That read is
    // its last position, and `r` is first written by the same statement, so a range that ended there
    // would hand `x`'s slot to `r` and the second pass would read `r`.
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let n = b.let_(I32, Op::Move(b.param(0).into()));
    let x = b.let_(I32, add(b.param(0), k(5)));
    let acc = b.let_(I32, Op::Move(k(0)));
    lp(&mut b, |b, top| {
        let r = b.let_(I32, add(x, k(1)));
        b.set(acc, add(acc, r));
        b.set(n, add(n, k(-1)));
        b.emit(Stmt::BrIf {
            cond: n.into(),
            label: top,
        });
    });
    ret(&mut b, &[acc]);
    check(b.finish(), &[ints(&[1]), ints(&[3]), ints(&[7])]);
}

#[test]
fn a_loop_extends_a_value_defined_before_it_and_read_only_early() {
    // `seed` is last read in the first half of the loop body, yet the loop runs that read again.
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let n = b.let_(I32, Op::Move(b.param(0).into()));
    let seed = b.let_(I32, Op::Move(k(7)));
    let acc = b.let_(I32, Op::Move(k(0)));
    lp(&mut b, |b, top| {
        b.set(acc, add(acc, seed));
        let t = b.let_(I32, add(acc, k(3)));
        let u = b.let_(I32, bin(BinKind::Mul, I32, t, k(2)));
        b.set(acc, Op::Move(u.into()));
        b.set(n, add(n, k(-1)));
        b.emit(Stmt::BrIf {
            cond: n.into(),
            label: top,
        });
    });
    ret(&mut b, &[acc]);
    let (before, after) = check(b.finish(), &[ints(&[1]), ints(&[2]), ints(&[5])]);
    assert!(after < before, "{before} -> {after}: t and u should still share");
}

#[test]
fn nested_loops_extend_through_the_outer_one() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32, I32], true);
    let outer = b.let_(I32, Op::Move(b.param(0).into()));
    let carry = b.let_(I32, Op::Move(k(1)));
    let total = b.let_(I32, Op::Move(k(0)));
    lp(&mut b, |b, otop| {
        // `carry` is read here, before the inner loop, and rewritten after it.
        b.set(total, add(total, carry));
        let inner = b.let_(I32, Op::Move(k(3)));
        lp(b, |b, itop| {
            let t = b.let_(I32, add(inner, outer));
            b.set(total, add(total, t));
            b.set(inner, add(inner, k(-1)));
            b.emit(Stmt::BrIf {
                cond: inner.into(),
                label: itop,
            });
        });
        let w = b.let_(I32, add(total, k(1)));
        b.set(carry, add(w, w));
        b.set(outer, add(outer, k(-1)));
        b.emit(Stmt::BrIf {
            cond: outer.into(),
            label: otop,
        });
    });
    ret(&mut b, &[total, carry]);
    check(b.finish(), &[ints(&[1]), ints(&[2]), ints(&[4])]);
}

#[test]
fn a_read_of_an_unwritten_local_still_sees_zero() {
    // `acc` starts at the interpreter's zero and is never assigned before its first read. An earlier
    // temporary of the same type must not leave its value in acc's slot.
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let early = b.let_(I32, add(b.param(0), k(41)));
    let early2 = b.let_(I32, add(early, k(1)));
    let dead = b.let_(I32, add(early2, k(0)));
    let acc = b.local(I32);
    let n = b.let_(I32, Op::Move(b.param(0).into()));
    lp(&mut b, |b, top| {
        b.set(acc, add(acc, k(2)));
        b.set(n, add(n, k(-1)));
        b.emit(Stmt::BrIf {
            cond: n.into(),
            label: top,
        });
    });
    let _ = dead;
    ret(&mut b, &[acc]);
    check(b.finish(), &[ints(&[1]), ints(&[3])]);
}

#[test]
fn a_definition_on_one_path_still_reads_zero_on_the_other() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let early = b.let_(I32, add(b.param(0), k(41)));
    let early2 = b.let_(I32, add(early, k(1)));
    let x = b.local(I32);
    b.if_(b.param(0), |b| {
        b.set(x, add(early2, k(5)));
    });
    ret(&mut b, &[x]);
    // With the parameter 0 the `if` is skipped: x must read zero, not early2's value (42).
    check(b.finish(), &[ints(&[0]), ints(&[1])]);
}

#[test]
fn a_branch_out_before_a_definition_leaves_zero() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let early = b.let_(I32, add(b.param(0), k(41)));
    let early2 = b.let_(I32, add(early, k(1)));
    let x = b.local(I32);
    b.block(|b, out| {
        b.emit(Stmt::BrIf {
            cond: b_param(),
            label: out,
        });
        b.set(x, add(early2, k(5)));
    });
    ret(&mut b, &[x]);
    check(b.finish(), &[ints(&[0]), ints(&[1])]);
}

fn b_param() -> Operand {
    l(0)
}

#[test]
fn a_definition_before_the_branch_out_is_live_to_the_end_of_the_block() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let x = b.let_(I32, add(b.param(0), k(5)));
    b.block(|b, out| {
        b.emit(Stmt::BrIf {
            cond: b_param(),
            label: out,
        });
        let t = b.let_(I32, add(k(1), k(2)));
        let u = b.let_(I32, add(t, t));
        b.set(x, add(x, u));
    });
    ret(&mut b, &[x]);
    check(b.finish(), &[ints(&[0]), ints(&[1])]);
}

#[test]
fn a_dead_definition_does_not_clobber_a_live_local() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let live = b.let_(I32, add(b.param(0), k(5)));
    let _dead = b.let_(I32, add(k(100), k(1)));
    let r = b.let_(I32, add(live, k(1)));
    ret(&mut b, &[r]);
    let (before, after) = check(b.finish(), &[ints(&[2])]);
    assert!(after < before);
}

#[test]
fn a_dead_result_of_a_call_does_not_share_with_a_live_one() {
    // `dead` is written second by the call and never read; if it took the live result's slot it
    // would overwrite it.
    let mut callee = FuncBuilder::new("g", &[I32], &[I32, I32], false);
    let a = callee.let_(I32, add(callee.param(0), k(1)));
    let c = callee.let_(I32, add(callee.param(0), k(2)));
    ret(&mut callee, &[a, c]);
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let dead = b.local(I32);
    let live = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![live, dead],
        callee: Callee::Func(FuncId(1)),
        args: vec![b.param(0).into()],
    });
    ret(&mut b, &[live]);
    let (f, g) = (b.finish(), callee.finish());
    let mut after = f.clone();
    reuse_func_locals(&mut after);
    let (p, q) = (prog(vec![f, g.clone()]), prog(vec![after, g]));
    assert_eq!(values(&run(&q, "f", &ints(&[5]))), ints(&[6]));
    assert_eq!(values(&run(&p, "f", &ints(&[5]))), ints(&[6]));
}

#[test]
fn two_results_of_one_call_get_two_slots() {
    let mut callee = FuncBuilder::new("g", &[I32], &[I32, I32], false);
    let a = callee.let_(I32, add(callee.param(0), k(1)));
    let c = callee.let_(I32, add(callee.param(0), k(2)));
    ret(&mut callee, &[a, c]);
    let mut b = FuncBuilder::new("f", &[I32], &[I32, I32], true);
    let (x, y) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Call {
        dsts: vec![x, y],
        callee: Callee::Func(FuncId(1)),
        args: vec![b.param(0).into()],
    });
    ret(&mut b, &[y, x]);
    let mut f = b.finish();
    let g = callee.finish();
    let before = prog(vec![f.clone(), g.clone()]);
    reuse_func_locals(&mut f);
    let after = prog(vec![f.clone(), g]);
    assert_eq!(verify(&after), vec![]);
    assert_eq!(
        values(&run(&before, "f", &ints(&[5]))),
        values(&run(&after, "f", &ints(&[5])))
    );
    assert_eq!(values(&run(&after, "f", &ints(&[5]))), ints(&[7, 6]));
}

#[test]
fn a_pass_over_a_program_changes_every_function_and_the_second_pass_changes_nothing() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let t1 = b.let_(I32, add(b.param(0), k(1)));
    let t2 = b.let_(I32, add(t1, k(2)));
    let t3 = b.let_(I32, add(t2, k(3)));
    ret(&mut b, &[t3]);
    let mut p = prog(vec![b.finish()]);
    bench_lir::reuse_locals::reuse_locals(&mut p);
    assert_eq!(p.funcs[0].locals.len(), 1);
    let once = p.clone();
    bench_lir::reuse_locals::reuse_locals(&mut p);
    assert_eq!(p, once);
}

/// A seeded generator of structured functions (blocks, branches, loops that count down, reads of
/// locals nobody wrote); before and after the pass they must agree on every input.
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

struct Gen<'a> {
    rng: &'a mut Rng,
    pool: Vec<LocalId>,
    labels: Vec<Label>,
}

impl Gen<'_> {
    fn operand(&mut self) -> Operand {
        if self.rng.below(5) == 0 {
            k(self.rng.below(7) as i32 - 3)
        } else {
            self.pool[self.rng.below(self.pool.len())].into()
        }
    }
    fn body(&mut self, b: &mut FuncBuilder, depth: usize, len: usize) {
        for _ in 0..len {
            match self.rng.below(if depth < 3 { 9 } else { 5 }) {
                0..=3 => {
                    let dst = self.pool[self.rng.below(self.pool.len())];
                    let kind = [BinKind::Add, BinKind::Sub, BinKind::Xor, BinKind::Mul][self.rng.below(4)];
                    let (x, y) = (self.operand(), self.operand());
                    b.set(dst, bin(kind, I32, x, y));
                }
                4 => {
                    if let Some(&label) = self.labels.last() {
                        let cond = self.operand();
                        b.emit(Stmt::BrIf { cond, label });
                    }
                }
                5 => {
                    let cond = self.operand();
                    let (mut r1, mut r2) = (Rng(self.rng.next() | 1), Rng(self.rng.next() | 1));
                    let pool = self.pool.clone();
                    let labels = self.labels.clone();
                    let n = 1 + self.rng.below(3);
                    b.if_else(
                        cond,
                        |b| {
                            Gen {
                                rng: &mut r1,
                                pool: pool.clone(),
                                labels: labels.clone(),
                            }
                            .body(b, depth + 1, n)
                        },
                        |b| {
                            Gen {
                                rng: &mut r2,
                                pool: pool.clone(),
                                labels: labels.clone(),
                            }
                            .body(b, depth + 1, n)
                        },
                    );
                }
                6 => {
                    let mut r = Rng(self.rng.next() | 1);
                    let (pool, mut labels) = (self.pool.clone(), self.labels.clone());
                    let n = 1 + self.rng.below(4);
                    b.block(|b, out| {
                        labels.push(out);
                        Gen {
                            rng: &mut r,
                            pool,
                            labels,
                        }
                        .body(b, depth + 1, n);
                    });
                }
                _ => {
                    // A loop that runs a fresh counter down from 1 to 3 passes; the counter is not
                    // in the pool, so nothing else touches it.
                    let counter = b.let_(I32, Op::Move(k(1 + self.rng.below(3) as i32)));
                    let mut r = Rng(self.rng.next() | 1);
                    let (pool, labels) = (self.pool.clone(), self.labels.clone());
                    let n = 1 + self.rng.below(4);
                    lp(b, |b, top| {
                        // The loop label is not offered to `BrIf` (a block label is the only exit).
                        Gen {
                            rng: &mut r,
                            pool,
                            labels,
                        }
                        .body(b, depth + 1, n);
                        b.set(counter, add(counter, k(-1)));
                        b.emit(Stmt::BrIf {
                            cond: counter.into(),
                            label: top,
                        });
                    });
                }
            }
        }
    }
}

fn random_function(seed: u64) -> Func {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut b = FuncBuilder::new("f", &[I32, I32], &[I32, I32, I32], true);
    let mut pool = vec![b.param(0), b.param(1)];
    for _ in 0..(3 + rng.below(8)) {
        pool.push(b.local(I32));
    }
    let len = 4 + rng.below(12);
    Gen {
        rng: &mut rng,
        pool: pool.clone(),
        labels: Vec::new(),
    }
    .body(&mut b, 0, len);
    let r = [
        pool[rng.below(pool.len())],
        pool[rng.below(pool.len())],
        pool[rng.below(pool.len())],
    ];
    ret(&mut b, &r);
    b.finish()
}

#[test]
fn random_functions_agree_before_and_after_and_most_shrink() {
    let calls: Vec<Vec<Const>> = [(0, 0), (1, 0), (0, 1), (2, 5), (-3, 7)]
        .iter()
        .map(|(a, b)| ints(&[*a, *b]))
        .collect();
    let (mut before, mut after) = (0, 0);
    for seed in 1..=1500 {
        let (x, y) = check(random_function(seed), &calls);
        before += x;
        after += y;
    }
    assert!(
        after * 10 < before * 9,
        "locals {before} -> {after}: the pass should remove a tenth at least"
    );
}
