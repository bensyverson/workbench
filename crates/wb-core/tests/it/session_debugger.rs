//! The Debugger pane in the run worker's session: its calls follow the settled text (functions with no parameters, the
//! run's hooks), a pick traces the call on the IR interpreter, the pane draws in its host and answers its events and keys,
//! and the editor core hears the current step's span as a mark. Over Lens Bench (a demand run whose `init` traces rays) and
//! a plain file of functions (no run).

use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_abi::{Event, Patch, Request, RunJob};
use wb_core::debugger::Call;
use wb_core::page::{DEBUGGER_HOST, PANE_DEBUGGER, panes};
use wb_core::session_run::{SessionRun, Taken};

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");
const FUNCS: &str = "bench 1\n\nfn bend(a: f64) -> f64 {\n    let s = a * 2.0\n    return s + 1.0\n}\n\nfn ray() -> f64 {\n    let y = bend(0.5)\n    return y\n}\n";

fn job(name: &str, text: &str, step: u32) -> RunJob {
    RunJob {
        job: step + 1,
        name: name.into(),
        text: text.into(),
        step,
        base_step: step.saturating_sub(1),
        ..RunJob::default()
    }
}

fn event_on(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

fn opened(name: &str, text: &str) -> SessionRun {
    let mut r = SessionRun::new();
    let a = r.take(&job(name, text, 0), None);
    assert!(
        matches!(a.taken, Taken::Opened | Taken::NoRun),
        "{:?} {:?}",
        a.taken,
        a.report.diags
    );
    r.show(0);
    r
}

fn node_of(p: &[Patch], class: &str) -> Option<u32> {
    p.iter().find_map(|x| match x {
        Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == class) => Some(*id),
        _ => None,
    })
}

fn marks(rs: &[Request]) -> Vec<(String, u32, u32, u32)> {
    rs.iter()
        .filter_map(|r| match r {
            Request::Mark { file, start, end, hash } => Some((file.clone(), *start, *end, *hash)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_debugger_is_a_fixed_pane_with_its_own_host_and_an_id_in_the_run_workers_range() {
    let all = panes(0);
    let p = all.iter().find(|p| p.id == PANE_DEBUGGER).expect("a Debugger pane");
    assert_eq!((p.title.as_str(), p.host), ("Debugger", DEBUGGER_HOST));
    assert_eq!(PANE_DEBUGGER, (1 << 30) - 1);
}

#[test]
fn a_run_offers_its_hooks_and_a_file_of_functions_offers_them() {
    let r = opened("lens.bench", LENS);
    let calls = r.debugger().calls().to_vec();
    for hook in ["clock", "init", "step", "text"] {
        assert!(calls.contains(&Call::Hook(hook.into())), "{calls:?}");
    }
    assert!(
        calls.iter().all(|c| matches!(c, Call::Hook(_))),
        "no function without parameters: {calls:?}"
    );
    let r = opened("funcs.bench", FUNCS);
    assert_eq!(r.debugger().calls(), [Call::Function("ray".into())]);
}

#[test]
fn picking_a_hook_steps_it_at_the_current_instant_and_the_pane_draws_in_its_host() {
    let mut r = opened("lens.bench", LENS);
    let drawn = r.pane_patches();
    // the picker is there, and nothing is traced until a call is picked
    assert!(
        drawn.contains(&Patch::Clear { id: DEBUGGER_HOST }),
        "the host is drawn whole"
    );
    let init = r
        .debugger()
        .calls()
        .iter()
        .position(|c| *c == Call::Hook("init".into()))
        .expect("init");
    let patches = r.debug_pick(init);
    let trace = r.debugger().trace().expect("a trace");
    assert!(trace.steps.len() > 100, "{}", trace.steps.len());
    assert!(trace.steps.iter().any(|s| s.func == "traceRay"), "a ray is stepped");
    let range = VIEW_NODE_BASE + 7 * VIEW_NODE_SPAN;
    assert!(
        patches.iter().all(|p| match p {
            Patch::Create { id, .. } => (range..range + VIEW_NODE_SPAN).contains(id),
            _ => true,
        }),
        "the pane's nodes sit in its slot"
    );
    // the editor core is told the first step's span, against the text it hashes to
    let asked = marks(&r.take_routing());
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].0, "lens.bench");
    let units: Vec<u16> = LENS.encode_utf16().collect();
    assert_eq!(asked[0].3, wb_abi::text_hash(units.iter().copied()));
    assert!(asked[0].2 > asked[0].1);
}

#[test]
fn next_prev_the_slider_and_a_key_move_the_step_and_the_mark_follows() {
    let mut r = opened("lens.bench", LENS);
    r.pane_patches();
    let init = r
        .debugger()
        .calls()
        .iter()
        .position(|c| *c == Call::Hook("init".into()))
        .expect("init");
    let first = r.debug_pick(init);
    r.take_routing();
    let next = node_of(&first, "debugger-next").expect("Next");
    let slider = node_of(&first, "debugger-slider").expect("slider");
    let moved = r
        .pane_event(&event_on(next, event::ACTIVATE, ""))
        .expect("the pane's own node");
    assert_eq!(r.debugger().position(), 1);
    assert!(
        moved
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text.starts_with("step 2 of")))
    );
    let asked = marks(&r.take_routing());
    assert_eq!(asked.len(), 1, "one mark for the one move");
    r.pane_event(&event_on(slider, event::INPUT, "40")).expect("the slider");
    assert_eq!(r.debugger().position(), 40);
    // a key that reaches the pane steps it; the page does not send an arrow the pane keeps, so this is for a host that does
    r.pane_event(&event_on(slider, event::KEY_DOWN, "ArrowLeft"))
        .expect("a key on the pane");
    assert_eq!(r.debugger().position(), 39);
    let after = marks(&r.take_routing());
    assert_eq!(after.len(), 1, "{after:?}");
    // an event on another node is not the pane's
    assert!(r.pane_event(&event_on(7, event::ACTIVATE, "")).is_none());
    // the same step again asks nothing new of the editor core
    r.pane_event(&event_on(slider, event::INPUT, "39")).expect("slider");
    assert!(marks(&r.take_routing()).is_empty());
}

