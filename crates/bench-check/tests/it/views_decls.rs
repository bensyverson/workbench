//! VIEWS.md: the `ui` block, nodes, attributes, gestures, Controls and panels, as the checker
//! holds them (leaf `decls`). Rules the render check or wb-ui own are in `coverage_views.rs`'s
//! `EXEMPT`; run-time reads of a built UI are in bench-eval's `tests/views_decls.rs`.

use bench_check::*;

/// A lens: a Program with a list of surfaces, a frame, a language whose `step` takes two Event
/// inputs, and a `ui` block's head and tail around the body a test gives.
const HEAD: &str = "use view { Node, Box, View, Extent, Props, Size, ControlKind, DragPhase, el, text, hex, send, set, bind, play, hold, grip, drag, over, col, row, label, button, slider, space, grid, tabs, meter, table, gridRow, heading }
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record Choose { row: int in 0...15 }
record Level { value: f64 in 0...1 = 0.5 }
record Mark { on: bool, at: int }
record Keys { left: bool, right: bool }
record Note { index: int, on: bool, velocity: f64 in 0...1 }
enum Mode { fast, slow }
record Pick { value: Mode }
record State { chosen: int, level: f64 }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  count: int = 2,
  mode: Mode = .fast,
  hz: f64 in 1...12000?,
  surface: [Surface],
}
frame section: 2
frame image: unit
pub language Lens {
  fn init(p: Lens) -> State { return State(chosen: 0, level: 0.5) }
  fn step(st: inout State, p: Lens, choose: [Choose max 4], level: [Level max 4], mark: [Mark max 4], keys: [Keys max 4], pick: [Pick max 4], note: [Note max 8]) {
    for c in choose { st.chosen = c.row }
  }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

/// A whole file: the kit's head, the Program's language and a `ui` block holding `body`.
fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Lens {{\n{body}\n}}\n")
}

/// The same, with declarations `pre` between the language and the block.
fn ui_after(pre: &str, body: &str) -> String {
    format!("{HEAD}{pre}\npub ui Lens {{\n{body}\n}}\n")
}

const VIEW: &str = "  fn rows(st: State, p: Lens, v: View) -> Node { return text(\"x\") }\n";

// ---- [ui.block] one `pub ui <B>` beside the language, entries only ----
ok!(ui_block_ok, "ui.block", &ui(VIEW));
bad!(
    ui_block_not_pub_bad,
    "ui.block",
    codes::UI_BLOCK,
    &format!("{HEAD}ui Lens {{\n{VIEW}}}\n"),
    "pub"
);
bad!(
    ui_block_unknown_entry_bad,
    "ui.block",
    codes::UI_BLOCK,
    &ui("  grip handle = .length(to: p.gap)\n"),
    "preview"
);
bad!(
    ui_block_two_bad,
    "ui.block",
    codes::UI_BLOCK,
    &format!("{HEAD}pub ui Lens {{\n{VIEW}}}\npub ui Lens {{\n}}\n"),
    "at most one"
);
bad!(
    ui_block_no_language_bad,
    "ui.block",
    codes::UI_BLOCK,
    &format!("{HEAD}pub builder Other {{ a: int }}\npub ui Other {{\n}}\n"),
    "language"
);

/// A view `rows` whose body returns `expr`.
fn view(expr: &str) -> String {
    ui(&format!(
        "  fn rows(st: State, p: Lens, v: View) -> Node {{ return {expr} }}\n"
    ))
}

/// A panel `board` whose body returns `expr`.
fn panel(expr: &str) -> String {
    ui(&format!(
        "  fn board(st: State, p: Lens, v: View) -> Box {{ return {expr} }}\n"
    ))
}

const CHOOSE: &str = "  control choose = .record\n";
const LEVEL: &str = "  control level = .number(step: 0.1)\n";
const MARK: &str = "  control mark = .record\n";

/// A view whose one element has the attributes `expr`, with three Controls declared.
fn attrs(expr: &str) -> String {
    ui(&format!(
        "{CHOOSE}{LEVEL}{MARK}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.svg, {expr}, []) }}\n"
    ))
}

/// A view whose one element has the gesture `expr` as its `on:`.
fn with_controls(expr: &str) -> String {
    attrs(&format!(".(on: {expr})"))
}

const FRAMED: &str = "  fn sec(st: State, p: Lens, v: View) -> Node @ section { return el(.svg, .(), []) }\n  frame section(st: State, p: Lens) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(1.0, 1.0)) }\n";

// ---- [frame.decl] a frame entry records the unit its declaration names ----
#[test]
fn ui_frame_entry_records_its_unit() {
    let framed = |unit: &str| {
        let c = crate::common::accepts(&ui_after(
            &format!("frame floor: 2{unit}"),
            &FRAMED.replace("section", "floor"),
        ));
        let ui = &c.uis[0];
        ui.entries.iter().find(|e| e.kind == UiEntryKind::Frame).unwrap().unit
    };
    assert!(framed(" in image").is_some());
    assert!(framed("").is_none());
}

