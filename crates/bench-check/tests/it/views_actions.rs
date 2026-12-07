//! VIEWS.md "Actions": the `action` entry of a `ui` block, its signature and its body, as the checker holds them (leaf
//! `XbeuRt`). What the page does with an action's result (the file, the edits, the lines beside the button) is wb-core's
//! and is exempt in `coverage_views.rs`.

use bench_check::*;

/// A lens with a list of surfaces and a `ui` block around the body a test gives; the kit names an action needs are imported.
const HEAD: &str = "use \"view\" { Node, View, Gives, Step, Edit, edit, el, text }
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record State { chosen: int, level: f64 }
record Work { next: int = 0, found: [f64] = [] }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  surface: [Surface],
  tune: Param<f64>,
}
pub language Lens {
  fn init(p: Lens) -> State { return State(chosen: 0, level: 0.5) }
  fn step(st: inout State, p: Lens, t: Time) { st.level = 0.5 }
  fn text(st: State, p: Lens) -> String { return p.title }
}
fn csv(p: Lens) -> String {
  var out = \"radius\\n\"
  for s in p.surface { out += \"{s.radius}\\n\" }
  return out
}
fn finish(w: Work) -> Step { return .finished(gives: .nothing(why: \"done\")) }
";

fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Lens {{\n{body}\n}}\n")
}

const ONE_CALL: &str = "  /// Export CSV
  action exportCsv(st: State, p: Lens) -> Gives {
    return .text(name: \"lens.csv\", type: \"text/csv\", text: csv(p))
  }
";

const SLICED: &str = "  /// Tidy
  action tidy(st: State, p: Lens, w: inout Work) -> Step {
    w.next += 1
    if w.next < 3 { return .more(progress: (f64(w.next) / 3.0).clamped()) }
    return .finished(gives: .edits(changes: [edit(p.surface[0].radius, 2.0)]))
  }
";

// ---- [action.decl] an entry of the `ui` block, in one call or in slices ----
ok!(action_one_call_ok, "action.decl", &ui(ONE_CALL));
ok!(action_sliced_ok, "action.decl", &ui(SLICED));
ok!(
    action_helper_returning_step_ok,
    "action.decl",
    &ui("  action later(st: State, p: Lens, w: inout Work) -> Step { return finish(w) }\n")
);
bad!(
    action_wrong_return_bad,
    "action.decl",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens) -> int { return 1 }\n"),
    "Gives"
);
bad!(
    action_step_without_work_bad,
    "action.decl",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens) -> Step { return .finished(gives: .nothing(why: \"x\")) }\n"),
    "work"
);
bad!(
    action_work_not_inout_bad,
    "action.decl",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens, w: Work) -> Step { return finish(w) }\n"),
    "inout"
);
bad!(
    action_work_field_without_default_bad,
    "action.slices",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens, w: inout Bare) -> Step { return .finished(gives: .nothing(why: \"x\")) }\n")
        .replacen("pub builder", "record Bare { n: int, ok: int = 1 }\npub builder", 1),
    "`n`"
);
ok!(
    action_work_with_nested_defaults_ok,
    "action.slices",
    &ui("  action nested(st: State, p: Lens, w: inout Outer) -> Step { return .finished(gives: .nothing(why: \"x\")) }\n")
        .replacen(
            "pub builder",
            "record Inner { k: int = 5 }\nrecord Outer { inner: Inner = Inner(), n: int? = none }\npub builder",
            1
        )
);
bad!(
    action_written_twice_bad,
    "action.decl",
    codes::UI_BLOCK,
    &ui(&format!("{ONE_CALL}{ONE_CALL}")),
    "twice"
);

// ---- [action.receives] the state and the Program, and a body that is checked ----
ok!(
    action_reads_state_and_param_ok,
    "action.receives",
    &ui(
        "  action level(st: State, p: Lens) -> Gives { return .text(name: \"a.txt\", type: \"text/plain\", text: \"{st.level} {p.tune.value}\") }\n"
    )
);
bad!(
    action_wrong_state_bad,
    "action.receives",
    codes::UI_BLOCK,
    &ui("  action nope(st: int, p: Lens) -> Gives { return .nothing(why: \"x\") }\n"),
    "state"
);
bad!(
    action_body_is_checked_bad,
    "action.receives",
    "A007",
    &ui("  action nope(st: State, p: Lens) -> Gives { return .text(name: \"a\", type: \"b\", text: 3) }\n")
);

// ---- [action.cannot-read] nothing of the run but the state, the Program and the work ----
ok!(
    action_inputs_are_the_three_ok,
    "action.cannot-read",
    &ui("  action level(st: State, p: Lens, w: inout Work) -> Step { w.next += 1\n return finish(w) }\n")
);
bad!(
    action_time_parameter_bad,
    "action.cannot-read",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens, t: Time) -> Gives { return .nothing(why: \"x\") }\n")
);

// ---- [action.gives] one of four results ----
ok!(
    action_gives_each_case_ok,
    "action.gives",
    &ui("  action nothing(st: State, p: Lens) -> Gives { return .nothing(why: \"none\") }
  action edits(st: State, p: Lens) -> Gives { return .edits(changes: []) }
  action file(st: State, p: Lens) -> Gives { return .text(name: \"a.txt\", type: \"text/plain\", text: \"x\") }
  action raw(st: State, p: Lens) -> Gives { return .bytes(name: \"a.bin\", type: \"application/octet-stream\", bytes: Bytes([1, 2])) }
")
);
bad!(
    action_gives_unknown_case_bad,
    "action.gives",
    "A033",
    &ui("  action nope(st: State, p: Lens) -> Gives { return .file(name: \"a\") }\n")
);

// ---- [action.edits] key-path writes: a path target, a value of its type ----
ok!(
    action_edits_a_path_ok,
    "action.edits",
    &ui("  action tidy(st: State, p: Lens) -> Gives {
    return .edits(changes: List(p.surface.count, (i) => edit(p.surface[i].radius, 1.0)))
  }
")
);
bad!(
    action_edit_computed_target_bad,
    "action.edits",
    codes::PATH_PLACE,
    &ui("  action nope(st: State, p: Lens) -> Gives { return .edits(changes: [edit(p.gap + 1.0, 2.0)]) }\n")
);
bad!(
    action_edit_value_out_of_range_bad,
    "action.edits",
    codes::LITERAL_RANGE,
    &ui("  action nope(st: State, p: Lens) -> Gives { return .edits(changes: [edit(p.gap, 9.0)]) }\n")
);

// ---- [action.slices] `Step` with a work record, `Gives` with none ----
ok!(action_slices_keep_work_ok, "action.slices", &ui(SLICED));
bad!(
    action_gives_with_work_bad,
    "action.slices",
    codes::UI_BLOCK,
    &ui("  action nope(st: State, p: Lens, w: inout Work) -> Gives { return .nothing(why: \"x\") }\n"),
    "work"
);
