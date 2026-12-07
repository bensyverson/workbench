//! A panel among the live entries (leaf p8UBsO): the chooser offers it, the widths it needs are asked of the page
//! in one request a frame, and it is drawn only once an answer carried the strings it waits for.

use bench_check::UiEntryKind;
use wb_abi::schema::event;
use wb_abi::{MeasureAnswer, MeasureJob, Patch, Request};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn open() -> Live {
    Live::open("lens.bench", LENS).expect("opens").expect("has views")
}

fn panel_index(live: &Live) -> usize {
    live.views()
        .iter()
        .position(|v| v.kind == UiEntryKind::Panel)
        .expect("the file declares a panel")
}

/// What the page says to an ask: 5.5 px a character, as a browser narrower than the monospace bound does.
fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

fn texts(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Shows the panel and answers every ask until it draws; the patches that drew it, and how many asks it took.
fn drawn(live: &mut Live) -> (Vec<Patch>, usize) {
    let i = panel_index(live);
    let first = live.show(i);
    assert!(
        texts(&first).iter().all(|t| *t != "focal length"),
        "nothing is drawn before the widths are in"
    );
    assert!(live.take_request().is_none(), "a panel with no size yet asks nothing");
    // the page reports the host's size once it is laid out
    assert!(live.resize(300.0, 220.0).is_empty(), "it waits for widths");
    let mut asks = 0;
    while let Some(request) = live.take_request() {
        asks += 1;
        assert!(asks < 20, "the panel keeps waiting");
        let patches = live.measured(&answer_of(&request)).expect("a readable answer");
        if !patches.is_empty() {
            return (patches, asks);
        }
    }
    panic!("the panel never drew");
}

#[test]
fn the_panel_is_listed_after_the_views() {
    let live = open();
    let kinds: Vec<(&str, UiEntryKind)> = live.views().iter().map(|v| (v.name.as_str(), v.kind)).collect();
    assert_eq!(
        kinds,
        [
            ("crossSection", UiEntryKind::View),
            ("spots", UiEntryKind::View),
            ("prescription", UiEntryKind::Panel),
            ("chartImage", UiEntryKind::View)
        ]
    );
}

#[test]
fn the_prescription_panel_draws_once_the_page_has_measured_its_strings() {
    let mut live = open();
    let (patches, asks) = drawn(&mut live);
    assert!((1..=4).contains(&asks), "a panel settles in a few asks: {asks}");
    let shown = texts(&patches);
    assert!(shown.contains(&"Prescription"), "{shown:?}");
    assert!(shown.contains(&"focal length"), "{shown:?}");
}

#[test]
fn a_stale_answer_draws_nothing_and_asks_again_for_nothing() {
    let mut live = open();
    live.show(panel_index(&live));
    live.resize(300.0, 220.0);
    let request = live.take_request().expect("the first ask");
    assert!(live.take_request().is_none(), "one ask in flight at a time");
    let mut stale = answer_of(&request);
    stale[8] ^= 0xFF; // the job's tag
    assert_eq!(live.measured(&stale).expect("readable").len(), 0);
    assert!(
        live.take_request().is_none(),
        "a stale answer burns no round and asks nothing"
    );
    // the right answer is still taken after the stale one
    let patches = live.measured(&answer_of(&request)).expect("readable");
    assert!(!patches.is_empty() || live.take_request().is_some());
}

#[test]
fn a_view_asks_nothing() {
    let mut live = open();
    live.show(0);
    assert!(live.take_request().is_none());
}

#[test]
fn showing_the_views_again_draws_the_view_beside_the_panel_and_asks_for_nothing() {
    let mut live = open();
    let (_, _) = drawn(&mut live);
    let patches = live.show(0);
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Create { tag, .. } if tag == "polyline"))
    );
    assert!(live.take_request().is_none());
}

#[test]
fn a_resized_host_solves_again_and_a_zero_sized_one_leaves_what_is_there() {
    let mut live = open();
    let (_, _) = drawn(&mut live);
    assert!(live.resize(0.0, 0.0).is_empty(), "no size, no drawing");
    let patches = live.resize(240.0, 200.0);
    // the widths are all in, so a new size draws at once (the diff against what the page holds)
    assert!(!patches.is_empty());
    assert!(live.take_request().is_none());
}

