//! unique-loops: a loop that cannot share a list it writes tests the list once, at its entry, and
//! never inside. The counts are of `unique` statements *run* (each is a count load, a compare and a
//! copy arm once inline-rc expands it; the hoisted one included), counted through an import before
//! each one, after every default pass but inline-rc. Every
//! program is also held to bench-eval after the lowering and after each default pass, at its budget
//! and with each of steps, depth and cells cut one short, with no block live after the result: a
//! list shared before the loop, on a later pass, through a call or a record field, a loop that runs
//! zero times, a trap inside the loop.

use crate::lir_common::*;
use crate::run_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// FM's one voice (scripts/interp-speed/fm.bench), without its `bench 1` line.
const FM: &str = include_str!("../../../../scripts/interp-speed/fm.bench");

fn fm(seconds: &str) -> String {
    let body = FM.strip_prefix("bench 1\n").expect("fm.bench starts with its version");
    format!("{body}\nfn main() -> Out {{ return voice(220.0, {seconds}, 44100.0) }}")
}

struct Counter(u64);

impl bench_lir::interp::Imports for Counter {
    fn call(&mut self, import: &bench_lir::Import, args: &[bench_lir::Const]) -> Result<Vec<bench_lir::Const>, String> {
        use bench_lir::Const;
        match (import.name.as_str(), args) {
            ("unique_ran", []) => {
                self.0 += 1;
                Ok(vec![])
            }
            ("sin", [Const::F64(x)]) => Ok(vec![Const::F64(x.sin())]),
            ("exp", [Const::F64(x)]) => Ok(vec![Const::F64(x.exp())]),
            _ => Err(format!("no import {}", import.name)),
        }
    }
}

/// How many `unique` statements of the program's own functions `main` runs, after the default
/// pipeline less inline-rc (which expands them).
fn uniques_run(src: &str) -> u64 {
    use bench_lir::{Callee, Const, Import, Machine, Stmt};
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let pipeline: Vec<_> = bench_lir::pass::default_pipeline()
        .into_iter()
        .filter(|p| p.name != bench_lir::pass::INLINE_RC.name)
        .collect();
    let mut lir = bench_lir::lower::lower_with(&p, &["main"], bench_lir::region::DATA_BASE, &pipeline)
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let counter = lir.add_import(Import {
        module: "env".into(),
        name: "unique_ran".into(),
        params: vec![],
        results: vec![],
        status: false,
    });
    for f in lir.funcs.iter_mut().filter(|f| !f.name.starts_with("rt_")) {
        for b in &mut f.blocks {
            let old = std::mem::take(b);
            for s in old {
                if matches!(s, Stmt::Unique { .. }) {
                    b.push(Stmt::Call {
                        dsts: vec![],
                        callee: Callee::Import(counter),
                        args: vec![],
                    });
                }
                b.push(s);
            }
        }
    }
    let mut m = Machine::new(&lir);
    m.begin(B);
    let base = m.region_mut().chunk(256).unwrap();
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").unwrap();
    let mut host = Counter(0);
    let r = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(base as i32 + 64)],
        &mut host,
    );
    assert!(r.is_ok(), "{src}: {r:?}");
    host.0
}

fn agrees(src: &str) {
    if let Err(e) = parity_passes(src, B, &bench_lir::pass::default_pipeline()) {
        panic!("{src}\n  after {}: {}", e.pass, e.detail);
    }
}

/// Both: the count is `want`, and the program agrees with bench-eval after every pass.
fn runs(src: &str, want: u64) {
    agrees(src);
    assert_eq!(uniques_run(src), want, "{src}");
}

// ---- the tests go: a list nothing in the loop shares ----

#[test]
fn a_list_held_once_is_not_tested_inside_its_loop() {
    // 300 passes of two writes: 600 tests before, one at the entry now.
    runs(
        "fn main() -> [f64] { var xs = [0.0, 0.0, 0.0]\nvar i = 0\nwhile i < 300 { xs[i % 3] += 1.0\nxs[0] -= 0.5\ni += 1 }\nreturn xs }",
        1,
    );
}

