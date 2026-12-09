//! A panel in the page, end to end: Bench returns a `Box`, the kit reads it, solves it with the widths the
//! browser measured, draws it as nodes and patches it by identity. The panel is a survey's tally (a table that
//! scrolls, tabs, a slider, a meter): no game's, and no founding example's.

use crate::common;
use crate::common::page::Page;
use bench_check::Checked;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_abi::{MeasureAnswer, MeasureJob, Patch, Request};
use wb_panel::{Measure, SolvedBox, solve};
use wb_ui::controls::Control;
use wb_ui::dom::DomNode;
use wb_ui::measure::{Measurer, PANEL_FACE};
use wb_ui::node::GestureKind;
use wb_ui::panel::{Click, Outcome, Panel};
use wb_ui::panel_draw::Meta;
use wb_ui::panel_read::{BoxReader, PanelOptions, Read, SliderState};

const HOST: u32 = 7;
const CELL: (f64, f64) = (260.0, 180.0);

const SOURCE: &str = r#"bench 1
use view { Box, GridRow, Size, row, col, grid, gridRow, tabs, label, button, slider, meter, space, heading, badge, table, send, bind, play }

record Pick { node: int in 0...1000 }
record Level { value: f64 in 0...8 = 2.0 }
record Voices { value: int in 1...16 = 4 }
pub builder Cfg { size: [f64] }
pub language Cfg {
  fn init(p: Cfg) -> Pick { return Pick(node: 0) }
  fn step(st: inout Pick, p: Cfg, pick: [Pick max 4], level: [Level max 4], voices: [Voices max 4]) {}
}
pub ui Cfg {
  /// pick
  control pick = .record
  control level = .number(step: 0.5)
  control voices = .number()
}
pub let cfg = Cfg().size(1.0)

record Finding { code: String, text: String, at: int }

fn rows(items: [Finding]) -> [GridRow] {
  return items.map((f) => gridRow(.(key: "{f.at}", on: send(pick, Pick(node: f.at.clamped()))), [
    label(f.code, .(bold: true)),
    label(f.text, .(wrap: true)),
  ]))
}

fn tally(p: Cfg, items: [Finding]) -> Box {
  return col(.(pad: 8.0, gap: 4.0, height: .fill(weight: 1.0)), [
    heading("Survey", "{items.count} found"),
    tabs(.(height: .fill(weight: 1.0)), [
      ("open", table([("code", .px(n: 60.0)), ("message", .fill(weight: 1.0))], rows(items), "nothing open")),
      ("closed", label("none closed", .(color: .dim))),
    ]),
    slider(.(on: bind(p.size[0]))),
    meter(2.0, 0.0, 8.0, .(tone: .good)),
    row(.(gap: 6.0), [
      button("clear", .(on: send(pick, Pick(node: 0)), tone: .bad)),
      button("off", .(disabled: true)),
    ]),
  ])
}

fn items_a() -> [Finding] {
  var out: [Finding] = []
  for i in 0 ..< 14 { out.push(Finding(code: "N0{i}", text: "a value out of range number {i}", at: i)) }
  return out
}
fn items_b() -> [Finding] {
  var out = items_a()
  out[3] = Finding(code: "N03", text: "fixed", at: 3)
  return out
}

fn state_a() -> Box { return tally(cfg, items_a()) }
fn state_b() -> Box { return tally(cfg, items_b()) }
fn state_c() -> Box { return tally(cfg, [Finding(code: "X", text: "only one", at: 99)]) }
fn played() -> Box {
  return col(.(pad: 4.0), [slider(.(on: play(level, 3.5))), slider(.(on: play(voices, 6)))])
}
fn bad_props() -> Box { return col(.(), [label("x", .(gap: 4.0))]) }
fn tidy() -> Box { return col(.(pad: 4.0), [label("plain", .())]) }
fn badged() -> Box { return col(.(pad: 4.0), [badge("ok", .good), badge("stale", .warn)]) }
"#;

