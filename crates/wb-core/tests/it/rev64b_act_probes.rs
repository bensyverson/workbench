//! Review probes for 73db3802 and 0914b56d (rev64b-act): an actions-only Live on every path, and the commit refusals.

use bench_check::MemorySources;
use wb_abi::Event;
use wb_core::live::Live;

const ACTIONS: &str = include_str!("../../../../scripts/bench-page-dogfood/kept/peg/peg.bench");
const LANGPLAY: &str = include_str!("../../../../scripts/bench-view-dogfood/kits/peg/packages/langplay/langplay.bench");

fn actions_only() -> Live {
    let text = format!(
        "{ACTIONS}\npub let many = Play()\n  .grammar(\"Seq <- (Number / Op / Group)*\")\n  .source(\"1 + 1\")\n"
    );
    let provider = MemorySources::new().with_package_files("langplay", &[("langplay.bench", LANGPLAY)]);
    Live::open_in("peg.bench", &text, provider).unwrap().unwrap()
}

#[test]
fn an_actions_only_live_survives_every_entry_point() {
    let mut l = actions_only();
    assert!(l.views().is_empty());
    for first in [0, 1, 5] {
        let _ = l.show(first);
    }
    let _ = l.resize(300.0, 200.0);
    let _ = l.tick();
    let _ = l.measured(&[]);
    let _ = l.take_request();
    let _ = l.take_gpu();
    let _ = l.devices();
    let _ = l.key_table();
    for kind in 0..40 {
        for node in [0u32, 1, 16_777_216, 16_777_300] {
            let ev = Event {
                node,
                target: node,
                kind,
                x: 3.0,
                y: 3.0,
                box_w: 10.0,
                box_h: 10.0,
                mods: 0,
                pointer: 1,
                value: String::new(),
                under: vec![node],
            };
            let _ = l.event(&ev);
        }
    }
    let _ = l.in_force();
    let _ = l.actions();
    let _ = l.action_slice("chosenSubtree", None);
}

fn listed_h012(commit: impl FnOnce(&mut wb_core::Session)) -> String {
    const DOC: &str = "bench 1\nfn one() -> int { return 1 }\n";
    let mut s = wb_core::Session::new();
    s.init();
    let u: Vec<u16> = DOC.encode_utf16().collect();
    s.load("a.bench", &u, 0.0);
    commit(&mut s);
    s.diagnostics()
        .into_iter()
        .find(|e| e.code == wb_core::TIMELINE_DROPPED)
        .expect("listed")
        .message
}

#[test]
fn a_refused_commit_is_not_blamed_on_the_timeline() {
    let stale = listed_h012(|s| {
        let two: Vec<u16> = "2".encode_utf16().collect();
        s.commit(&[program_edit(30, 1, two, 12345)], 0, 2.0);
    });
    assert!(!stale.contains("timeline moved"), "{stale}");
    let range = listed_h012(|s| {
        let two: Vec<u16> = "2".encode_utf16().collect();
        let h = wb_abi::text_hash("bench 1\nfn one() -> int { return 1 }\n".encode_utf16());
        s.commit(&[program_edit(9999, 1, two, h)], 0, 2.0);
    });
    assert!(!range.contains("timeline moved"), "{range}");
}

/// An edit of the Program, as a release hands it over.
fn program_edit(start: u32, del: u32, text: Vec<u16>, base_hash: u32) -> wb_abi::Commit {
    wb_abi::Commit {
        file: None,
        start,
        del,
        text,
        base_hash,
    }
}