#[test]
fn a_constant_list_is_copied_at_the_entry_then_not_tested() {
    // A top-level constant is immortal (count 0): the entry's test copies it; no pass tests.
    runs(
        "let BASE: [f64] = [0.0, 0.0, 0.0]\nfn main() -> ([f64], [f64]) { var xs = BASE\nvar i = 0\nwhile i < 300 { xs[i % 3] += 1.0\nxs[0] -= 0.5\ni += 1 }\nreturn (xs, BASE) }",
        1,
    );
}

#[test]
fn a_list_built_unique_is_tested_once() {
    // Two pushes before the loop, then one test at its entry.
    runs(
        "fn main() -> [f64] { var xs: [f64] = []\nxs.push(1.0)\nxs.push(2.0)\nfor i in 0 ..< 200 { xs[i % 2] += 1.0 }\nreturn xs }",
        2 + 1,
    );
}

#[test]
fn fm_tests_no_list_in_its_operator_loop() {
    // 441 samples. Left: one test per `samples.push` (441), the 16 of the setup loop's pushes,
    // which grow their lists, and one per operator list at the sample loop's entry (3). Before:
    // also 5 per operator step (20 a sample) and 4 at the release.
    let src = fm("0.01");
    assert_eq!(uniques_run(&src), 441 + 16 + 3, "fm");
}

/// The locals of `name`'s LIR function after `pipeline` (the frame the depth budget divides).
fn frame(src: &str, name: &str, pipeline: &[bench_lir::pass::Pass]) -> usize {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let lir = bench_lir::lower::lower_with(&p, &["main"], bench_lir::region::DATA_BASE, pipeline)
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let prefix = format!("{name}#");
    lir.funcs
        .iter()
        .find(|f| f.name.starts_with(&prefix))
        .expect("the function")
        .locals
        .len()
}

#[test]
fn the_frame_grows_by_two_locals_at_most() {
    // The depth budget divides by the widest frame. A versioned loop (a second copy sharing the
    // first's locals) took voice from 29 locals to 170; hoisting adds two short-lived ones a list,
    // which reuse-locals packs.
    let without: Vec<_> = bench_lir::pass::default_pipeline()
        .into_iter()
        .filter(|p| p.name != bench_lir::pass::UNIQUE_LOOPS.name)
        .collect();
    let src = fm("0.01");
    let (now, before) = (
        frame(&src, "voice", &bench_lir::pass::default_pipeline()),
        frame(&src, "voice", &without),
    );
    assert!(now <= before + 2, "voice: {now} locals, {before} without unique-loops");
}

#[test]
fn fm_agrees_after_every_pass() {
    agrees(&fm("0.002"));
}

#[test]
fn an_inout_list_is_not_tested_inside_its_loop() {
    // Two pushes, then one test per call of `bump` (the one that runs zero passes too).
    runs(
        "fn bump(xs: inout [f64], n: int) { var i = 0\nwhile i < n { xs[i % xs.count] += 1.0\ni += 1 } }\nfn main() -> [f64] { var xs: [f64] = []\nxs.push(0.0)\nxs.push(0.0)\nbump(&xs, 50)\nbump(&xs, 0)\nbump(&xs, 7)\nreturn xs }",
        2 + 3,
    );
}

#[test]
fn a_push_keeps_its_own_test_and_the_other_list_loses_its() {
    // ys grows (its pointer comes back from the grow call), so its push keeps its test: 100; xs's
    // push before the loop 1, and xs's test at the entry 1. Before: also xs's 100.
    runs(
        "fn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(0.0)\nvar ys: [f64] = []\nfor i in 0 ..< 100 { xs[0] += 1.0\nys.push(xs[0]) }\nreturn (xs, ys) }",
        1 + 1 + 100,
    );
}

#[test]
fn an_inner_loop_is_tested_at_its_entry_when_its_outer_loop_shares_the_list() {
    // A cellular automaton: each generation keeps the old grid, so the outer loop shares the grid;
    // the inner loop copies it at its entry (one test a generation), then runs without.
    runs(
        "fn main() -> [int] { var grid = [0, 1, 0, 1, 1, 0, 0, 1]\nfor g in 0 ..< 10 { let old = grid\nfor i in 0 ..< 8 { grid[i] = old[(i + 1) % 8] + old[(i + 7) % 8] + g } }\nreturn grid }",
        10,
    );
}