// ---- [ui.view] a function of the state, the Program and the kit's View, returning Node ----
ok!(ui_view_framed_ok, "ui.view", &ui(FRAMED));
bad!(
    ui_view_returns_text_bad,
    "ui.view",
    codes::UI_BLOCK,
    &ui("  fn rows(st: State, p: Lens, v: View) -> String { return \"x\" }\n"),
    "Node"
);
bad!(
    ui_view_params_bad,
    "ui.view",
    codes::UI_BLOCK,
    &ui("  fn rows(st: State, p: Lens) -> Node { return text(\"x\") }\n"),
    "three"
);
bad!(
    ui_view_wrong_state_bad,
    "ui.view",
    codes::UI_BLOCK,
    &ui("  fn rows(st: int, p: Lens, v: View) -> Node { return text(\"x\") }\n"),
    "State"
);

// ---- [ui.panel] a function returning Box, with no frame ----
ok!(ui_panel_ok, "ui.panel", &panel("col(.(), [label(\"x\", .())])"));
bad!(
    ui_panel_frame_bad,
    "ui.panel",
    codes::UI_BLOCK,
    &ui("  fn board(st: State, p: Lens, v: View) -> Box @ section { return col(.(), []) }\n"),
    "no frame"
);

// ---- [ui.frame] a frame entry for each frame a view draws in ----
ok!(ui_frame_ok, "ui.frame", &ui(FRAMED));
bad!(
    ui_frame_missing_bad,
    "ui.frame",
    codes::UI_BLOCK,
    &ui("  fn sec(st: State, p: Lens, v: View) -> Node @ section { return el(.svg, .(), []) }\n"),
    "frame section"
);
bad!(
    ui_frame_unit_bad,
    "ui.frame",
    codes::UI_BLOCK,
    &ui("  frame image(st: State, p: Lens) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(1.0, 1.0)) }\n"),
    "unit"
);

// ---- [ui.functions] run-time code: `site` and `reads` are build-time ----
ok!(
    ui_functions_helper_ok,
    "ui.functions",
    &ui_after(
        "fn word(p: Lens) -> String { return p.title }",
        "  fn rows(st: State, p: Lens, v: View) -> Node { return text(word(p)) }\n"
    )
);
bad!(
    ui_functions_site_bad,
    "ui.functions",
    codes::BUILD_ONLY,
    &view("text(\"{site(p.gap)}\")")
);

// ---- [ui.names] a Control is a name of the package, typed by its record ----
ok!(ui_names_ok, "ui.names", &with_controls("send(choose, Choose(row: 1))"));
bad!(
    ui_names_typo_bad,
    "ui.names",
    codes::UNKNOWN_NAME,
    &with_controls("send(choos, Choose(row: 1))"),
    "choose"
);

// ---- [ui.preview] a sample the view is laid out on ----
ok!(
    ui_preview_ok,
    "ui.preview",
    &ui("  preview wide() -> (State, Lens) { return (State(chosen: 0, level: 0.5), Lens().title(\"a\")) }\n")
);
bad!(
    ui_preview_size_bad,
    "ui.preview",
    codes::UI_BLOCK,
    &ui("  preview wide(640, 480) -> (State, Lens) { return (State(chosen: 0, level: 0.5), Lens().title(\"a\")) }\n"),
    "no size"
);
bad!(
    ui_preview_one_arg_bad,
    "ui.preview",
    codes::UI_BLOCK,
    &ui("  preview wide(640) -> (State, Lens) { return (State(chosen: 0, level: 0.5), Lens().title(\"a\")) }\n"),
    "no size"
);

// ---- [render.receives] the state, the Program and View ----
ok!(
    render_receives_ok,
    "render.receives",
    &ui(
        "  fn rows(st: State, p: Lens, v: View) -> Node { return text(\"{v.time} {v.live} {st.chosen} {p.title}\") }\n"
    )
);
bad!(
    render_receives_no_grips_bad,
    "render.receives",
    codes::NO_MEMBER,
    &ui("  fn rows(st: State, p: Lens, v: View) -> Node { return text(\"{v.grips}\") }\n"),
    "grips"
);

// ---- [node.surface] a view returns a Node: an element or text ----
ok!(node_surface_ok, "node.surface", &view("el(.div, .(), [text(\"a\")])"));
bad!(node_surface_text_bad, "node.surface", codes::MISMATCH, &view("\"a\""));

// ---- [node.el] a tag, a record of attributes and a list of children ----
ok!(
    node_el_ok,
    "node.el",
    &view("el(.svg, .(width: 10.0), [el(.g, .(), [])])")
);
bad!(
    node_el_child_bad,
    "node.el",
    codes::MISMATCH,
    &view("el(.div, .(), [\"a\"])")
);

// ---- [node.text] text is a String, shown as it is ----
ok!(node_text_ok, "node.text", &view("text(\"<b>&\")"));
bad!(node_text_number_bad, "node.text", codes::MISMATCH, &view("text(3)"));

// ---- [node.tags] a closed enum ----
ok!(node_tags_ok, "node.tags", &view("el(.foreignObject, .(), [])"));
bad!(
    node_tags_script_bad,
    "node.tags",
    codes::NO_MEMBER,
    &view("el(.script, .(), [])"),
    "svg"
);

