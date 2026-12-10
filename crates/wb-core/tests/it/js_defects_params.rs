//! The JS page's param defects (leaf h3qCQx part 2) probed against the Rust page core. The rule they pin: after any
//! edit the run's params are exactly what the text in force and the person's set values say (a preview is withdrawn or
//! committed, never left half-applied), one part's refusal never changes another's state, and a build-time param reaches
//! the build the same way it reaches the page.
//!
//! - GdRqyv: an edit put in force during a param drag keeps the previewed value.
//! - z5oDC1: a refused release wipes another part's preview, or leaves a param set.
//! - Ld3Wck: an edit drops set params that depend on each other.
//! - TGDSXf: a conditional param cannot be switched off once it appeared.
//! - VKvMd1: a workbench file's build-time param reaches the page but not the build.

use wb_abi::schema::event;
use wb_abi::{Commit, Event, Patch, RunFile};
use wb_core::live::Live;
use wb_core::live_bench::LiveBench;

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// Puts a `Commit` over `base`, the way the editor takes it, and gives the text it makes.
fn apply_commit(base: &str, commit: &Commit) -> String {
    assert_eq!(commit.file, None, "a Program page's edit is of the entry text alone");
    assert_eq!(
        commit.base_hash,
        wb_abi::text_hash(base.encode_utf16()),
        "the commit is described against the text it began on"
    );
    let units: Vec<u16> = base.encode_utf16().collect();
    let (s, d) = (commit.start as usize, commit.del as usize);
    let mut after = units[..s].to_vec();
    after.extend(&commit.text);
    after.extend(&units[s + d..]);
    String::from_utf16(&after).expect("a text")
}

fn open(text: &str) -> Live {
    Live::open("dev.bench", text).expect("opens").expect("has views")
}

fn index_of(live: &Live, name: &str) -> usize {
    live.views().iter().position(|v| v.name == name).expect(name)
}

/// The id of the element made with `attr` set to `value`.
fn node_with(patches: &[Patch], attr: &str, value: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name: n, value: v } if n == attr && v == value => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no node with {attr}={value}"))
}

/// The last text of a named view, drawn afresh.
fn readout_of(live: &mut Live, name: &str) -> String {
    let i = index_of(live, name);
    live.show(i)
        .iter()
        .rev()
        .find_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("RD") => Some(text.clone()),
            _ => None,
        })
        .expect("a readout")
}

fn readout(live: &mut Live) -> String {
    readout_of(live, "readout")
}

// ---- GdRqyv: an edit put in force during a param drag keeps the previewed value ----

const TWO: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value }
}

let gain = param(0.5, in: 0.0...2.0)
let other = param(1.0, in: 0.0...9.0)
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("RD gain {gain.value:.2} other {other.value:.2}")]) }
}
"#;

/// Issue GdRqyv: an Apply (an edit put in force) during a param drag kept the previewed value and never wrote it.
/// The Rust page takes an edit in place through `retext`, which ends the drag and withdraws its preview first: the
/// edit lands whole, and the drag's release is then described against the edited text, writing the dragged value
/// over it. The two both stand.
#[test]
fn an_edit_put_in_force_during_a_param_drag_keeps_the_edit_and_the_release_writes_over_it() {
    let mut live = open(TWO);
    let drawn = live.show(index_of(&live, "params"));
    let gain = node_with(&drawn, "data-slider", "gain");
    // a move on the way: the drag's preview is in force
    live.event(&ev(gain, event::INPUT, "1.5"));
    assert!(
        live.in_force().contains("param(1.5, in: 0.0...2.0"),
        "the preview is in force: {}",
        live.in_force()
    );
    // an edit put in force while the drag is in flight
    let edited = TWO.replace("RD gain", "RD G");
    live.retext(&edited).expect("the edit lands");
    assert_eq!(
        live.in_force(),
        edited,
        "the edit is in force whole; the previewed 1.5 is withdrawn, not kept"
    );
    // the drag's release writes its value over the edited text, as one edit of it
    let reply = live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    let commit = reply.commit.expect("the release is one edit");
    let final_text = apply_commit(&edited, &commit);
    assert!(
        final_text.contains("param(1.5, in: 0.0...2.0") && final_text.contains("RD G"),
        "the edit and the drag's write both stand: {final_text}"
    );
    assert_eq!(readout(&mut live), "RD G 1.50 other 1.00");
}