#[test]
fn a_list_of_strings_written_in_a_loop_agrees() {
    // Counted items: each write stores a new string and drops the old one, which is no count of
    // the list.
    runs(
        "fn main() -> [String] { var xs = [\"a\" + \"b\", \"c\"]\nfor i in 0 ..< 20 { xs[i % 2] = \"n{i}\" }\nreturn xs }",
        1,
    );
}

// ---- the tests stay where the loop shares the list ----

#[test]
fn a_list_shared_before_the_loop_is_copied_at_its_entry() {
    // The alias holds a count at the loop's entry: the entry's test copies (bench-eval copies at
    // the first write; a copy counts no cells, so the counts agree).
    runs(
        "fn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(1.0)\nxs.push(2.0)\nlet snap = xs\nvar i = 0\nwhile i < 40 { xs[i % 2] += 1.0\ni += 1 }\nreturn (xs, snap) }",
        2 + 1,
    );
}

#[test]
fn a_list_shared_on_a_later_pass_copies_there() {
    // `snap = xs` on pass 1 shares the list inside the loop: every write keeps its test, and the
    // write after the share copies.
    runs(
        "fn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(1.0)\nvar snap: [f64] = []\nvar i = 0\nwhile i < 5 { if i == 1 { snap = xs }\nxs[0] += 1.0\ni += 1 }\nreturn (xs, snap) }",
        1 + 5,
    );
}

#[test]
fn a_list_passed_to_a_call_in_the_loop_agrees() {
    for src in [
        // The callee keeps what it is given: the list is shared on each pass.
        "fn keep(l: [f64]) -> [f64] { return l }\nfn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(1.0)\nvar last: [f64] = []\nfor i in 0 ..< 6 { last = keep(xs)\nxs[0] += 1.0 }\nreturn (xs, last) }",
        // The callee only reads it (borrowed).
        "fn total(l: [f64]) -> f64 { var t = 0.0\nfor x in l { t += x }\nreturn t }\nfn main() -> [f64] { var xs: [f64] = []\nxs.push(1.0)\nxs.push(2.0)\nfor i in 0 ..< 6 { xs[i % 2] += total(xs) }\nreturn xs }",
        // The callee keeps it in a record it returns.
        "record W { l: [f64] }\nfn wrap(l: [f64]) -> W { return W(l: l) }\nfn main() -> ([f64], [W]) { var xs: [f64] = []\nxs.push(1.0)\nvar ws: [W] = []\nfor i in 0 ..< 4 { ws.push(wrap(xs))\nxs[0] += 1.0 }\nreturn (xs, ws) }",
    ] {
        agrees(src);
    }
}

#[test]
fn a_list_in_a_record_field_copied_agrees() {
    for src in [
        // Copied before the loop.
        "record R { items: [f64] }\nfn main() -> (R, R) { var r = R(items: [1.0, 2.0])\nlet c = r\nfor i in 0 ..< 9 { r.items[i % 2] += 1.0 }\nreturn (r, c) }",
        // Copied inside the loop, on its third pass.
        "record R { items: [f64] }\nfn main() -> (R, R) { var r = R(items: [1.0, 2.0])\nr.items[0] = 5.0\nvar c = R(items: [])\nfor i in 0 ..< 9 { if i == 2 { c = r }\nr.items[i % 2] += 1.0 }\nreturn (r, c) }",
        // The list stored into another record each pass.
        "record R { items: [f64] }\nfn main() -> ([f64], [R]) { var xs: [f64] = []\nxs.push(1.0)\nvar rs: [R] = []\nfor i in 0 ..< 4 { rs.push(R(items: xs))\nxs[0] += 1.0 }\nreturn (xs, rs) }",
    ] {
        agrees(src);
    }
}