// ---- [attr.typed] an attribute's value is typed where the core reads it ----
ok!(
    attr_typed_ok,
    "attr.typed",
    &view("el(.circle, .(cx: 1.0, r: 2.0, fill: hex(0xff0000), style: \"x\"), [])")
);
bad!(
    attr_typed_number_bad,
    "attr.typed",
    codes::MISMATCH,
    &view("el(.circle, .(cx: \"1\"), [])")
);

// ---- [attr.table] closed: an unknown name is no field ----
ok!(
    attr_table_ok,
    "attr.table",
    &view("el(.rect, .(strokeWidth: 1.0, fontSize: 9.0, class: \"a\"), [])")
);
bad!(
    attr_table_unknown_bad,
    "attr.table",
    codes::LABEL,
    &view("el(.circle, .(radius: 1.0), [])"),
    "r"
);

// ---- [attr.color] a Color ----
ok!(
    attr_color_ok,
    "attr.color",
    &view(
        "el(.rect, .(fill: .rgb(r: 1.0, g: 0.0, b: 0.0), stroke: .ink(of: .dim), color: .noPaint, background: .current), [])"
    )
);
bad!(
    attr_color_range_bad,
    "attr.color",
    codes::LITERAL_RANGE,
    &view("el(.rect, .(fill: .rgb(r: 2.0, g: 0.0, b: 0.0)), [])")
);

// ---- [attr.input] a native control is an input with a kind of the list ----
ok!(
    attr_input_ok,
    "attr.input",
    &view("el(.input, .(kind: .range, min: 0.0, max: 5.0), [])")
);
bad!(
    attr_input_hidden_bad,
    "attr.input",
    codes::NO_MEMBER,
    &view("el(.input, .(kind: .hidden), [])"),
    "text"
);

// ---- [gesture.typed] a gesture is a typed value on its element ----
ok!(
    gesture_typed_ok,
    "gesture.typed",
    &with_controls("send(choose, Choose(row: 1))")
);
bad!(gesture_typed_bad, "gesture.typed", codes::MISMATCH, &with_controls("5"));

// ---- [gesture.one] one `on:` per element ----
ok!(
    gesture_one_ok,
    "gesture.one",
    &attrs(".(on: set(p.gap, 2.0), drag: drag(mark, Mark(on: true, at: 1)))")
);
bad!(
    gesture_one_twice_bad,
    "gesture.one",
    codes::LABEL,
    &attrs(".(on: set(p.gap, 2.0), on: bind(p.gap))")
);

// ---- [gesture.send] the record is the Control's, checked where written ----
ok!(
    gesture_send_ok,
    "gesture.send",
    &with_controls("send(choose, Choose(row: 15))")
);
bad!(
    gesture_send_range_bad,
    "gesture.send",
    codes::LITERAL_RANGE,
    &with_controls("send(choose, Choose(row: 16))")
);
bad!(
    gesture_send_other_record_bad,
    "gesture.send",
    codes::MISMATCH,
    &with_controls("send(choose, Level(value: 0.5))")
);

/// A view whose one element is `.<tag>` with the gesture `expr` as its `on:`.
fn tagged(tag: &str, expr: &str) -> String {
    ui(&format!(
        "{CHOOSE}{LEVEL}{MARK}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.{tag}, .(on: {expr}), []) }}\n"
    ))
}
ok!(
    gesture_send_button_ok,
    "gesture.send",
    &tagged("button", "send(choose, Choose(row: 1))")
);
// ---- [gesture.hold] a held trigger or button of a `.triggers` or `.buttons` Control ----
const HELD: &str =
    "  control note = .triggers(count: 5, first: 48)\n  control keys = .buttons(keys: [[.keyA], [.space]])\n";

/// A view whose one element has `expr` as its `on:`, over the held Controls and a number Control.
fn held(tag: &str, expr: &str) -> String {
    ui(&format!(
        "{HELD}{LEVEL}{CHOOSE}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.{tag}, .(on: {expr}), []) }}\n"
    ))
}
ok!(gesture_hold_triggers_ok, "gesture.hold", &held("svg", "hold(note, 48)"));
ok!(
    gesture_hold_triggers_last_ok,
    "gesture.hold",
    &held("svg", "hold(note, 52)")
);
ok!(gesture_hold_buttons_ok, "gesture.hold", &held("svg", "hold(keys, 1)"));
ok!(
    gesture_hold_buttons_first_ok,
    "gesture.hold",
    &held("svg", "hold(keys, 0)")
);
ok!(
    gesture_hold_computed_index_ok,
    "gesture.hold",
    &held("svg", "hold(note, p.count + 46)")
);
bad!(
    gesture_hold_triggers_below_first_bad,
    "gesture.hold",
    codes::LITERAL_RANGE,
    &held("svg", "hold(note, 47)"),
    "48"
);
bad!(
    gesture_hold_triggers_past_last_bad,
    "gesture.hold",
    codes::LITERAL_RANGE,
    &held("svg", "hold(note, 53)"),
    "52"
);
bad!(
    gesture_hold_buttons_past_fields_bad,
    "gesture.hold",
    codes::LITERAL_RANGE,
    &held("svg", "hold(keys, 2)"),
    "0...1"
);
bad!(
    gesture_hold_buttons_negative_bad,
    "gesture.hold",
    codes::LITERAL_RANGE,
    &held("svg", "hold(keys, -1)")
);
bad!(
    gesture_hold_on_a_number_control_bad,
    "gesture.hold",
    codes::MISMATCH,
    &held("svg", "hold(level, 0)"),
    "send"
);
bad!(
    gesture_hold_on_a_record_control_bad,
    "gesture.hold",
    codes::MISMATCH,
    &held("svg", "hold(choose, 0)"),
    "send"
);
bad!(
    gesture_hold_index_is_an_int_bad,
    "gesture.hold",
    codes::LITERAL_RANGE,
    &held("svg", "hold(note, 48.5)")
);
// ---- [gesture.set] the value is the target's type, range included ----
ok!(gesture_set_ok, "gesture.set", &with_controls("set(p.gap, 2.5)"));
bad!(
    gesture_set_range_bad,
    "gesture.set",
    codes::LITERAL_RANGE,
    &with_controls("set(p.gap, 9.0)")
);
bad!(
    gesture_set_type_bad,
    "gesture.set",
    codes::MISMATCH,
    &with_controls("set(p.gap, \"a\")")
);