// ---- z5oDC1: a refused release wipes another part's preview, or leaves a param set ----

const REFUSING: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: int }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: base) }
  fn step(st: inout State, p: Dev) {}
}

let boost = param(10, in: 0...100)
let base: int = 100 / (boost.value - 20)
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("RD {st.v}")]) }
}
"#;

/// Issue z5oDC1, second half: a refused release of `param.<name>` left the param set in the run. Here every write of
/// `boost` to 20 is refused (the build-time constant `base` traps: `100 / (boost.value - 20)`), so the move never
/// lands and the release commits nothing: the text in force is the one it began on, no param is left set (the run
/// refuses the value the way it refuses the text: N017, noted), and the view still reads the default.
#[test]
fn a_refused_param_release_leaves_no_param_set_and_no_edit() {
    let mut live = open(REFUSING);
    assert!(readout(&mut live).contains("RD -10"), "100 / (10 - 20)");
    let params = live.show(index_of(&live, "params"));
    let boost = node_with(&params, "data-slider", "boost");
    let before = live.in_force();
    // a move on the way is refused too: the preview never lands
    live.event(&ev(boost, event::INPUT, "20"));
    assert_eq!(live.in_force(), before, "the refused move lands nothing");
    let reply = live.event(&ev(boost, event::CHANGE_VALUE, "20"));
    assert!(
        reply.commit.is_none(),
        "a refused release is no edit: {:?}",
        reply.commit
    );
    assert_eq!(
        live.in_force(),
        before,
        "the text in force is the one the gesture began on"
    );
    // the value is not left half-applied: no note says otherwise, and the build in force still computes the default
    assert!(
        live.notes().iter().all(|n| n.code != "N017"),
        "nothing is noted as applied: {:?}",
        live.notes()
    );
    assert!(
        readout(&mut live).contains("RD -10"),
        "no param is left set: {}",
        readout(&mut live)
    );
}

/// Issue z5oDC1, first half: a refused (or ended) gesture of one place wiped another place's preview. The Rust page
/// holds one gesture's text at a time, and a second place writing first commits the gesture in flight as its own
/// edit: the first slider's previewed value stands as a committed edit, described against the text it began on, and
/// the second gesture proceeds over it. Nothing of either is wiped.
#[test]
fn a_second_slider_gesture_commits_the_first_preview_instead_of_wiping_it() {
    let mut live = open(TWO);
    let drawn = live.show(index_of(&live, "params"));
    let gain = node_with(&drawn, "data-slider", "gain");
    let other = node_with(&drawn, "data-slider", "other");
    let before = live.in_force();
    // gain's drag previews 1.2, in force, its gesture holding the text it began on
    live.event(&ev(gain, event::INPUT, "1.2"));
    assert!(live.in_force().contains("param(1.2, in: 0.0...2.0"));
    // other's gesture begins: gain's preview is committed as its own edit, not wiped
    let reply = live.event(&ev(other, event::INPUT, "3.0"));
    let gain_commit = reply
        .commit
        .expect("the preview in flight is committed as its own edit");
    let with_gain = apply_commit(&before, &gain_commit);
    assert!(
        with_gain.contains("param(1.2, in: 0.0...2.0") && with_gain.contains("param(1.0, in: 0.0...9.0"),
        "gain's preview landed as one edit, other's literal untouched: {with_gain}"
    );
    assert_eq!(
        live.in_force(),
        with_gain.replace("param(1.0, in: 0.0...9.0)", "param(3.0, in: 0.0...9.0)"),
        "other's preview is in force over the committed text"
    );
    // gain's release ends other's gesture in flight: other's preview is committed as its own edit (gain's value was
    // already committed when other's gesture began, so gain is written nothing new)
    let last = live.event(&ev(gain, event::CHANGE_VALUE, "1.2"));
    let other_commit = last.commit.expect("other's preview in flight is committed");
    let final_text = apply_commit(&with_gain, &other_commit);
    assert!(
        final_text.contains("param(1.2, in: 0.0...2.0") && final_text.contains("param(3.0, in: 0.0...9.0"),
        "both values stand, each committed once: {final_text}"
    );
    assert_eq!(live.in_force(), final_text);
}