/// The browser's widths in the tests: narrower than the bound, 5.5 px a character.
fn browser_width(text: &str) -> f32 {
    text.chars().count() as f32 * 5.5
}

struct Widths;
impl Measure for Widths {
    fn width(&self, text: &str) -> f64 {
        f64::from(browser_width(text))
    }
    fn unmeasured(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}

struct Rig {
    ck: Checked,
    panel: Panel,
    page: Page,
    m: Measurer,
    /// Every ask the panel made, in order.
    asks: Vec<MeasureJob>,
    controls: Vec<Control>,
}

fn target_state(_: &str) -> Option<SliderState> {
    Some(SliderState {
        min: 0.0,
        max: 10.0,
        value: 4.0,
        step: Some(2.0),
    })
}

impl Rig {
    fn new() -> Rig {
        Rig {
            ck: common::checked(SOURCE),
            panel: Panel::new(HOST, VIEW_NODE_BASE, 100_000),
            page: Page::new(HOST),
            m: Measurer::new(),
            asks: Vec::new(),
            controls: Vec::new(),
        }
    }

    fn read(&self, f: &str) -> Read {
        let opts = PanelOptions {
            controls: &self.controls,
            target_of: Some(&target_state),
        };
        BoxReader::new(&self.ck)
            .read(&common::run(&self.ck, f), &opts)
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// The page answers the ask in flight, with the browser's widths.
    fn answer(&mut self, job: &MeasureJob) {
        let answer = MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| browser_width(&a.text)).collect(),
        };
        assert_eq!(self.m.answer(&answer.encode()), Ok(true));
    }

    /// Applies an outcome's patches to the page, and checks the page holds what the panel says it does.
    fn apply(&mut self, outcome: &Outcome) {
        let patches = match outcome {
            Outcome::Drawn(p) => p,
            Outcome::Failed { patches, .. } => patches,
            _ => return,
        };
        self.page.apply(patches);
        let held = self.panel.view().dom().map(DomNode::markup).unwrap_or_default();
        assert_eq!(
            self.page.markup_of_children(HOST),
            held,
            "the page holds what the panel says"
        );
    }

    /// Renders `f`, and answers every ask until it draws. Returns the patches of the render that drew, and how
    /// many rounds of waiting it took.
    fn show(&mut self, f: &str) -> (Vec<Patch>, usize) {
        let read = self.read(f);
        let mut outcome = self.panel.render(read, CELL, &mut self.m);
        let mut rounds = 0;
        loop {
            match outcome {
                Outcome::Waiting => {
                    rounds += 1;
                    assert!(rounds < 20, "the panel keeps waiting");
                    let Some(Request::Measure { bytes, .. }) = self.m.request() else {
                        panic!("a waiting panel asks");
                    };
                    let job = MeasureJob::decode(&bytes).expect("a job");
                    self.answer(&job);
                    self.asks.push(job);
                    outcome = self.panel.settle(&mut self.m);
                }
                Outcome::Drawn(p) => {
                    self.apply(&Outcome::Drawn(p.clone()));
                    return (p, rounds);
                }
                other => panic!("{other:?}"),
            }
        }
    }
}

fn find<'a>(n: &'a DomNode, f: &dyn Fn(&DomNode) -> bool) -> Option<&'a DomNode> {
    if f(n) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| find(k, f))
}

fn all<'a>(n: &'a DomNode, out: &mut Vec<&'a DomNode>) {
    out.push(n);
    for k in &n.kids {
        all(k, out);
    }
}

/// The element whose one child is the text `t`.
fn with_text<'a>(root: &'a DomNode, t: &str) -> &'a DomNode {
    find(root, &|n| {
        n.kids.len() == 1 && matches!(&n.kids[0].kind, wb_ui::dom::Kind::Text(x) if x == t)
    })
    .unwrap_or_else(|| panic!("no element holds {t:?}"))
}

fn style(n: &DomNode, name: &str) -> Option<String> {
    n.attrs.get("style")?.split(';').find_map(|p| {
        let (k, v) = p.split_once(':')?;
        (k == name).then(|| v.to_owned())
    })
}