// ---- [gesture.bind] a native control bound to a path ----
ok!(gesture_bind_ok, "gesture.bind", &with_controls("bind(p.gap)"));
ok!(
    gesture_bind_item_ok,
    "gesture.bind",
    &with_controls("bind(p.surface[0].radius)")
);
bad!(
    gesture_bind_value_bad,
    "gesture.bind",
    codes::PATH_PLACE,
    &with_controls("bind(2.0)")
);

// ---- [gesture.play] a one-value Control shows a value of its record's `value` type ----
ok!(gesture_play_ok, "gesture.play", &with_controls("play(level, st.level)"));
bad!(
    gesture_play_type_bad,
    "gesture.play",
    codes::MISMATCH,
    &with_controls("play(level, \"x\")")
);

// ---- [gesture.range] min, max and step are numbers; the range itself is the target's ----
ok!(
    gesture_range_ok,
    "gesture.range",
    &attrs(".(kind: .range, on: bind(p.gap), min: 1.0, max: 2.0, step: 0.5)")
);
bad!(
    gesture_range_text_bad,
    "gesture.range",
    codes::MISMATCH,
    &attrs(".(kind: .range, on: bind(p.gap), min: \"1\")")
);

// ---- [grip.kinds] four Moves, each target a Path<f64> ----
ok!(
    grip_kinds_ok,
    "grip.kinds",
    &with_controls("grip(.length(to: p.gap, axis: vec2(1.0, 0.0), step: 0.1))")
);
ok!(
    grip_kinds_translate_ok,
    "grip.kinds",
    &with_controls("grip(.translate(x: p.gap, y: p.surface[0].thickness))")
);
bad!(
    grip_kinds_unknown_bad,
    "grip.kinds",
    codes::NO_MEMBER,
    &with_controls("grip(.curve(to: p.gap))"),
    "length"
);
bad!(
    grip_kinds_int_target_bad,
    "grip.kinds",
    codes::MISMATCH,
    &with_controls("grip(.length(to: p.count, axis: vec2(1.0, 0.0)))")
);

// ---- [control.decl] a Control plays an Event input of `step` ----
ok!(control_decl_ok, "control.decl", &ui(&format!("{CHOOSE}{LEVEL}")));
bad!(
    control_decl_input_bad,
    "control.decl",
    codes::CONTROL_NAME,
    &ui("  control chose = .record\n"),
    "choose"
);

// ---- [control.record] the record, its range and first value are the input's ----
ok!(control_record_ok, "control.record", &ui(LEVEL));
bad!(
    control_record_unranged_bad,
    "control.record",
    codes::CONTROL,
    &ui("  control choose = .number()\n"),
    "f64 in"
);

// ---- [control.kinds] a closed list, each with the record its input takes ----
ok!(
    control_kinds_ok,
    "control.kinds",
    &ui("  control keys = .buttons(keys: [[.keyA], [.space]])\n  control choose = .record\n")
);
bad!(
    control_kinds_unknown_bad,
    "control.kinds",
    codes::NO_MEMBER,
    &ui("  control level = .slider()\n"),
    "number"
);
bad!(
    control_kinds_keys_bad,
    "control.kinds",
    codes::CONTROL,
    &ui("  control keys = .buttons(keys: [[.keyA]])\n"),
    "one key list"
);
bad!(
    control_kinds_toggle_bad,
    "control.kinds",
    codes::CONTROL,
    &ui("  control mark = .toggle()\n"),
    "value: bool"
);