#[test]
fn a_list_reassigned_in_the_loop_keeps_its_tests() {
    // On pass 2 xs becomes a second name for ys's list, so the next write must copy.
    runs(
        "fn main() -> ([f64], [f64]) { var ys: [f64] = []\nys.push(9.0)\nvar xs: [f64] = []\nxs.push(1.0)\nfor i in 0 ..< 5 { if i == 2 { xs = ys }\nxs[0] += 1.0 }\nreturn (xs, ys) }",
        2 + 5,
    );
}

#[test]
fn two_names_for_one_list_are_each_tested_once() {
    // b shares a's list at the loop's entry: a's entry test copies, b's then finds its count 1
    // (2 pushes before).
    runs(
        "fn main() -> ([f64], [f64]) { var a: [f64] = []\na.push(1.0)\na.push(2.0)\nvar b = a\nfor i in 0 ..< 30 { a[0] += 1.0\nb[1] += 1.0 }\nreturn (a, b) }",
        2 + 2,
    );
}

#[test]
fn a_for_over_the_list_it_writes_agrees() {
    agrees(
        "fn main() -> [f64] { var xs: [f64] = []\nxs.push(1.0)\nxs.push(2.0)\nfor v in xs { xs[0] += v\nxs[1] = v }\nreturn xs }",
    );
}

// ---- each sharing rule on a hand-built loop ----

/// `f(x, y)` whose loop makes `x` unique and writes it back (`q = Unique(x); x = q`), then runs
/// `extra`; after the pass, the `Unique`s left inside the loop. (Never run: the loop has no exit.)
fn uniques_left_in_loop(
    extra: impl FnOnce(&mut bench_lir::FuncBuilder, bench_lir::LocalId, bench_lir::LocalId),
) -> usize {
    use bench_lir::{FuncBuilder, HeapId, Op, ScalarTy, Stmt};
    let mut b = FuncBuilder::new("f", &[ScalarTy::I32, ScalarTy::I32], &[], false);
    let (x, y) = (b.param(0), b.param(1));
    b.loop_(|b, _| {
        let q = b.local(ScalarTy::I32);
        b.emit(Stmt::Unique {
            dst: q,
            value: x.into(),
            heap: HeapId(0),
        });
        b.set(x, Op::Move(q.into()));
        extra(b, x, y);
    });
    let mut f = b.finish();
    bench_lir::unique_loops::unique_func_loops(&mut f);
    let mut loops: Vec<_> = f
        .blocks
        .iter()
        .flatten()
        .filter_map(|s| match s {
            Stmt::Loop { body, .. } => Some(*body),
            _ => None,
        })
        .collect();
    let mut n = 0;
    while let Some(l) = loops.pop() {
        for s in &f.blocks[l.0 as usize] {
            match s {
                Stmt::Unique { .. } => n += 1,
                Stmt::Block { body, .. } | Stmt::Loop { body, .. } => loops.push(*body),
                Stmt::If { then, els, .. } => loops.extend(std::iter::once(*then).chain(*els)),
                _ => {}
            }
        }
    }
    n
}

