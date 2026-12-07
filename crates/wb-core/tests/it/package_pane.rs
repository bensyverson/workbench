//! The Run pane's package half: Presets (a package's examples, opened alone) and Tests (each case, pass or fail), drawn by the
//! run worker into the host the editor core placed (leaf GUsoRN).

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::chrome::package_pane::{Ask, PackagePane, PackageView, Preset, TestLine};

fn view() -> PackageView {
    PackageView {
        actions: Vec::new(),
        presets: vec![
            Preset {
                label: "optics".into(),
                pkg: 1,
                path: "one.bench".into(),
            },
            Preset {
                label: "optics".into(),
                pkg: 1,
                path: "two.bench".into(),
            },
        ],
        tests: vec![
            TestLine {
                label: "optics".into(),
                path: "one.bench".into(),
                refusal: false,
                pass: Some(true),
                detail: String::new(),
            },
            TestLine {
                label: "optics".into(),
                path: "bad.bench".into(),
                refusal: true,
                pass: Some(false),
                detail: "expected A002, the checker found nothing wrong".into(),
            },
            TestLine {
                label: "optics".into(),
                path: "later.bench".into(),
                refusal: false,
                pass: None,
                detail: String::new(),
            },
        ],
    }
}

fn press(node: u32) -> Event {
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
}

#[test]
fn presets_and_tests_are_drawn_and_nothing_is_drawn_with_no_package() {
    let mut p = PackagePane::new();
    assert!(p.draw(PackageView::default()).is_empty(), "no package, no section");
    let patches = p.draw(view());
    assert!(!patches.is_empty());
    let m = p.markup();
    assert!(m.contains("Presets"), "{m}");
    assert!(m.contains("one.bench") && m.contains("two.bench"), "{m}");
    assert!(m.contains("Tests"), "{m}");
    assert!(m.contains("pass") && m.contains("fail") && m.contains("running"), "{m}");
    assert!(m.contains("expected A002"), "a failed case says why: {m}");
    assert!(p.draw(view()).is_empty(), "the same state patches nothing");
}

#[test]
fn a_press_on_a_preset_asks_to_open_that_file_and_nothing_else_does() {
    let mut p = PackagePane::new();
    p.draw(view());
    let node = p.preset_node("optics", 1, "two.bench").expect("a button");
    assert_eq!(
        p.ask(&press(node)),
        Some(Ask::Open {
            label: "optics".into(),
            pkg: 1,
            path: "two.bench".into()
        })
    );
    assert_eq!(p.ask(&press(9_999_999)), None);
    let mut other = press(node);
    other.kind = event::INPUT;
    assert_eq!(p.ask(&other), None, "only a press opens");
}