// ---- [control.to] a Control with `to:` plays a target, written as a lambda over the builder ----
// B7gMem (A), project/2026-12-07-typed-control-to-design.md: the field is typed `((B) -> Path<T>)?` in the
// view package, `B` the block's builder and `T` what the target reads as; the Control is `Control<Value<T>>`.
// A wrong lambda is the ordinary lambda check (A011, A007), a computed body A082, a kind that does not
// play the target's type `[control.kinds]`'s A086.
ok!(
    control_to_number_ok,
    "control.to",
    &ui("  control gapc = .number(to: (p) => p.gap, step: 0.5)\n  control cnt = .number(to: (p) => p.count)\n")
);
ok!(
    control_to_kinds_ok,
    "control.to",
    &ui(
        "  control m = .choice(to: (p) => p.mode)\n  control t = .text(to: (p) => p.title)\n  control r = .number(to: (p) => p.surface[0].radius)\n"
    )
);
ok!(
    control_to_beside_an_input_ok,
    "control.to",
    &ui(&format!("{LEVEL}  control gapc = .number(to: (p) => p.gap)\n"))
);
bad!(
    control_to_two_params_bad,
    "control.to",
    codes::ARITY,
    &ui("  control gapc = .number(to: (p, q) => p.gap)\n"),
    "expects 1"
);
bad!(
    control_to_block_bad,
    "control.to",
    codes::MISMATCH,
    &ui("  control gapc = .number(to: (p) => { return p.gap })\n"),
    "Path"
);
bad!(
    control_to_not_a_lambda_bad,
    "control.to",
    codes::MISMATCH,
    &ui("  control gapc = .number(to: 2.0)\n"),
    "Path"
);
bad!(
    control_to_computed_bad,
    "control.to",
    codes::PATH_PLACE,
    &ui("  control gapc = .number(to: (p) => p.gap + 1.0)\n"),
    "key path"
);
bad!(
    control_to_not_the_builder_bad,
    "control.to",
    codes::PATH_PLACE,
    &ui("  control gapc = .number(to: (p) => 2.0)\n"),
    "key path"
);
bad!(
    control_to_type_bad,
    "control.kinds",
    codes::CONTROL,
    &ui("  control gapc = .number(to: (p) => p.title)\n"),
    "`String`"
);
bad!(
    control_to_choice_of_a_number_bad,
    "control.kinds",
    codes::CONTROL,
    &ui("  control m = .choice(to: (p) => p.gap)\n"),
    "enum"
);
bad!(
    control_to_toggle_of_a_number_bad,
    "control.kinds",
    codes::CONTROL,
    &ui("  control t = .toggle(to: (p) => p.gap)\n"),
    "bool"
);
bad!(
    control_to_kind_without_a_value_bad,
    "control.to",
    codes::LABEL,
    &ui("  control keysc = .buttons(to: (p) => p.gap)\n"),
    "to"
);

// ---- [control.shows] a Control shows a value of the state: `shows: (st) => st.<path>` ----
/// The head with the state's `level` held to the range the Control's record has.
fn ui_shows(body: &str) -> String {
    ui(body).replacen("record State { chosen: int, level: f64 }", "record Inner { depth: f64 in 0...1 = 0.5 }\nrecord State { chosen: int, level: f64 in 0...1, inner: Inner }", 1).replacen("State(chosen: 0, level: 0.5)", "State(chosen: 0, level: 0.5, inner: Inner())", 1)
}
ok!(
    control_shows_number_ok,
    "control.shows",
    &ui_shows("  control level = .number(shows: (st) => st.level, step: 0.1)\n")
);
ok!(
    control_shows_unranged_field_ok,
    "control.shows",
    &ui("  control level = .number(shows: (st) => st.level, step: 0.1)\n")
);
ok!(
    control_shows_nested_ok,
    "control.shows",
    &ui_shows("  control level = .number(shows: (st) => st.inner.depth)\n")
);
bad!(
    control_shows_type_bad,
    "control.shows",
    codes::CONTROL,
    &ui_shows("  control level = .number(shows: (st) => st.chosen)\n"),
    "`shows:`"
);
bad!(
    control_shows_computed_bad,
    "control.shows",
    codes::PATH_PLACE,
    &ui_shows("  control level = .number(shows: (st) => st.level * 0.5)\n"),
    "state"
);
bad!(
    control_shows_not_the_state_bad,
    "control.shows",
    codes::PATH_PLACE,
    &ui_shows("  control level = .number(shows: (st) => 0.5)\n"),
    "state"
);
bad!(
    control_shows_with_to_bad,
    "control.shows",
    codes::CONTROL,
    &ui_shows("  control gapc = .number(to: (p) => p.gap, shows: (st) => st.level)\n"),
    "one source"
);

// ---- [control.auto] a Control with `to:` on an optional target: `none` is auto, a value the override ----
// Leaf vbO7WN; more cases, the kinds and the record, in control_optional.rs.
ok!(
    control_auto_ok,
    "control.auto",
    &ui_shows("  control hzc = .number(to: (p) => p.hz, shows: (st) => st.level, step: 1.0)\n")
);
bad!(
    control_auto_inner_type_bad,
    "control.auto",
    codes::CONTROL,
    &ui("  control hzc = .toggle(to: (p) => p.hz)\n"),
    "bool"
);
bad!(
    control_shows_kind_without_a_value_bad,
    "control.shows",
    codes::LABEL,
    &ui_shows("  control keysc = .buttons(shows: (st) => st.level)\n"),
    "shows"
);