fn px(n: f64) -> String {
    format!("{}px", bench_rt::fmt::js_f64(n))
}

/// Every solved box of the tree.
fn boxes(b: &SolvedBox) -> Vec<&SolvedBox> {
    let mut out = vec![b];
    for c in &b.children {
        out.extend(boxes(c));
    }
    out
}

#[test]
fn a_panel_draws_every_box_at_the_solvers_place_with_the_browsers_widths() {
    let mut r = Rig::new();
    let read = r.read("state_a");
    let node = read.node.clone();
    let (patches, rounds) = r.show("state_a");
    assert!(rounds <= 3, "a panel settles in a few asks: {rounds}");
    assert!(rounds >= 1, "the first draw waited for widths");
    assert!(!patches.is_empty());
    let solved = solve(&node, CELL.0, CELL.1, &Widths).expect("solves");
    assert!(solved.diagnostics.is_empty(), "{:?}", solved.diagnostics);
    let dom = r.panel.view().dom().expect("shown");
    // every line of text is its own element at the line's place, relative to its box
    let mut texts = 0;
    let mut stack = vec![(&solved.root, dom, (0.0, 0.0))];
    while let Some((b, d, at)) = stack.pop() {
        if style(d, "position").as_deref() == Some("sticky") {
            // a header row is in its grid's flow: its margin puts it at the solver's place
            assert_eq!(style(d, "margin-left"), Some(px(b.x - at.0)), "{}", b.path);
            assert_eq!(style(d, "left"), None);
        } else {
            assert_eq!(style(d, "left"), Some(px(b.x - at.0)), "{}", b.path);
            assert_eq!(style(d, "top"), Some(px(b.y - at.1)), "{}", b.path);
        }
        assert_eq!(style(d, "width"), Some(px(b.w)), "{}", b.path);
        assert_eq!(style(d, "height"), Some(px(b.h)), "{}", b.path);
        for l in b.lines.iter().flatten() {
            let span = with_text(d, &l.text);
            assert_eq!(style(span, "left"), Some(px(l.x - b.x)));
            assert_eq!(style(span, "top"), Some(px(l.y - b.y)));
            texts += 1;
        }
        // the box's children are the drawing's non-span elements, in order (tabs: after the strip's labels)
        let strip = b.strip.as_ref().map_or(0, Vec::len);
        let kids: Vec<&DomNode> = d
            .kids
            .iter()
            .filter(|k| k.tag() != Some("span") && k.key.as_deref() != Some("content"))
            .filter(|k| !k.key.as_deref().is_some_and(|key| key.starts_with("tab#")))
            .filter(|k| !matches!(k.key.as_deref(), Some("outline" | "fill")))
            .collect();
        assert_eq!(kids.len(), b.children.len(), "{} has {strip} labels", b.path);
        for (c, k) in b.children.iter().zip(kids) {
            stack.push((c, k, (b.x, b.y)));
        }
    }
    assert!(texts >= 12, "{texts} lines were drawn");
    // the browser's widths, not the bound: "Survey" is 6 characters
    let survey = boxes(&solved.root)
        .into_iter()
        .find(|b| b.text.as_deref() == Some("Survey"))
        .expect("heading");
    assert_eq!(survey.w, (6.0f64 * 5.5).ceil());
}

#[test]
fn nothing_is_patched_until_the_widths_are_in() {
    let mut r = Rig::new();
    let read = r.read("state_a");
    assert!(matches!(r.panel.render(read, CELL, &mut r.m), Outcome::Waiting));
    assert_eq!(r.page.count(), 1, "only the host: the page shows nothing yet");
    assert!(r.panel.view().dom().is_none());
    let Some(Request::Measure { bytes, .. }) = r.m.request() else {
        panic!("one ask");
    };
    let job = MeasureJob::decode(&bytes).expect("job");
    assert!(job.asks.iter().all(|a| a.face == PANEL_FACE));
    assert!(job.asks.iter().any(|a| a.text == "Survey"));
    // the second ask in the same frame is not made: one batched request
    assert!(r.m.request().is_none());
    // the strings it asks are the ones the solver needs: none twice
    let mut texts: Vec<&str> = job.asks.iter().map(|a| a.text.as_str()).collect();
    texts.sort_unstable();
    let before = texts.len();
    texts.dedup();
    assert_eq!(texts.len(), before);
}