const HOST_CSS: &str = include_str!("../../../../web/host.css");

#[test]
fn the_stylesheet_holds_the_panels_static_style_and_every_color_the_panel_draws_with() {
    assert!(
        HOST_CSS.contains(&wb_ui::panel_draw::panel_style()),
        "web/host.css holds panel_style() verbatim: paste the function's output after a change to it"
    );
    for name in ["paper", "ink", "dim", "hair", "shade", "accent", "good", "warn", "bad"] {
        assert!(
            HOST_CSS.contains(&format!("--panel-{name}:")),
            "the theme defines --panel-{name}"
        );
    }
    let dark = &HOST_CSS[HOST_CSS.find("prefers-color-scheme: dark").expect("a dark theme")..];
    assert!(dark.contains("--panel-good:"), "the dark theme sets the tones too");
}

fn click(node: u32) -> wb_abi::Event {
    wb_abi::Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: vec![],
    }
}

fn pointer_down(node: u32) -> wb_abi::Event {
    wb_abi::Event {
        kind: event::POINTER_DOWN,
        ..click(node)
    }
}

/// The nodes that hear a click, in creation order.
fn clickable(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::ACTIVATE => Some(*id),
            _ => None,
        })
        .collect()
}

fn shaded(patches: &[Patch]) -> usize {
    patches
        .iter()
        .filter(|p| matches!(p, Patch::Attr { name, value, .. } if name == "style" && value.contains("--panel-shade")))
        .count()
}

#[test]
fn a_click_on_a_row_plays_its_control_and_the_panel_shows_the_new_state() {
    let mut live = open();
    let (drawn, _) = drawn(&mut live);
    let rows = clickable(&drawn);
    assert!(rows.len() >= 3, "a row for each surface: {rows:?}");
    let row = rows[2];
    live.event(&pointer_down(row));
    let reply = live.event(&click(row));
    assert!(reply.commit.is_none(), "choosing a row writes nothing");
    assert!(
        shaded(&reply.patches) >= 1,
        "the chosen row is shaded and the one before is not: {:?}",
        reply.patches
    );
    // the same row again changes nothing the page holds
    live.event(&pointer_down(row));
    assert!(live.event(&click(row)).patches.is_empty());
}

#[test]
fn a_click_that_began_elsewhere_plays_nothing() {
    let mut live = open();
    let (drawn, _) = drawn(&mut live);
    let rows = clickable(&drawn);
    live.event(&pointer_down(rows[1]));
    assert!(live.event(&click(rows[2])).patches.is_empty());
}

fn style_px(style: &str, key: &str) -> Option<f64> {
    let at = style.find(&format!("{key}:"))?;
    style[at + key.len() + 1..].split("px").next()?.parse().ok()
}

#[test]
fn the_prescription_header_fits_a_260_px_pane_at_the_widths_a_browser_measures() {
    let mut live = open();
    live.show(panel_index(&live));
    live.resize(260.0, 220.0);
    let mut patches = vec![];
    while let Some(request) = live.take_request() {
        let Request::Measure { bytes, .. } = &request else {
            panic!("not a measure request")
        };
        let job = MeasureJob::decode(bytes).expect("a job");
        let widths = job.asks.iter().map(|a| a.text.chars().count() as f32 * 7.2).collect();
        patches.extend(
            live.measured(&MeasureAnswer { job: job.job, widths }.encode())
                .expect("readable"),
        );
    }
    let mut parent = std::collections::HashMap::new();
    let mut boxes = std::collections::HashMap::new();
    for p in &patches {
        match p {
            Patch::Create { id, parent: at, .. } | Patch::CreateBefore { id, parent: at, .. } => {
                parent.insert(*id, *at);
            }
            Patch::Attr { id, name, value } if name == "style" => {
                if let (Some(l), Some(w)) = (style_px(value, "left"), style_px(value, "width")) {
                    boxes.insert(*id, (l, w));
                }
            }
            _ => {}
        }
    }
    let mut spills = vec![];
    for (id, (l, w)) in &boxes {
        if let Some((_, pw)) = parent.get(id).and_then(|at| boxes.get(at))
            && l + w > pw + 0.5
        {
            spills.push((*id, *l, *w, *pw));
        }
    }
    assert!(spills.is_empty(), "boxes wider than their parent: {spills:?}");
}