/// A `shows:` that reads another type names the fix in its tip.
#[test]
fn control_shows_mismatch_names_the_fix() {
    let _rule: &str = "control.shows";
    crate::common::refuses_with(
        &ui_shows("  control level = .number(shows: (st) => st.chosen)\n"),
        codes::CONTROL,
        "state field",
    );
}

/// A number Control on a `String` target names the kind that would fit.
#[test]
fn control_to_number_on_text_names_the_kind_that_fits() {
    let _rule: &str = "control.kinds";
    crate::common::refuses_with(
        &ui("  control gapc = .number(to: (p) => p.title)\n"),
        codes::CONTROL,
        ".text",
    );
}

/// A to-Control is `Control<Value<T>>`: `send` builds `.(value: …)` against the target's type, its range included.
#[test]
fn control_to_send_checks_the_value() {
    let _rule: &str = "gesture.send";
    let tail = "  control gapc = .number(to: (p) => p.gap)\n";
    let button = |rec: &str| {
        ui(&format!(
            "{tail}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.button, .(on: send(gapc, {rec})), []) }}\n"
        ))
    };
    crate::common::accepts(&button(".(value: 2.0)"));
    crate::common::refuses(&button(".(value: \"x\")"), codes::MISMATCH);
    crate::common::refuses(&button(".(value: 9.0)"), codes::LITERAL_RANGE);
}

/// The target decides the value type: an int literal goes to an `f64` target; a fraction to an `int` one is refused.
#[test]
fn control_to_send_int_and_f64() {
    let _rule: &str = "gesture.send";
    let tail = "  control gapc = .number(to: (p) => p.gap)\n  control cnt = .number(to: (p) => p.count)\n";
    let button = |c: &str, rec: &str| {
        ui(&format!(
            "{tail}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.button, .(on: send({c}, {rec})), []) }}\n"
        ))
    };
    crate::common::accepts(&button("gapc", ".(value: 2)"));
    crate::common::accepts(&button("cnt", ".(value: 3)"));
    let c = crate::common::run(&button("cnt", ".(value: 2.5)"));
    assert!(!c.ok(), "a fraction sent to an int target is refused");
}

/// `play` on a to-Control shows a value of the target's type, as on any one-value Control.
#[test]
fn control_to_play_checks_the_value() {
    let _rule: &str = "gesture.play";
    let tail = "  control gapc = .number(to: (p) => p.gap)\n";
    let input = |shows: &str| {
        ui(&format!(
            "{tail}  fn rows(st: State, p: Lens, v: View) -> Node {{ return el(.input, .(kind: .range, on: play(gapc, {shows})), []) }}\n"
        ))
    };
    crate::common::accepts(&input("p.gap"));
    crate::common::refuses(&input("\"x\""), codes::MISMATCH);
}

/// The view package's `Value<T>` is a type a writer may name, and `Value(value: …)` takes its `T` from the value.
#[test]
fn value_record_ok() {
    let _rule: &str = "control.to";
    let pre = "fn twice(v: Value<f64>) -> f64 { return v.value * 2.0 }\nlet one: f64 = twice(Value(value: 1.5))\n";
    crate::common::accepts(&ui_after(pre, VIEW).replacen("{ Node,", "{ Value, Node,", 1));
    let bare = "fn twice(v: Value) -> f64 { return 1.0 }\n";
    crate::common::refuses_with(
        &ui_after(bare, VIEW).replacen("{ Node,", "{ Value, Node,", 1),
        codes::UNKNOWN_TYPE,
        "Value<",
    );
}

/// Only the kit's `view` package declares a generic record (`[gen.functions-only]`).
#[test]
fn generic_record_outside_the_view_package_bad() {
    let _rule: &str = "gen.functions-only";
    crate::common::refuses_with("record Pair<T> { a: T, b: T }\n", "A089", "functions");
}

#[test]
fn control_to_int_and_f64_targets_ok() {
    // An `int` target and an `f64` one given an integer step: both are what a writer expects to work.
    let _rule: &str = "control.to";
    crate::common::accepts(&ui(
        "  control cnt = .number(to: (p) => p.count, step: 1.0)\n  control gapc = .number(to: (p) => p.gap, step: 1)\n",
    ));
}