#[test]
fn a_second_state_patches_only_what_changed() {
    let mut r = Rig::new();
    r.show("state_a");
    let ids = r.page.count();
    let asked = r.asks.len();
    // one finding's message changes: its words are new, so the panel asks for them, then patches
    let (patches, _) = r.show("state_b");
    assert!(r.asks.len() > asked, "the new text was measured");
    assert!(
        patches.iter().all(|p| !matches!(
            p,
            Patch::Create { .. }
                | Patch::CreateBefore { .. }
                | Patch::TextNode { .. }
                | Patch::Remove { .. }
                | Patch::Move { .. }
        )),
        "{patches:?}"
    );
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text == "fixed"))
    );
    assert!(patches.len() <= 8, "{} patches: {patches:?}", patches.len());
    assert_eq!(r.page.count(), ids, "no node was made or lost");
    // the same state again, every width cached: it draws at once, and sends nothing
    let read = r.read("state_b");
    match r.panel.render(read, CELL, &mut r.m) {
        Outcome::Drawn(p) => assert_eq!(p, vec![]),
        other => panic!("{other:?}"),
    }
    // and a state whose strings were all measured already draws at once, with no ask
    assert!(r.m.request().is_none());
}

#[test]
fn rows_keep_their_elements_by_key_when_one_is_added_or_removed() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let row = |dom: &DomNode, key: &str| {
        let mut v = Vec::new();
        all(dom, &mut v);
        v.into_iter().find(|n| n.key.as_deref() == Some(key)).map(|n| n.id)
    };
    let seven = row(dom, "gridRow:\"7\"").expect("row 7");
    // identity: a box's key, else its column in a gridRow, else its place among the unkeyed boxes of its type
    let mut v = Vec::new();
    all(dom, &mut v);
    let row7 = v.iter().find(|n| n.id == seven).expect("row 7's node");
    assert_eq!(
        row7.kids
            .iter()
            .map(|k| k.key.clone().unwrap_or_default())
            .collect::<Vec<_>>(),
        ["text@0", "text@1"]
    );
    assert_eq!(dom.key.as_deref(), Some("col"));
    let kinds: Vec<String> = dom.kids.iter().map(|k| k.key.clone().unwrap_or_default()).collect();
    assert_eq!(
        kinds,
        ["row#0", "tabs#0", "slider#0>\"cfg.size[0]\"", "meter#0", "row#1"]
    );
    r.show("state_c");
    assert_eq!(row(r.panel.view().dom().expect("shown"), "gridRow:\"7\""), None);
    // a state with the rows back keeps no element of the removed ones
    r.show("state_a");
    assert_ne!(row(r.panel.view().dom().expect("shown"), "gridRow:\"7\""), Some(seven));
}

#[test]
fn the_table_scrolls_with_a_gutter_and_its_header_row_sticks() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let mut v = Vec::new();
    all(dom, &mut v);
    let scrolling: Vec<&&DomNode> = v
        .iter()
        .filter(|n| style(n, "overflow-y").as_deref() == Some("auto"))
        .collect();
    assert_eq!(scrolling.len(), 1, "the table's column scrolls");
    let spacer = scrolling[0]
        .kids
        .iter()
        .find(|k| k.key.as_deref() == Some("content"))
        .expect("content spacer");
    assert_eq!(style(spacer, "width").as_deref(), Some("1px"));
    let header = v
        .iter()
        .find(|n| style(n, "position").as_deref() == Some("sticky"))
        .expect("a sticky header row");
    assert_eq!(style(header, "background").as_deref(), Some("var(--panel-paper)"));
    assert!(header.key.as_deref().is_some_and(|k| k.starts_with("gridRow")));
    assert_eq!(style(header, "z-index").as_deref(), Some("1"));
}

