//! `out <port> = <path>` fields (`[port.out-path]`, `[settle.out-path]`): a record's stored slot
//! must equal its path's value after every make, every write through any kind of place, and
//! `with`, so a record that is shown, compared, hashed or returned agrees with bench-eval.
//! Every program runs through both engines under the default budget and each budget cut to
//! `0..=3`, and the runs agree exactly (leaf 7mVr6y).

use crate::run_common;

use bench_rt::Budget;
use run_common::*;

const DECLS: &str = "record Osc { level: f64 }
record St { osc: Osc, n: int, out gain = osc.level }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> St { return St(osc: Osc(level: 0.5), n: 0) }
}
";

/// Both engines agree on `DECLS` + `body` under many budgets; gives the IR's account.
fn same(body: &str) -> String {
    let src = format!("{DECLS}{body}");
    let c = checked(&src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("does not lower: {e}\n{src}"));
    let mut budgets = vec![Budget::default()];
    for n in 0..=3 {
        budgets.push(Budget {
            steps: n,
            ..Budget::default()
        });
        budgets.push(Budget {
            depth: n as u32,
            ..Budget::default()
        });
        budgets.push(Budget {
            cells: n,
            ..Budget::default()
        });
    }
    for b in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        assert!(
            agree(&t, &i),
            "under {b:?}\n  tree {}\n  ir   {}\n{src}",
            account(&t),
            account(&i)
        );
    }
    account(&ir(&c, &p, "main", Vec::new(), Budget::default()))
}

#[test]
fn a_made_record_has_its_slot_filled() {
    let r = same("fn main() -> St { return St(osc: Osc(level: 2.5), n: 1) }");
    assert!(r.starts_with("value {{2.5}, 1, 2.5}"), "{r}");
}

#[test]
fn a_write_through_a_field_refreshes() {
    let r = same("fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0\nreturn a }");
    assert!(r.starts_with("value {{3}, 0, 3}"), "{r}");
    same("fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc = Osc(level: 4.0)\nreturn a }");
    same("fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level += 2.0\nreturn a }");
}

#[test]
fn a_write_of_the_whole_local_refreshes() {
    same("fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)\na = St(osc: Osc(level: 8.0), n: 2)\nreturn a }");
}

#[test]
fn a_write_through_a_list_item_refreshes() {
    let r = same(
        "fn main() -> [St] { var l = [St(osc: Osc(level: 1.0), n: 0), St(osc: Osc(level: 2.0), n: 1)]
l[1].osc.level = 7.0
l[0].osc = Osc(level: 6.0)
return l }",
    );
    assert!(r.starts_with("value [{{6}, 0, 6}, {{7}, 1, 7}]"), "{r}");
}

#[test]
fn a_write_through_a_map_entry_refreshes() {
    same(
        "fn main() -> [int: St] { var m: [int: St] = [1: St(osc: Osc(level: 1.0), n: 0)]
m[1, default: St(osc: Osc(level: 0.0), n: 0)].osc.level = 5.0
m[2, default: St(osc: Osc(level: 3.0), n: 0)].osc.level += 1.0
return m }",
    );
}

#[test]
fn a_write_through_a_tuple_item_refreshes() {
    same(
        "fn main() -> (int, St) { var t = (1, St(osc: Osc(level: 1.0), n: 0))
t.1.osc.level = 9.0
return t }",
    );
}

#[test]
fn a_write_through_an_optional_refreshes() {
    same(
        "fn main() -> St? { var o: St? = St(osc: Osc(level: 1.0), n: 0)
if o != none { o.osc.level = 4.0 }
return o }",
    );
}

#[test]
fn an_inout_argument_refreshes() {
    same(
        "fn bump(o: inout Osc) { o.level += 1.0 }
fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)
bump(&a.osc)
return a }",
    );
    same(
        "fn bump(o: inout St) { o.osc.level += 1.0 }
fn main() -> [St] { var l = [St(osc: Osc(level: 1.0), n: 0)]
bump(&l[0])
return l }",
    );
}

#[test]
fn a_failing_call_with_an_inout_argument_refreshes() {
    let r = same(
        "fn bump(o: inout Osc) -> int fails {
  o.level += 1.0
  if o.level > 2.0 { fail(\"big\") }
  return 1
}
fn main() -> St {
  var a = St(osc: Osc(level: 1.0), n: 0)
  a.n = match bump(&a.osc) {
    .ok(v) => v
    .failed(e) => 100
  }
  a.n += match bump(&a.osc) {
    .ok(v) => v
    .failed(e) => 200
  }
  return a
}",
    );
    assert!(r.starts_with("value {{3}, 201, 3}"), "{r}");
}

#[test]
fn with_refreshes() {
    let r = same(
        "fn main() -> [St] { let a = St(osc: Osc(level: 1.0), n: 0)
let b = a.with(osc: Osc(level: 9.0))
let c = a.with(n: 5)
return [a, b, c] }",
    );
    assert!(r.starts_with("value [{{1}, 0, 1}, {{9}, 0, 9}, {{1}, 5, 1}]"), "{r}");
}

#[test]
fn a_derived_field_reads_as_its_path() {
    same("fn main() -> f64 { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0\nreturn a.gain + a.osc.level }");
}

#[test]
fn shown_compared_and_hashed_agree() {
    same("fn main() -> String { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0\nreturn \"{a.gain}\" }");
    same(
        "fn main() -> bool { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0\nlet b = St(osc: Osc(level: 3.0), n: 0)\nreturn a == b }",
    );
    same(
        "fn main() -> int { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0\nlet m: [St: int] = [a: 1]\nreturn m[St(osc: Osc(level: 3.0), n: 0)] ?? 0 }",
    );
}

#[test]
fn a_derived_field_made_with_calls_keeps_the_order() {
    same(
        "fn tick(c: inout int) -> int { c += 1\nreturn c }
fn main() -> int { var c = 0
let a = St(n: tick(&c), osc: Osc(level: f64(tick(&c))))
return a.n * 10 + int(a.gain) + c * 100 }",
    );
}

#[test]
fn a_changing_call_through_the_state_refreshes() {
    // The path ends at a list: a `push` through the state changes what the slot must hold.
    let src = "record Q { items: [int], n: int, out all = items }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> Q { return Q(items: [1], n: 0) }
}
fn main() -> [Q] {
  var q = Q(items: [1], n: 0)
  q.items.push(2)
  var l = [q]
  l[0].items.push(3)
  l[0].items.removeFirst()
  return l
}";
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    let cut = [
        Budget::default(),
        Budget {
            cells: 2,
            ..Budget::default()
        },
        Budget {
            steps: 1,
            ..Budget::default()
        },
    ];
    for b in cut {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        assert!(agree(&t, &i), "tree {}\nir   {}", account(&t), account(&i));
    }
    let r = account(&ir(&c, &p, "main", Vec::new(), Budget::default()));
    assert!(r.starts_with("value [{[2, 3], 0, [2, 3]}]"), "{r}");
}