#[test]
fn each_way_a_loop_can_share_its_list_keeps_the_test() {
    use bench_lir::{Callee, FuncId, HeapId, Mem, Op, Operand, ScalarTy, Stmt};
    // Nothing shares: the test leaves the loop.
    assert_eq!(uniques_left_in_loop(|_, _, _| {}), 0);
    // An item read and kept is a child's count, not the list's (a load gives no list pointer).
    assert_eq!(
        uniques_left_in_loop(|b, x, _| {
            let item = b.let_(
                ScalarTy::I32,
                Op::Load {
                    mem: Mem::I32,
                    addr: x.into(),
                    offset: 16,
                },
            );
            b.emit(Stmt::Dup(item.into()));
        }),
        0
    );
    type Extra = fn(&mut bench_lir::FuncBuilder, bench_lir::LocalId, bench_lir::LocalId);
    let shares: [(&str, Extra); 8] = [
        ("x = y, nothing dropped", |b, x, y| b.set(x, Op::Move(y.into()))),
        ("dup", |b, x, _| b.emit(Stmt::Dup(x.into()))),
        ("dup of a copy of the pointer", |b, x, _| {
            let t = b.let_(ScalarTy::I32, Op::Move(Operand::Local(x)));
            let u = b.let_(
                ScalarTy::I32,
                Op::Bin(
                    bench_lir::BinKind::Add,
                    ScalarTy::I32,
                    t.into(),
                    Operand::Const(bench_lir::Const::I32(0)),
                ),
            );
            b.emit(Stmt::Dup(u.into()));
        }),
        ("drop", |b, x, _| {
            b.emit(Stmt::Drop {
                value: x.into(),
                heap: HeapId(0),
            })
        }),
        ("call", |b, x, _| {
            b.emit(Stmt::Call {
                dsts: vec![],
                callee: Callee::Func(FuncId(0)),
                args: vec![x.into()],
            })
        }),
        ("store", |b, x, y| {
            b.emit(Stmt::Store {
                mem: Mem::I32,
                addr: y.into(),
                offset: 0,
                value: x.into(),
            })
        }),
        ("copy", |b, x, y| {
            b.emit(Stmt::Copy {
                dst: y.into(),
                src: x.into(),
                len: Operand::Const(bench_lir::Const::I32(4)),
            })
        }),
        ("fill", |b, x, _| {
            b.emit(Stmt::Fill {
                dst: x.into(),
                byte: Operand::Const(bench_lir::Const::I32(0)),
                len: Operand::Const(bench_lir::Const::I32(4)),
            })
        }),
    ];
    for (what, extra) in shares {
        assert_eq!(uniques_left_in_loop(extra), 1, "{what}: the loop must keep its test");
    }
}

#[test]
fn more_ways_a_loop_can_share_its_list_keep_the_test() {
    // Each of these passed with the matching guard removed (rev60b's mutants): the list as the
    // second operand of an operation, as an arm of a select, a second name made by a `Unique` that
    // is not written back, and `x = q` of another list's `Unique`.
    use bench_lir::{BinKind, Const, HeapId, Op, Operand, ScalarTy, Stmt};
    type Extra = fn(&mut bench_lir::FuncBuilder, bench_lir::LocalId, bench_lir::LocalId);
    let shares: [(&str, Extra, usize); 4] = [
        (
            "dup of x + 0 read as the second operand",
            |b, x, _| {
                let u = b.let_(
                    ScalarTy::I32,
                    Op::Bin(BinKind::Add, ScalarTy::I32, Operand::Const(Const::I32(0)), x.into()),
                );
                b.emit(Stmt::Dup(u.into()));
            },
            1,
        ),
        (
            "dup of a select of x",
            |b, x, y| {
                let u = b.let_(
                    ScalarTy::I32,
                    Op::Select {
                        cond: y.into(),
                        a: Operand::Const(Const::I32(0)),
                        b: x.into(),
                    },
                );
                b.emit(Stmt::Dup(u.into()));
            },
            1,
        ),
        (
            "a second Unique of x kept and dup'd",
            |b, x, _| {
                let t = b.local(ScalarTy::I32);
                b.emit(Stmt::Unique {
                    dst: t,
                    value: x.into(),
                    heap: HeapId(0),
                });
                b.emit(Stmt::Dup(t.into()));
            },
            2,
        ),
        (
            "x = the Unique of another list",
            |b, x, y| {
                let q = b.local(ScalarTy::I32);
                b.emit(Stmt::Unique {
                    dst: q,
                    value: y.into(),
                    heap: HeapId(0),
                });
                b.set(x, Op::Move(q.into()));
            },
            1,
        ),
    ];
    for (what, extra, left) in shares {
        assert_eq!(uniques_left_in_loop(extra), left, "{what}");
    }
}

// ---- zero passes, ways out, traps and budgets ----

#[test]
fn a_loop_that_runs_zero_times_agrees() {
    // The pushes before the loop, and the entry's test.
    for (src, want) in [
        (
            "fn main() -> [f64] { var xs: [f64] = []\nxs.push(1.0)\nvar i = 0\nwhile i < 0 { xs[0] += 1.0\ni += 1 }\nreturn xs }",
            1 + 1,
        ),
        // Shared at the entry: no pass, but the entry copies; a copy counts no cells.
        (
            "fn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(1.0)\nlet s = xs\nfor i in 0 ..< 0 { xs[0] += 1.0 }\nreturn (xs, s) }",
            1 + 1,
        ),
        // An immortal constant, never written: copied at the entry.
        (
            "let BASE: [f64] = [1.0, 2.0]\nfn main() -> [f64] { var xs = BASE\nfor i in 0 ..< 0 { xs[0] += 1.0 }\nreturn xs }",
            1,
        ),
    ] {
        runs(src, want);
    }
}