#[test]
fn a_slider_is_a_range_input_over_its_targets_range_and_value() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let input = find(dom, &|n| n.tag() == Some("input")).expect("a range input");
    assert_eq!(input.attrs.get("type").map(String::as_str), Some("range"));
    assert_eq!(input.attrs.get("min").map(String::as_str), Some("0"));
    assert_eq!(input.attrs.get("max").map(String::as_str), Some("10"));
    assert_eq!(input.attrs.get("step").map(String::as_str), Some("2"));
    assert_eq!(input.props.get("value").map(String::as_str), Some("4"));
    // it plays its gesture: the page forwards its input and change, and a press on it is nobody else's
    assert!(input.listens.contains(&event::INPUT) && input.listens.contains(&event::CHANGE_VALUE));
    assert_eq!(
        input.gestures.as_ref().and_then(|g| g.on.as_ref()).map(|g| g.kind),
        Some(GestureKind::Bind)
    );
    let id = input.id;
    assert!(matches!(r.panel.meta_of(id), Some(Meta::Bind(_))));
    r.panel.down(id);
    assert!(matches!(r.panel.click(id, true), Click::Nothing));
    // a drag moves the value the state holds, and the element is the same one
    let ids = r.page.count();
    r.show("state_b");
    assert_eq!(r.page.count(), ids);
    let again = find(r.panel.view().dom().expect("shown"), &|n| n.tag() == Some("input")).expect("input");
    assert_eq!(again.id, id);
}

#[test]
fn a_slider_with_no_range_given_runs_from_0_to_1() {
    let ck = common::checked(SOURCE);
    let read = BoxReader::new(&ck)
        .read(&common::run(&ck, "state_a"), &PanelOptions::default())
        .expect("reads");
    let mut m = Measurer::monospace();
    let mut p = Panel::new(HOST, VIEW_NODE_BASE, 100_000);
    assert!(matches!(p.render(read, CELL, &mut m), Outcome::Drawn(_)));
    let input = find(p.view().dom().expect("shown"), &|n| n.tag() == Some("input")).expect("input");
    assert_eq!(input.attrs.get("max").map(String::as_str), Some("1"));
    assert_eq!(input.attrs.get("step").map(String::as_str), Some("any"));
}

#[test]
fn a_tab_choice_is_the_pages_own_and_survives_the_next_state() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let mut v = Vec::new();
    all(dom, &mut v);
    let labels: Vec<&&DomNode> = v
        .iter()
        .filter(|n| n.attrs.get("role").map(String::as_str) == Some("tab"))
        .collect();
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].attrs["aria-selected"], "true");
    let closed = labels[1].id;
    // a tab sends nothing: no gesture, only a choice
    assert!(labels[1].gestures.is_none());
    let hidden = |dom: &DomNode| {
        let mut v = Vec::new();
        all(dom, &mut v);
        v.into_iter()
            .filter(|n| style(n, "visibility").as_deref() == Some("hidden") && n.key.as_deref() != Some("content"))
            .count()
    };
    assert_eq!(hidden(dom), 1);
    r.panel.down(closed);
    let Click::Tab(patches) = r.panel.click(closed, true) else {
        panic!("a tab was chosen")
    };
    r.apply(&Outcome::Drawn(patches.clone()));
    assert!(patches.len() <= 8, "{patches:?}");
    assert!(patches.iter().all(|p| matches!(p, Patch::Attr { .. })), "{patches:?}");
    assert_eq!(r.panel.tabs().len(), 1);
    // the next state keeps the choice: the open pane is the hidden one now
    r.show("state_b");
    let dom = r.panel.view().dom().expect("shown");
    let mut v = Vec::new();
    all(dom, &mut v);
    let labels: Vec<&&DomNode> = v
        .iter()
        .filter(|n| n.attrs.get("role").map(String::as_str) == Some("tab"))
        .collect();
    assert_eq!(labels[1].attrs["aria-selected"], "true");
    assert_eq!(labels[1].id, closed, "the label is the same element");
}