// ---- Ld3Wck: an edit drops set params that depend on each other ----

const DEPENDENT: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: base) }
  fn step(st: inout State, p: Dev) {}
}

let a = param(5.0, in: 0.0...10.0)
let b = param(4.0, in: 0.0...8.0)
let base: f64 = a.value * b.value
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("RD v {st.v:.1} base {base:.1}")]) }
}
"#;

/// Issue Ld3Wck: an Apply dropped set params that depend on each other (b was retried before a was back, and dropped
/// to its default; h, declared only under b's value, was lost with it). The Rust page writes a drag's value into the
/// text as it is made, and a rebuild builds on the whole param set at once (`try_text` hands every set param to one
/// build), so there is no per-param retry order to drop in: a build-time constant that reads both params rebuilds
/// with both, and an edit put in force keeps both.
#[test]
fn an_edit_leaves_two_params_a_build_time_constant_reads_set() {
    let mut live = open(DEPENDENT);
    assert!(readout(&mut live).contains("base 20.0"), "5 * 4");
    // set a to its max, then b: each is a build-time param, so each set rebuilds the Program
    let drawn = live.show(index_of(&live, "params"));
    let a = node_with(&drawn, "data-slider", "a");
    let b = node_with(&drawn, "data-slider", "b");
    for (node, v) in [(a, "10"), (b, "8")] {
        live.event(&ev(node, event::INPUT, v));
        live.event(&ev(node, event::CHANGE_VALUE, v));
    }
    assert!(
        readout(&mut live).contains("base 80.0"),
        "a 10 and b 8 are both set: {}",
        readout(&mut live)
    );
    // an edit put in force, against the text in force: it keeps both params, whichever order the build takes them in
    let edited = live.in_force().replace("base {base:.1}", "base {base:.2}");
    live.retext(&edited).expect("the edit lands");
    assert_eq!(live.in_force(), edited);
    assert!(
        readout(&mut live).contains("base 80.00"),
        "both params survive the edit: {}",
        readout(&mut live)
    );
}

// ---- TGDSXf: a conditional param cannot be switched off once it has appeared ----

/// Issue TGDSXf: a conditional param could not be switched off once it appeared (setting `mode` back refused with
/// "declares no param extra", because the run's build was handed params the text no longer declared). A Bench param
/// is an unconditional declaration: the only way one appears or goes is the text, and the Rust run hands a build only
/// the params the text declares, so an edit that takes a param out is a refusal at the live page (the sliders are no
/// longer the ones the run draws) with nothing moved — the run's params stay exactly the text's — and the edited text
/// opens as a new run with the slider gone and its sibling still settable. Nothing locks.
#[test]
fn a_param_edited_out_of_the_text_leaves_no_stale_slider_and_no_lock() {
    let mut live = open(TWO);
    let drawn = live.show(index_of(&live, "params"));
    let gain = node_with(&drawn, "data-slider", "gain");
    live.event(&ev(gain, event::INPUT, "1.5"));
    let reply = live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    let set_text = apply_commit(TWO, &reply.commit.expect("one edit"));
    assert!(set_text.contains("param(1.5, in: 0.0...2.0"));
    // an edit that takes `other` out: refused at the page in place, with nothing moved
    let edited = TWO
        .replace("let other = param(1.0, in: 0.0...9.0)\n", "")
        .replace(" other {other.value:.2}", "");
    let why = live
        .retext(&edited)
        .expect_err("the sliders are not the ones the run draws");
    assert!(why.contains("sliders"), "{why}");
    assert_eq!(
        live.in_force(),
        set_text,
        "the refusal moves nothing: the set value stands with the text it was set in"
    );
    assert!(readout(&mut live).contains("gain 1.50 other 1.00"));
    // the edited text opens as a new run: one slider, and the param left is still settable
    let mut fresh = open(&edited);
    let drawn = fresh.show(index_of(&fresh, "params"));
    assert!(
        drawn
            .iter()
            .all(|p| !matches!(p, Patch::Attr { value, .. } if value == "other")),
        "the param edited out has no slider: {drawn:?}"
    );
    let gain = node_with(&drawn, "data-slider", "gain");
    fresh.event(&ev(gain, event::INPUT, "0.25"));
    fresh.event(&ev(gain, event::CHANGE_VALUE, "0.25"));
    let i = index_of(&fresh, "readout");
    let text = fresh
        .show(i)
        .iter()
        .rev()
        .find_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("RD") => Some(text.clone()),
            _ => None,
        })
        .expect("a readout");
    assert!(text.contains("gain 0.25"), "the param left is still settable: {text}");
}

