//! The script a single Program's live run is held to on each engine (leaf vQIVVL): what the page sees of the FM voice
//! bank (its views, a key's sound, a param slider's preview heard in the blocks after it, the commit, the hashes) and of
//! a Grip's drag in Lens Bench (the preview's redraw, the one literal committed). Shared by path with bench-wasm-check,
//! which plays it on the real compiled engine (`live-program`); the native tests play it on a refusing backend.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const FM_BANK: &str = include_str!("../../../../web/test/fixtures/fm.bench");

/// The FM voice bank with a view of its own that binds a range slider to the `ratio` param.
pub fn fm() -> String {
    FM_BANK
        .replace("use view\n", "use view { Node, View, el, bind }\n")
        .replace(
            "pub ui Fm {\n",
            "pub ui Fm {\n  /// Tune\n  /// The ratio.\n  fn tune(st: State, p: Fm, v: View) -> Node { return el(.input, .(kind: .range, on: bind(p.ratio.value), min: 0.25, max: 8.0, step: 0.25), []) }\n",
        )
}

pub const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn ev(node: u32, kind: u32, value: &str, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: value.to_owned(),
        under: vec![],
    }
}

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// The first node made with `attr` set to `value`.
fn node_with(patches: &[Patch], attr: &str, value: &str) -> Option<u32> {
    patches.iter().find_map(|p| match p {
        Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
        _ => None,
    })
}

/// The run's hashes so far, one line each (`-` where the page's run, which hashes at checkpoints, kept none).
fn hashes(live: &Live) -> String {
    live.hashes()
        .iter()
        .map(|h| {
            format!(
                "{} {}\n",
                h.t.text(),
                h.hash.as_ref().map_or("-".to_string(), wb_run::hex)
            )
        })
        .collect()
}

/// The audio blocks' samples, bit for bit.
fn samples(live: &mut Live, blocks: usize) -> String {
    live.pull_audio(blocks)
        .iter()
        .flat_map(|b| b.channels.iter().flatten().map(|x| format!("{:08x}", x.to_bits())))
        .collect::<Vec<_>>()
        .join(",")
}

/// What the page sees of the FM voice bank: its views, a key's sound, a param slider's preview (heard in the blocks
/// after it) and its commit, and the hashes.
pub fn fm_transcript(live: &mut Live) -> String {
    let mut out = String::new();
    let drawn = live.show(0);
    out.push_str(&format!("shown {}\n", texts(&drawn)));
    let range = node_with(&drawn, "type", "range").expect("the ratio's slider");
    live.event(&ev(0, event::GESTURE, "", [0.0, 0.0]));
    live.event(&ev(0, event::MIDI, r#"{"t":0,"bytes":[144,69,100]}"#, [0.0, 0.0]));
    out.push_str(&format!("key {}\n", samples(live, 4)));
    live.event(&ev(range, event::INPUT, "4", [0.0, 0.0]));
    let tick = live.tick();
    out.push_str(&format!(
        "preview {} in force {}\n",
        texts(&tick.patches),
        live.in_force() != fm()
    ));
    out.push_str(&format!("previewed {}\n", samples(live, 4)));
    let commit = live.event(&ev(range, event::CHANGE_VALUE, "4", [0.0, 0.0])).commit;
    let commit = commit
        .or_else(|| live.tick().commit)
        .expect("a slider's release commits");
    out.push_str(&format!(
        "commit {} {} {}\n",
        commit.start,
        commit.del,
        String::from_utf16_lossy(&commit.text)
    ));
    out.push_str(&hashes(live));
    out
}

/// What the page sees of a Grip's drag in Lens Bench: the views, the preview's redraw and the one literal committed.
pub fn grip_transcript(live: &mut Live) -> String {
    let drawn = live.show(0);
    let handle = drawn
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("a Grip's handle");
    let mut out = format!("shown {}\n", texts(&drawn));
    live.event(&ev(handle, event::POINTER_DOWN, "", [400.0, 500.0]));
    live.event(&ev(handle, event::POINTER_MOVE, "", [500.0, 500.0]));
    out.push_str(&format!("preview {}\n", texts(&live.tick().patches)));
    let commit = live
        .event(&ev(handle, event::POINTER_UP, "", [500.0, 500.0]))
        .commit
        .expect("a release commits");
    out.push_str(&format!(
        "commit {} {} {}\n",
        commit.start,
        commit.del,
        String::from_utf16_lossy(&commit.text)
    ));
    out.push_str(&hashes(live));
    out
}