#[test]
fn a_press_sends_the_boxs_gesture_only_when_it_began_there_and_a_disabled_box_stops_it() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let cell = with_text(dom, "N05").id;
    let (other, off, clear) = (
        with_text(dom, "N06").id,
        with_text(dom, "off").id,
        with_text(dom, "clear").id,
    );
    let row_id = {
        let mut v = Vec::new();
        all(dom, &mut v);
        v.into_iter()
            .find(|n| n.key.as_deref() == Some("gridRow:\"5\""))
            .expect("row")
            .id
    };
    assert!(cell != row_id);
    let row = cell;
    // a press and its click on the row's cell go to the row, the nearest box that sends
    r.panel.down(row);
    let Click::Press(g) = r.panel.click(row, true) else {
        panic!("a press")
    };
    assert_eq!(g.kind, GestureKind::Send);
    assert!(g.val.show().contains("{5}"), "{}", g.val.show());
    // a press that began on another box and moved here sends nothing
    r.panel.down(other);
    assert!(matches!(r.panel.click(row, true), Click::Nothing));
    // a click no pointer made (a key's) counts without a press
    assert!(matches!(r.panel.click(row, false), Click::Press(_)));
    // a disabled button sends nothing, and the box around it is not pressed through it
    assert!(matches!(
        r.panel.meta_of(r.panel.actor(off).expect("an actor")),
        Some(Meta::Off)
    ));
    r.panel.down(off);
    assert!(matches!(r.panel.click(off, true), Click::Nothing));
    // an enabled button sends its own gesture
    r.panel.down(clear);
    assert!(matches!(r.panel.click(clear, true), Click::Press(_)));
    // a box with a gesture listens for what the page must forward
    let node = r.panel.view().node(row_id).expect("row");
    assert_eq!(node.listens, vec![event::POINTER_DOWN, event::ACTIVATE]);
    assert_eq!(
        node.gestures.as_ref().and_then(|g| g.on.as_ref()).map(|g| g.kind),
        Some(GestureKind::Send)
    );
}

#[test]
fn holders_find_a_row_for_an_event_on_its_cell_as_a_render_views_do() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let cell = with_text(dom, "N02").id;
    let holders = r.panel.view().holders(cell);
    assert_eq!(holders.len(), 1);
    assert_eq!(holders[0].gestures.on.as_ref().map(|g| g.kind), Some(GestureKind::Send));
}

#[test]
fn the_views_badge_piece_draws_in_a_panel() {
    let mut r = Rig::new();
    r.show("badged");
    let dom = r.panel.view().dom().expect("shown");
    with_text(dom, "ok");
    with_text(dom, "stale");
}

#[test]
fn a_mistake_in_the_tree_draws_nothing_and_clears_what_was_shown() {
    let mut r = Rig::new();
    r.show("tidy");
    assert!(r.panel.view().dom().is_some());
    let read = r.read("bad_props");
    let mut outcome = r.panel.render(read, CELL, &mut r.m);
    while matches!(outcome, Outcome::Waiting) {
        let Some(Request::Measure { bytes, .. }) = r.m.request() else {
            panic!("an ask")
        };
        let job = MeasureJob::decode(&bytes).expect("job");
        r.answer(&job);
        outcome = r.panel.settle(&mut r.m);
    }
    let Outcome::Failed { diagnostics, patches } = &outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(diagnostics[0].code, "G002");
    assert!(patches.iter().any(|p| matches!(p, Patch::Clear { id } if *id == HOST)));
    r.apply(&outcome);
    assert!(r.panel.view().dom().is_none());
}

#[test]
fn the_cli_draws_at_once_with_the_monospace_bound() {
    let ck = common::checked(SOURCE);
    let read = BoxReader::new(&ck)
        .read(&common::run(&ck, "state_a"), &PanelOptions::default())
        .expect("reads");
    let mut m = Measurer::monospace();
    let mut p = Panel::new(HOST, VIEW_NODE_BASE, 100_000);
    let Outcome::Drawn(patches) = p.render(read, CELL, &mut m) else {
        panic!("drawn at once")
    };
    assert!(!patches.is_empty());
    assert!(m.request().is_none());
}

