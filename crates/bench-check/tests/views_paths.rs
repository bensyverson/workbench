//! VIEWS.md "Targets: key paths": `Path<T>`, and what may be a target. The refusals are the
//! checker's; write-back (`[path.literal]`) is tested in bench-eval's `tests/views_paths.rs`, which
//! this crate's `tests/coverage_views.rs` reads too.

mod common;

use bench_check::*;

/// A lens: a list of record items, a once field with a range, a map of names and a param.
const LENS: &str = "name Op
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0, glass: String = \"air\" }
union Mod { route(from: Op, to: Op) }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  speed: Param<f64>,
  steps: Param<int>?,
  surface: [Surface],
  op: [Op: f64],
  mod: [Mod],
  pair: (f64, f64) = (0.0, 0.0),
}
fn show(t: Path<f64>) -> String { return \"{t}\" }
fn showInt(t: Path<int>) -> String { return \"{t}\" }
fn showText(t: Path<String>) -> String { return \"{t}\" }
";

fn with(body: &str) -> String {
    format!("{LENS}{body}")
}

// ---- [path.target] a target is a key path, typed from the read, in a place typed `Path<T>` ----
ok!(
    path_target_ok,
    "path.target",
    &with("fn f(p: Lens) -> String { return show(p.gap) }")
);
ok!(
    path_target_int_ok,
    "path.target",
    &with("fn f(p: Lens) -> String { return showInt(p.count) }")
);
ok!(
    path_target_ranged_ok,
    "path.target",
    &with("fn f(p: Lens) -> String { let t: Path<f64 in 0...5> = p.gap\n return \"{t}\" }")
);
bad!(
    path_target_type_bad,
    "path.target",
    codes::MISMATCH,
    &with("fn f(p: Lens) -> String { return showInt(p.gap) }"),
    "Path<"
);
bad!(
    path_target_not_a_read_bad,
    "path.target",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { return show(2.0) }")
);
bad!(
    path_target_range_wider_bad,
    "path.target",
    codes::MISMATCH,
    &with("fn f(p: Lens) -> String { let t: Path<f64 in 0...1> = p.gap\n return \"{t}\" }")
);
ok!(
    path_target_text_ok,
    "path.target",
    &with("fn f(p: Lens) -> String { return showText(p.title) }")
);

// ---- [path.roots] a path starts at a builder value and goes down by fields and indexes ----
ok!(
    path_roots_ok,
    "path.roots",
    &with("fn f(p: Lens, i: int) -> String { return show(p.surface[i].radius) + show(p.surface[0].thickness) }")
);
ok!(
    path_roots_map_ok,
    "path.roots",
    &with("fn f(p: Lens, o: Op) -> String { return show(p.op[o]) }")
);
bad!(
    path_roots_arithmetic_bad,
    "path.roots",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { return show(p.gap + 1.0) }")
);
bad!(
    path_roots_call_bad,
    "path.roots",
    codes::PATH_PLACE,
    &with("fn g(x: f64) -> f64 { return x }\nfn f(p: Lens) -> String { return show(g(p.gap)) }")
);
bad!(
    path_roots_local_bad,
    "path.roots",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { let x = p.gap\n return show(x) }")
);
bad!(
    path_roots_tuple_bad,
    "path.roots",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { return show(p.pair.0) }")
);

// ---- [path.param] a param is a target through its `.value` ----
ok!(
    path_param_ok,
    "path.param",
    &with("fn f(p: Lens) -> String { return show(p.speed.value) }")
);
ok!(
    path_param_int_ok,
    "path.param",
    &with("fn f(p: Lens) -> String { return showInt(p.count) + show(p.speed.value) }")
);
bad!(
    path_param_whole_bad,
    "path.param",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { return show(p.speed) }")
);
bad!(
    path_param_through_bad,
    "path.param",
    codes::PATH_PLACE,
    &with("fn f(p: Lens) -> String { return show(p.speed.value + 1.0) }")
);

// ---- [path.each] a target for each item is the path with the item's index ----
ok!(
    path_each_ok,
    "path.each",
    &with(
        "fn f(p: Lens) -> [Path<f64>] {
  var out: [Path<f64>] = []
  for (i, s) in p.surface.indexed() { out.push(p.surface[i].radius) }
  return out
}"
    )
);
bad!(
    path_each_item_bad,
    "path.each",
    codes::PATH_PLACE,
    &with(
        "fn f(p: Lens) -> [Path<f64>] {
  var out: [Path<f64>] = []
  for (i, s) in p.surface.indexed() { out.push(s.radius) }
  return out
}"
    )
);

// ---- [path.value] a path compares, prints, goes in a list; not in the state or a top-level let ----
ok!(
    path_value_compare_ok,
    "path.value",
    &with(
        "fn f(p: Lens) -> bool { let a: Path<f64> = p.gap\n let b: Path<f64> = p.surface[0].radius\n return a == b }"
    )
);
bad!(
    path_value_in_state_bad,
    "path.value",
    codes::PATH_KEPT,
    &with(
        "record State { at: Path<f64>? }
pub language Lens {
  fn init(p: Lens) -> State { return State() }
}"
    )
);
bad!(
    path_value_top_let_bad,
    "path.value",
    codes::PATH_KEPT,
    &with("let held: [Path<f64>] = []")
);