/// A non-founding workbench (an FM synth's patch settings): an int slider on a float parameter, a
/// whole-number target, a choice with labels on an enum target, and a panel button sending a value.
const FM: &str = "use view { Node, Box, View, el, text, send, button }
enum Wave { sine, saw, square }
fn waveName(w: Wave) -> String { return \"wave\" }
record Settings { transpose: f64 in -24...24 = 0.0, sampleRate: int in 8000...96000 = 44100, wave: Wave = .sine }
record Voice { level: f64 }
pub builder Fm { settings: Settings, gain: f64 = 1.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(level: 0.0) }
  fn step(st: inout Voice, p: Fm) { st.level = p.gain }
}
pub ui Fm {
  control transpose = .number(to: (p) => p.settings.transpose, step: 1, unit: \"st\")
  control rate = .number(to: (p) => p.settings.sampleRate, look: .field)
  control wave = .choice(look: .tabs, label: waveName, to: (p) => p.settings.wave)
  fn master(st: Voice, p: Fm, v: View) -> Box { return button(\"up an octave\", .(on: send(transpose, .(value: 12)))) }
}
";

#[test]
fn fm_synth_controls_to_settings_ok() {
    let _rule: &str = "control.to";
    crate::common::accepts(FM);
}

#[test]
fn fm_synth_number_on_an_enum_target_bad() {
    let _rule: &str = "control.kinds";
    let src = FM.replace(".choice(look: .tabs, label: waveName, to:", ".number(to:");
    crate::common::refuses_with(&src, codes::CONTROL, ".choice");
}

/// A choice's `label:` takes the target's enum: a function of another enum is the ordinary mismatch.
#[test]
fn option_label_of_another_enum_on_a_target_is_the_ordinary_mismatch() {
    let _rule: &str = "gesture.options";
    crate::common::refuses(
        &ui_after(
            MODE_NAME,
            "  control m = .choice(to: (p) => p.mode, label: shadeName)\n",
        ),
        codes::MISMATCH,
    );
}

// ---- [drag.record] a drag sends a record Control, checked where written ----
ok!(
    drag_record_ok,
    "drag.record",
    &attrs(".(drag: drag(mark, Mark(on: true, at: 1)), from: vec2(0.0, 0.0))")
);
bad!(
    drag_record_type_bad,
    "drag.record",
    codes::MISMATCH,
    &attrs(".(drag: drag(mark, Choose(row: 1)))")
);

// ---- [drag.over] an element is a target for a value ----
ok!(drag_over_ok, "drag.over", &attrs(".(over: over(3))"));
bad!(
    drag_over_arity_bad,
    "drag.over",
    codes::ARITY,
    &attrs(".(over: over())")
);

// ---- [panel.box] Box values: row, col, grid, tabs, label, button, slider, meter, space ----
ok!(
    panel_box_ok,
    "panel.box",
    &panel(
        "col(.(gap: 4.0), [row(.(), [label(\"a\", .(bold: true)), button(\"b\", .(tone: .good))]), slider(.()), space(.())])"
    )
);
bad!(
    panel_box_child_bad,
    "panel.box",
    codes::MISMATCH,
    &panel("col(.(), [text(\"x\")])")
);
bad!(
    panel_box_prop_bad,
    "panel.box",
    codes::LABEL,
    &panel("col(.(wrapped: true), [])"),
    "wrap"
);

// ---- [panel.grid-row] gridRow(props, cells) ----
ok!(
    panel_grid_row_ok,
    "panel.grid-row",
    &panel(
        "grid(.(), [.fill(weight: 1.0), .px(n: 40.0)], none, [gridRow(.(background: .shade), [label(\"a\", .()), label(\"b\", .())])])"
    )
);
bad!(
    panel_grid_row_raw_bad,
    "panel.grid-row",
    codes::MISMATCH,
    &panel("grid(.(), [.fill(weight: 1.0)], none, [label(\"a\", .())])")
);

// ---- [panel.sends] a box's gesture is a typed gesture ----
ok!(
    panel_sends_ok,
    "panel.sends",
    &ui(&format!(
        "{CHOOSE}  fn board(st: State, p: Lens, v: View) -> Box {{ return button(\"x\", .(on: send(choose, Choose(row: 1)))) }}\n"
    ))
);
bad!(
    panel_sends_bad,
    "panel.sends",
    codes::MISMATCH,
    &panel("button(\"x\", .(on: 3))")
);

// ---- [panel.pieces] heading, table and the rest, as functions ----
ok!(
    panel_pieces_ok,
    "panel.pieces",
    &panel(
        "col(.(), [heading(\"t\", \"n\"), table([(\"a\", .fill(weight: 1.0))], [gridRow(.(), [label(\"a\", .())])], \"none\")])"
    )
);
bad!(
    panel_pieces_arity_bad,
    "panel.pieces",
    codes::ARITY,
    &panel("heading(\"t\")")
);

// ---- [gesture.options] a choice's options come from its enum ----
ok!(
    gesture_options_ok,
    "gesture.options",
    &ui(
        "  control pick = .choice(look: .tabs)\n  fn rows(st: State, p: Lens, v: View) -> Node { return el(.select, .(on: bind(p.mode)), []) }\n"
    )
);
// a select that lists its own options: one `.option` per choice, each a `set` of the target, `checked:` the one in force
ok!(
    gesture_options_rows_ok,
    "gesture.options",
    &view(
        "el(.select, .(), [el(.option, .(checked: true, on: set(p.title, \"a\")), [text(\"a\")]), el(.option, .(checked: false, on: set(p.title, \"b\")), [text(\"b\")])])"
    )
);
bad!(
    gesture_options_row_type_bad,
    "gesture.options",
    codes::MISMATCH,
    &view("el(.select, .(), [el(.option, .(checked: true, on: set(p.title, 2.0)), [text(\"a\")])])")
);
bad!(
    gesture_options_not_an_enum_bad,
    "gesture.options",
    codes::CONTROL,
    &ui("  control choose = .choice()\n"),
    "<Enum>"
);

// ---- [gesture.options] `label: <fn>` names each option: a function of the enum that returns the text ----
const MODE_NAME: &str = "fn modeName(m: Mode) -> String { return \"a mode\" }\nfn count(m: Mode) -> int { return 1 }\nrecord Other { n: int }\nenum Shade { light, dark }\nfn shadeName(s: Shade) -> String { return \"s\" }\n";
ok!(
    option_label_ok,
    "gesture.options",
    &ui_after(MODE_NAME, "  control pick = .choice(label: modeName)\n")
);
ok!(
    option_label_on_a_target_ok,
    "gesture.options",
    &ui_after(MODE_NAME, "  control m = .choice(to: (p) => p.mode, label: modeName)\n")
);
bad!(
    option_label_returns_a_number_bad,
    "gesture.options",
    codes::MISMATCH,
    &ui_after(MODE_NAME, "  control pick = .choice(label: count)\n"),
    "String"
);
bad!(
    option_label_of_another_enum_bad,
    "gesture.options",
    codes::MISMATCH,
    &ui_after(MODE_NAME, "  control pick = .choice(label: shadeName)\n"),
    "Mode"
);
bad!(
    option_label_not_a_function_bad,
    "gesture.options",
    codes::MISMATCH,
    &ui_after(MODE_NAME, "  control pick = .choice(label: \"x\")\n"),
    "Mode"
);

// ---- [ui.page] where a Program run alone lays its views out ----
const TWO_VIEWS: &str = "  fn rows(st: State, p: Lens, v: View) -> Node { return text(\"x\") }\n  fn wide(st: State, p: Lens, v: View) -> Node { return text(\"y\") }\n";

ok!(
    ui_page_ok,
    "ui.page",
    &ui(&format!(
        "{TWO_VIEWS}  page = .row(items: [(2, .pane(view: rows)), (1, .column(items: [(1, .pane(view: wide)), (1, .controls)]))])"
    ))
);
bad!(
    ui_page_unknown_view_bad,
    "ui.page",
    codes::UNKNOWN_NAME,
    &ui(&format!("{TWO_VIEWS}  page = .pane(view: rowz)")),
    "not defined"
);
bad!(
    ui_page_view_twice_bad,
    "ui.page",
    codes::UI_BLOCK,
    &ui(&format!(
        "{TWO_VIEWS}  page = .row(items: [(1, .pane(view: rows)), (1, .pane(view: rows))])"
    )),
    "placed twice"
);
bad!(
    ui_page_generated_pane_twice_bad,
    "ui.page",
    codes::UI_BLOCK,
    &ui(&format!(
        "{TWO_VIEWS}  page = .row(items: [(1, .pane(view: rows)), (1, .controls), (1, .controls)])"
    )),
    "The generated pane `.controls` is placed twice in the `page`."
);
bad!(
    ui_page_generated_pane_twice_nested_bad,
    "ui.page",
    codes::UI_BLOCK,
    &ui(&format!(
        "{TWO_VIEWS}  page = .row(items: [(1, .editor), (1, .column(items: [(1, .pane(view: rows)), (1, .editor)]))])"
    )),
    "The generated pane `.editor` is placed twice in the `page`."
);
ok!(
    ui_page_each_generated_pane_once_ok,
    "ui.page",
    &ui(&format!(
        "{TWO_VIEWS}  page = .row(items: [(1, .controls), (1, .editor), (1, .diagnostics), (1, .pane(view: rows))])"
    ))
);
bad!(
    ui_page_two_bad,
    "ui.page",
    codes::UI_BLOCK,
    &ui(&format!(
        "{TWO_VIEWS}  page = .pane(view: rows)\n  page = .pane(view: wide)"
    )),
    "written twice"
);
bad!(
    ui_page_not_a_cell_bad,
    "ui.page",
    codes::MISMATCH,
    &ui(&format!("{TWO_VIEWS}  page = 3")),
    "Page"
);

#[test]
fn a_control_named_for_a_union_ports_case_says_it_is_one() {
    let src = "use view { Node, View, ControlKind, el }
union Msg { flip, tune(hz: f64) }
pub builder B { n: int = 1 }
record State { n: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, msg: [Msg max 4]) { }
}
pub ui B {
  control flip = .record()
  fn v(st: State, p: B, view: View) -> Node { return el(.div, .(), []) }
}
";
    let c = crate::common::run(src);
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::CONTROL_NAME)
        .unwrap_or_else(|| panic!("{:?}", c.diagnostics));
    let m = &d.diagnostic.message;
    assert!(m.contains("`flip` is a case of `step`'s union input `msg`"), "{m}");
    assert!(d.diagnostic.tip.contains("[<Rec> max <n>]"), "{}", d.diagnostic.tip);
}

#[test]
fn an_int_target_of_a_grip_says_what_takes_an_int() {
    let c = crate::common::run(&with_controls("grip(.length(to: p.count, axis: vec2(1.0, 0.0)))"));
    let d = c
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == codes::MISMATCH)
        .unwrap_or_else(|| panic!("{:?}", c.diagnostics));
    assert!(
        d.diagnostic.tip.contains("`f64`") && d.diagnostic.tip.contains("`.number`"),
        "{}",
        d.diagnostic.tip
    );
}