#[test]
fn a_file_with_no_run_steps_a_function_and_is_drawn_without_a_run() {
    let mut r = opened("funcs.bench", FUNCS);
    assert!(r.live().is_none());
    let patches = r.debug_patches();
    assert!(patches.contains(&Patch::Clear { id: DEBUGGER_HOST }));
    r.debug_pick(0);
    let t = r.debugger().trace().expect("a trace");
    assert!(t.steps.iter().any(|s| s.func == "bend"), "the callee is stepped");
    assert_eq!(marks(&r.take_routing()).len(), 1);
}

#[test]
fn an_edit_traces_the_chosen_call_again_so_its_marks_follow_the_text() {
    let mut r = opened("funcs.bench", FUNCS);
    r.debug_pick(0);
    let before = marks(&r.take_routing())[0].clone();
    let edited = FUNCS.replace("let y = bend(0.5)", "let y = bend(0.75)");
    let a = r.take(&job("funcs.bench", &edited, 1), None);
    assert!(
        matches!(
            a.taken,
            Taken::InPlace | Taken::NoRun | Taken::Opened | Taken::Restarted
        ),
        "{:?}",
        a.taken
    );
    r.debug_patches();
    let after = marks(&r.take_routing());
    assert_eq!(after.len(), 1, "the trace of the new text is marked");
    let units: Vec<u16> = edited.encode_utf16().collect();
    assert_eq!(after[0].3, wb_abi::text_hash(units.iter().copied()));
    assert_ne!(after[0].3, before.3);
    assert_eq!(r.debugger().chosen(), Some(&Call::Function("ray".into())));
}

#[test]
fn a_text_that_does_not_build_keeps_the_calls_and_the_trace_it_had() {
    let mut r = opened("funcs.bench", FUNCS);
    r.debug_pick(0);
    r.take_routing();
    let broken = format!("{FUNCS}\nfn broken( {{");
    let a = r.take(&job("funcs.bench", &broken, 1), None);
    assert_eq!(a.taken, Taken::Kept);
    assert!(r.debugger().trace().is_some(), "the trace of the text in force stays");
    assert!(marks(&r.take_routing()).is_empty());
}