#[test]
fn a_loop_that_never_writes_copies_at_its_entry_and_counts_no_more() {
    // The one difference hoisting makes: a list shared at the entry of a loop that never writes it
    // is copied (one more on the copies counter, and an allocation), where bench-eval copies
    // nothing. Steps, depth and cells agree, at every cut (`agrees`).
    let src = "fn main() -> ([f64], [f64]) { var xs: [f64] = []\nxs.push(1.0)\nlet s = xs\nfor i in 0 ..< 3 { if i > 5 { xs[0] += 1.0 } }\nreturn (xs, s) }";
    agrees(src);
    let copies = |pipeline: &[bench_lir::pass::Pass]| {
        let c = checked(src);
        let p = lowered(&c, "main").unwrap();
        let lir = bench_lir::lower::lower_with(&p, &["main"], bench_lir::region::DATA_BASE, pipeline).unwrap();
        let mut e = bench_lir::lower::LirEngine::from_lowered(&p, std::rc::Rc::new(lir)).with_checked(&c);
        let _ = bench_rt::Engine::execute(&mut e, "main", Vec::new(), B);
        e.copies()
    };
    let without: Vec<_> = bench_lir::pass::default_pipeline()
        .into_iter()
        .filter(|p| p.name != bench_lir::pass::UNIQUE_LOOPS.name)
        .collect();
    assert_eq!((copies(&without), copies(&bench_lir::pass::default_pipeline())), (0, 1));
}

#[test]
fn ways_out_of_the_loop_agree() {
    for src in [
        // break, continue, and a return from inside a nested loop.
        "fn main() -> [f64] { var xs: [f64] = []\nxs.push(0.0)\nxs.push(0.0)\nvar i = 0\nwhile true { i += 1\nif i > 50 { break }\nif i % 3 == 0 { continue }\nxs[i % 2] += 1.0 }\nreturn xs }",
        "fn f() -> [f64] { var xs: [f64] = []\nxs.push(0.0)\nfor i in 0 ..< 10 { for j in 0 ..< 10 { xs[0] += 1.0\nif i * j == 12 { return xs } } }\nreturn xs }\nfn main() -> [f64] { return f() }",
    ] {
        agrees(src);
    }
}

#[test]
fn a_trap_inside_the_loop_agrees() {
    for src in [
        // An index past the end on pass 7, after the copy is running.
        "fn main() -> [f64] { var xs: [f64] = []\nxs.push(0.0)\nxs.push(0.0)\nfor i in 0 ..< 10 { xs[i / 3] += 1.0 }\nreturn xs }",
        // An overflow in the loop.
        "fn main() -> [int] { var xs: [int] = []\nxs.push(1)\nfor i in 0 ..< 80 { xs[0] = xs[0] * 3 }\nreturn xs }",
    ] {
        agrees(src);
    }
}

#[test]
fn every_cut_budget_agrees_on_a_long_loop() {
    // The parity harness cuts steps, depth and cells one short; a deeper budget cut here too.
    let src = "fn step(x: f64) -> f64 { return x * 0.5 + 1.0 }\nfn main() -> [f64] { var xs: [f64] = []\nfor k in 0 ..< 4 { xs.push(0.0) }\nfor i in 0 ..< 120 { var k = 3\nwhile k >= 0 { xs[k] = step(xs[k])\nk -= 1 } }\nreturn xs }";
    runs(src, 4 + 1);
    for steps in [1, 10, 37, 200, 911] {
        let b = Budget { steps, ..B };
        if let Err(e) = parity_passes(src, b, &bench_lir::pass::default_pipeline()) {
            panic!("steps {steps}: after {}: {}", e.pass, e.detail);
        }
    }
}