// ---- VKvMd1: a workbench file's build-time param reaches the page but not the build ----

const DIAL: &str = r#"bench 1
use view { Node, View, el, text }

export builder Dial {
  amount: Param<f64>,
}

record State {
  out reading: f64,
}

pub language Dial {
  fn clock(p: Dial) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Dial) -> State { return State(reading: p.amount.value) }
  fn step(st: inout State, p: Dial) {
    st.reading = p.amount.value
  }
}

pub ui Dial {
  fn face(st: State, p: Dial, v: View) -> Node { return el(.div, .(), [text("gain {p.amount.value:.2} st {st.reading:.2}")]) }
}
"#;

const PAGE: &str = r#"bench 1
use workbench { Workbench }
use dial { Dial }

let slider = param(0.5, in: 0.0...10.0)
let a = Dial().amount(slider)
pub let w = Workbench()
  .part(a)
  .show(.row(items: [(1, a.view.face), (1, .params)]))
"#;

/// Issue VKvMd1: a workbench file's build-time param reached the page's param set but not the build, because the
/// workbench file's rebuild ignored the params. On the Rust workbench page a slider's value is set in the composed
/// run and carried by every rebuild of the part it feeds (`rebuild_now_in` builds each changed part on the whole set),
/// so a part rebuilt on edited package files still builds on the set value: the readout reads it, not the default.
#[test]
fn a_workbench_files_param_reaches_a_part_rebuilt_on_edited_files() {
    let files = [RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: DIAL.into(),
    }];
    let mut lb = LiveBench::open("p.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = lb.show();
    let slider = node_with(&shown, "data-slider", "slider");
    // set the slider: a move, a frame, then the release
    lb.event(&ev(slider, event::INPUT, "3.5"));
    lb.frame(0.2);
    lb.event(&ev(slider, event::CHANGE_VALUE, "3.5"));
    let gain_text = |patches: &[Patch]| -> Vec<String> {
        patches
            .iter()
            .filter_map(|p| match p {
                Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("gain") => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let set = gain_text(&lb.show());
    assert!(
        !set.is_empty() && set.iter().all(|t| t.contains("gain 3.50")),
        "{set:?}"
    );
    lb.take_commits();
    // an edit of a package file rebuilds the part on it: `step` doubles the reading, so a frame after the edit shows
    // the new semantics — proof the build is new — and reads the set param if the rebuild carried it. The workbench
    // text is the one in force (the slider's release wrote its literal into it), unchanged.
    let text = lb.in_force().to_owned();
    assert!(
        text.contains("param(3.5, in: 0.0...10.0"),
        "the release wrote the text: {text}"
    );
    let edited = DIAL.replace("st.reading = p.amount.value\n", "st.reading = p.amount.value * 2.0\n");
    let files = [RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: edited.into(),
    }];
    lb.retext_files(&text, &files).expect("the edit lands");
    lb.frame(0.2);
    let after = gain_text(&lb.show());
    assert!(
        !after.is_empty() && after.iter().all(|t| t.contains("gain 3.50 st 7.00")),
        "the part rebuilt on the edit, and its new build reads the set param, not the default: {after:?}"
    );
    assert!(lb.take_commits().is_empty(), "a file edit alone commits no text");
}