#[test]
fn a_step_hook_of_a_run_with_no_instant_due_says_why_and_has_no_mark() {
    let mut r = opened("lens.bench", LENS);
    r.pane_patches();
    let step = r
        .debugger()
        .calls()
        .iter()
        .position(|c| *c == Call::Hook("step".into()))
        .expect("step");
    r.debug_pick(step);
    let why = r.debugger().failure().expect("a failure").to_string();
    assert!(why.contains("no instant is due"), "{why}");
    assert!(r.debugger().trace().is_none());
    assert!(marks(&r.take_routing()).is_empty(), "no step, no mark");
}

#[test]
fn a_mark_the_editor_dropped_is_asked_for_again_when_the_same_text_settles_again() {
    let mut r = opened("funcs.bench", FUNCS);
    r.debug_pick(0);
    assert_eq!(marks(&r.take_routing()).len(), 1);
    // an edit drops the mark in the editor core, and an undo settles the same text again
    let edited = FUNCS.replace("bend(0.5)", "bend(0.75)");
    r.take(&job("funcs.bench", &edited, 1), None);
    r.take_routing();
    r.take(&job("funcs.bench", FUNCS, 2), None);
    assert_eq!(marks(&r.take_routing()).len(), 1, "the undone text is marked again");
    // the same text settling twice in a row asks again too: the editor may have dropped the mark between
    r.take(&job("funcs.bench", FUNCS, 3), None);
    assert_eq!(marks(&r.take_routing()).len(), 1);
}

#[test]
fn a_runaway_function_is_cut_by_the_debugger_budget_and_the_pane_says_so() {
    let spin =
        "bench 1\n\nfn spin() -> int {\n    var i = 0\n    while true {\n        i += 1\n    }\n    return i\n}\n";
    let mut r = opened("spin.bench", spin);
    r.pane_patches();
    let patches = r.debug_pick(0);
    let t = r.debugger().trace().expect("a trace of the cut call");
    assert!(matches!(&t.end, wb_commands::debugger::End::Trap(tr) if tr.kind == bench_rt::TrapKind::Steps));
    assert_eq!(t.budget, wb_commands::debugger::DEBUG_BUDGET);
    let said = patches.iter().any(
        |p| matches!(p, Patch::Text { text, .. } if text.contains("the Debugger steps a call for at most 1000000 steps")),
    );
    assert!(said, "the pane names the budget that cut it: {patches:?}");
}

#[test]
fn a_slider_dragged_past_the_traced_window_lands_on_that_step_of_lens_benchs_init_and_marks_it() {
    let mut r = opened("lens.bench", LENS);
    r.pane_patches();
    let init = r
        .debugger()
        .calls()
        .iter()
        .position(|c| *c == Call::Hook("init".into()))
        .expect("init");
    let first = r.debug_pick(init);
    r.take_routing();
    let t = r.debugger().trace().expect("trace");
    assert!(t.total > t.cap, "init runs past the cap ({} steps)", t.total);
    let total = t.total;
    let slider = node_of(&first, "debugger-slider").expect("slider");
    let moved = r
        .pane_event(&event_on(slider, event::INPUT, &(total - 1).to_string()))
        .expect("the slider");
    assert_eq!(r.debugger().position(), total - 1, "the last step is reachable");
    assert!(r.debugger().current().is_some());
    assert!(
        moved
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text.starts_with(&format!("step {total} of {total}")))),
        "{moved:?}"
    );
    assert_eq!(marks(&r.take_routing()).len(), 1, "the editor hears the step's span");
    // the jump picker reaches a function by its calls
    let jump = node_of(&first, "debugger-jump").expect("a jump picker");
    let names: Vec<String> = r
        .debugger()
        .trace()
        .expect("trace")
        .funcs
        .iter()
        .map(|f| f.name.clone())
        .collect();
    let at = names
        .iter()
        .position(|n| n == "traceRay")
        .unwrap_or_else(|| panic!("traceRay is entered: {names:?}"));
    r.pane_event(&event_on(jump, event::CHANGE_VALUE, &at.to_string()))
        .expect("the jump picker");
    assert_eq!(r.debugger().current().expect("step").func, "traceRay");
}
