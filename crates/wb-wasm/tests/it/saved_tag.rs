//! The two download tag spaces of one instance (leaf VDY4Qr): with no run worker the editor core ran the job, so one
//! instance holds the editor Session and the run session, and `saved` answers for both. An action's save and the editor's
//! package download are both pending when the action's answer arrives: the answer must reach the action, and the package's
//! own answer must still find its pending entry (its zip re-offer when the extension is refused).

#![allow(
    unsafe_code,
    reason = "the tests are the page: they write into memory the exports handed out"
)]

use wb_abi::schema::{event, job_kind, save_outcome};
use wb_abi::{Doc, Event, Frame, Patch, Request, RunJob};
use wb_core::texts::{Open, PackageDoc};
use wb_wasm::page::*;

const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

const ACTIONS: &str = "pub ui Lens {
  /// Export CSV
  action exportCsv(st: State, p: Lens) -> Gives {
    var out = \"radius\\n\"
    for s in p.surface { out += \"{s.radius}\\n\" }
    return .text(name: \"lens.csv\", type: \"text/csv\", text: out)
  }
";

/// The program of wb-core's `session_actions` test: Lens Bench with one saving action.
fn lens_with_actions() -> String {
    let text = LENS.replacen("pub ui Lens {\n", ACTIONS, 1);
    text.replacen("{ Node, Box,", "{ Gives, Node, Box,", 1)
}

fn put_bytes(b: &[u8]) -> (*const u8, usize) {
    let p = wb_wasm::alloc(b.len().max(1));
    // SAFETY: `alloc` returned room for `b.len()` bytes.
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()) };
    (p, b.len())
}

fn frame_at(len: i32) -> Frame {
    assert!(len > 0, "a frame, got {len}");
    // SAFETY: the export just wrote `len` bytes at `frame_ptr()`.
    let bytes = unsafe { std::slice::from_raw_parts(wb_wasm::frame_ptr(), len as usize) };
    Frame::decode(bytes).expect("a well-formed frame")
}

fn downloads(f: &Frame) -> Vec<(String, u32)> {
    f.requests
        .iter()
        .filter_map(|r| match r {
            Request::Download { name, tag, .. } => Some((name.clone(), *tag)),
            _ => None,
        })
        .collect()
}

/// The id of the node whose `name` attribute is `value`, as the page finds a button from the drawn patches.
fn node_with_attr(f: &Frame, name: &str, value: &str) -> u32 {
    f.patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name: n, value: v } if n == name && v == value => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no node with {name}={value}"))
}

fn activate(node: u32) -> i32 {
    let mut out = Vec::new();
    Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
    .encode(&mut out);
    let (p, n) = put_bytes(&out);
    wb_wasm::live_event(p, n)
}

fn saved_with(tag: u32, outcome: u32, code: &str) -> i32 {
    let (p, n) = put_bytes(code.as_bytes());
    saved(tag, outcome, p, n)
}

#[test]
fn an_action_save_and_the_editors_package_download_answer_apart_when_both_are_pending() {
    // The chrome, then a package open, so the editor's Download package button has a bundle to give.
    let chrome = frame_at(wb_wasm::init());
    let package = PackageDoc {
        label: "lang".into(),
        files: vec![
            Doc {
                path: "wb-package.json".into(),
                bytes: format!("{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"files\": {{\"lang.bench\": \"{HASH}\"}}}}").into_bytes(),
            },
            Doc {
                path: "lang.bench".into(),
                bytes: b"bench 1\nlet pi = 3\n".to_vec(),
            },
        ],
    };
    let open = Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), "bench 1\n".into())),
        packages: vec![package],
    };
    let (p, n) = put_bytes(&open.encode());
    frame_at(wb_wasm::load_texts(p, n, 0.0));

    // Show the package's file, then ask for the package: the editor's first download.
    let picker = node_with_attr(&chrome, "aria-label", "File to show");
    frame_at(wb_wasm::event(picker, event::CHANGE, 2, 0.0));
    let button = node_with_attr(&chrome, "title", "Download the shown file's package as one bundle");
    let editor_tag = downloads(&frame_at(wb_wasm::event(button, event::CLICK, 0, 0.0)))[0].1;

    // With no run worker the job runs in this same instance: the action's save is pending beside the editor's download.
    let job = RunJob {
        job: 1,
        name: "lens.bench".into(),
        text: lens_with_actions(),
        step: 1,
        base_step: 0,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    let (p, n) = put_bytes(&job.encode());
    assert!(wb_wasm::run_job(p, n) > 0);
    let shown = frame_at(wb_wasm::live_show(0));
    let mut len = activate(node_with_attr(&shown, "data-wb-run-action", "0"));
    let mut action_tag = 0;
    for _ in 0..30 {
        if len > 0 {
            let d = downloads(&frame_at(len));
            if let Some((_, t)) = d.iter().find(|(name, _)| name == "lens.csv") {
                action_tag = *t;
                break;
            }
        }
        len = live_continue();
    }
    assert_ne!(action_tag, 0, "the action saved a file");

    // The page routes the action's answer through the same export (livesaved -> saved); then the package's own.
    let first = frame_at(saved_with(action_tag, save_outcome::SAVED, ""));
    assert!(
        first.patches.iter().any(
            |p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("saved lens.csv"))
        ),
        "the action's answer reached the action: {:?}",
        first.patches
    );
    let second = frame_at(saved_with(editor_tag, save_outcome::REFUSED, "rejected_extension"));
    assert!(
        downloads(&second)
            .iter()
            .any(|(name, _)| name == "lang.bundle.json.zip"),
        "the package's refused answer re-offered the package as a zip: {:?}",
        downloads(&second)
    );
}