#[test]
fn an_element_with_no_size_keeps_what_is_on_the_page() {
    let mut r = Rig::new();
    r.show("tidy");
    let read = r.read("state_c");
    assert!(matches!(r.panel.render(read, (0.0, 0.0), &mut r.m), Outcome::Idle));
    assert!(r.panel.view().dom().is_some());
    // a size arrives: it solves
    assert!(matches!(r.panel.resize(CELL, &mut r.m), Outcome::Waiting));
}

#[test]
fn a_resize_solves_again_and_a_same_size_does_nothing() {
    let mut r = Rig::new();
    r.show("tidy");
    assert!(matches!(r.panel.resize(CELL, &mut r.m), Outcome::Idle));
    match r.panel.resize((300.0, 200.0), &mut r.m) {
        Outcome::Drawn(p) => assert!(
            p.iter()
                .any(|p| matches!(p, Patch::Attr { name, .. } if name == "style"))
        ),
        other => panic!("{other:?}"),
    }
}

/// A click while a new state waits for widths lands on what the page still shows: the old drawing.
#[test]
fn a_click_while_a_new_state_waits_sends_the_gesture_of_what_the_page_shows() {
    let mut r = Rig::new();
    r.show("state_a");
    let dom = r.panel.view().dom().expect("shown");
    let cell = with_text(dom, "N00").id;
    // the next state is read, and its widths are not in (it has a string never measured)
    let read = r.read("state_c");
    assert!(matches!(r.panel.render(read, CELL, &mut r.m), Outcome::Waiting));
    r.panel.down(cell);
    let Click::Press(g) = r.panel.click(cell, true) else {
        panic!("a press")
    };
    assert!(g.val.show().contains("{0}"), "sent {} for the row of N00", g.val.show());
}

/// A slider played by a Control takes its range, step and value from the Control's declaration, as a
/// native range input does in a render view (iItdV9): nothing is supplied by the host but the
/// declared Controls.
#[test]
fn a_played_slider_reads_its_range_step_and_value_from_its_control() {
    let ck = common::checked(SOURCE);
    let mut p = bench_eval::Program::build(&ck, bench_eval::Budget::default())
        .unwrap()
        .program;
    let names = ["level", "voices"];
    let controls: Vec<Control> = names
        .iter()
        .map(|n| {
            let d = p.control_decl(p.ui_items()[0].root, n).unwrap().unwrap();
            Control::read(&ck, &d).unwrap()
        })
        .collect();
    let opts = PanelOptions {
        controls: &controls,
        target_of: None,
    };
    let read = BoxReader::new(&ck)
        .read(&common::run(&ck, "played"), &opts)
        .expect("reads");
    let mut m = Measurer::monospace();
    let mut panel = Panel::new(HOST, VIEW_NODE_BASE, 100_000);
    assert!(matches!(panel.render(read, CELL, &mut m), Outcome::Drawn(_)));
    let mut inputs = Vec::new();
    fn walk<'a>(n: &'a DomNode, out: &mut Vec<&'a DomNode>) {
        if n.tag() == Some("input") {
            out.push(n);
        }
        n.kids.iter().for_each(|k| walk(k, out));
    }
    walk(panel.view().dom().expect("shown"), &mut inputs);
    let shown: Vec<_> = inputs
        .iter()
        .map(|i| {
            let a = |k: &str| i.attrs.get(k).cloned().unwrap_or_default();
            (
                a("min"),
                a("max"),
                a("step"),
                i.props.get("value").cloned().unwrap_or_default(),
            )
        })
        .collect();
    let s = |a: &str, b: &str, c: &str, d: &str| (a.to_owned(), b.to_owned(), c.to_owned(), d.to_owned());
    assert_eq!(
        shown,
        vec![s("0", "8", "0.5", "3.5"), s("1", "16", "1", "6")],
        "an f64 Control's declared step, and an int Control's whole one, each with the value it shows"
    );
}
