//! A view over a fixture, end to end: Bench renders nodes, the kit lands, lowers and diffs them, and a
//! page that applies the patches shows the same DOM; a second state sends only what changed. Two
//! shapes that are not the founding examples: a framed cross-section whose y runs up, and a recursive
//! tree of any depth whose rows send a record.

use crate::common;
use crate::common::page::Page;
use bench_check::Checked;
use wb_abi::Patch;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::dom::DomNode;
use wb_ui::findings::Finding;
use wb_ui::lower::Options;
use wb_ui::node::{Extent, GestureKind, Node};
use wb_ui::read::{MAX_DEPTH, ReadError, Reader};
use wb_ui::view::{TooBig, View};

const HOST: u32 = 7;

use crate::common::fixture::SOURCE;

struct Rig {
    ck: Checked,
    view: View,
    page: Page,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            ck: common::checked(SOURCE),
            view: View::new(HOST, VIEW_NODE_BASE, 100_000),
            page: Page::new(HOST),
        }
    }
    fn node(&self, f: &str) -> Node {
        Reader::new(&self.ck)
            .node(&common::run(&self.ck, f))
            .unwrap_or_else(|e| panic!("{e:?}"))
    }
    /// Renders `f`'s nodes (landed in `extent` if given), applies the patches and checks the page holds what the view says it does.
    fn show(&mut self, f: &str, extent: Option<&str>) -> (Vec<Patch>, Vec<Finding>) {
        let n = self.node(f);
        let ext = extent.map(|e| Reader::new(&self.ck).extent(&common::run(&self.ck, e)).expect("extent"));
        let r = self.view.render(&n, ext.as_ref(), &Options::default()).expect("fits");
        self.page.apply(&r.patches);
        assert_eq!(
            self.page.markup_of_children(HOST),
            self.view.dom().expect("shown").markup(),
            "the page holds what the view says"
        );
        (r.patches, r.findings)
    }
}

fn find<'a>(n: &'a DomNode, tag: &str) -> Option<&'a DomNode> {
    if n.tag() == Some(tag) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| find(k, tag))
}

#[test]
fn a_recursive_tree_shows_and_a_second_state_sends_only_what_changed() {
    let mut r = Rig::new();
    let (first, findings) = r.show("tree_a", None);
    assert!(findings.is_empty(), "{findings:?}");
    let created = first
        .iter()
        .filter(|p| matches!(p, Patch::Create { .. } | Patch::CreateBefore { .. }))
        .count();
    // ul, li sum, span, ul, li term, span, ul, li factor, span, ul, li leaf, span, ul
    assert_eq!(created, 13);
    let sums = r.view.dom().map(DomNode::markup).expect("dom");
    // the row's click is a gesture on the span: it carries the mark a `hits: .marked` layer lets through, and the
    // page is asked to forward it
    assert!(sums.contains("<span wb-gesture=\"\">sum</span>"), "{sums}");
    assert!(
        first
            .iter()
            .any(|p| matches!(p, Patch::Listen { event: e, .. } if *e == event::ACTIVATE))
    );

    let (second, _) = r.show("tree_b", None);
    // one row made (key 3, before key 1's), one label changed; nothing else, and no node moved or removed
    let made = second
        .iter()
        .filter(|p| matches!(p, Patch::CreateBefore { .. }))
        .count();
    assert_eq!(made, 1, "{second:?}");
    assert!(
        second
            .iter()
            .any(|p| matches!(p, Patch::TextNode { text, .. } if text == "new"))
    );
    assert!(
        second
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text == "factor!"))
    );
    assert!(
        second
            .iter()
            .all(|p| !matches!(p, Patch::Remove { .. } | Patch::Move { .. })),
        "{second:?}"
    );
    assert!(
        second.len() < first.len() / 2,
        "{} against {}",
        second.len(),
        first.len()
    );
}

#[test]
fn a_framed_view_lands_with_y_up_and_a_moved_handle_changes_two_attributes_of_two_layers() {
    let mut r = Rig::new();
    let (_, findings) = r.show("section_a", Some("section_extent"));
    assert!(findings.is_empty(), "{findings:?}");
    let m = r.view.dom().map(DomNode::markup).expect("dom");
    assert!(m.contains(r#"viewBox="0 -10 100 20""#), "{m}");
    assert!(m.contains(r#"<g transform="scale(1 -1)"><line"#), "{m}");
    // y 4 is above the axis: with y up and a 20 tall extent, 30% from the top
    assert!(m.contains(r#"x="10%" y="30%""#), "{m}");
    let (second, _) = r.show("section_b", Some("section_extent"));
    // the circle's layer and the label's layer move in x; nothing else changes
    assert_eq!(second.len(), 2, "{second:?}");
    assert!(
        second
            .iter()
            .all(|p| matches!(p, Patch::Attr { name, .. } if name == "x"))
    );
}

#[test]
fn an_event_on_a_lifted_label_is_the_handles() {
    let mut r = Rig::new();
    r.show("section_a", Some("section_extent"));
    // the label "r" is a text element inside a layer of its own; the handle's g is in the frame layer
    let dom = r.view.dom().expect("dom");
    let label = {
        fn lifted_text(n: &DomNode) -> Option<&DomNode> {
            if n.tag() == Some("text")
                && n.kids
                    .iter()
                    .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == "r"))
            {
                return Some(n);
            }
            n.kids.iter().find_map(lifted_text)
        }
        lifted_text(dom).expect("label").id
    };
    let held = r.view.holders(label);
    assert_eq!(held.len(), 1);
    let on = held[0].gestures.on.as_ref().expect("on");
    assert_eq!(on.kind, GestureKind::Grip);
    // the holder is the handle's own node, in the geometry, whose listeners the wrapper copies
    let handle = r.view.node(held[0].id).expect("handle");
    assert_eq!(handle.tag(), Some("g"));
    assert!(!handle.listens.is_empty());
    // the free label (no handle around it) is held by nothing
    let axis = find(dom, "text").expect("a text");
    let free = if axis.id == label { None } else { Some(axis.id) };
    if let Some(id) = free {
        assert!(r.view.holders(id).is_empty() || id == label);
    }
}

#[test]
fn the_render_check_finds_a_misplaced_attribute_and_two_siblings_with_one_key() {
    let mut r = Rig::new();
    let (_, findings) = r.show("misplaced", None);
    let codes: Vec<&str> = findings.iter().map(|f| f.code).collect();
    assert!(codes.contains(&"W007") && codes.contains(&"G008"), "{findings:?}");
    assert!(
        findings
            .iter()
            .any(|f| f.message.contains("`cx` is not an attribute of `.rect`")),
        "{findings:?}"
    );
    // a well-placed tree has none
    let (_, none) = Rig::new().show("tree_a", None);
    assert!(none.is_empty());
}

#[test]
fn a_tree_deeper_than_the_limit_is_refused_and_one_inside_it_shows() {
    // a debug build's frames are large: the recursion over 300 levels wants more than a test thread's 2 MiB
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| {
            let r = Rig::new();
            let too_far = common::run(&r.ck, "deep_too_far");
            assert_eq!(Reader::new(&r.ck).node(&too_far).err(), Some(ReadError::TooDeep));
            let mut r = Rig::new();
            let (patches, _) = r.show("deep_ok", None);
            assert_eq!(
                patches.iter().filter(|p| matches!(p, Patch::Create { .. })).count(),
                200
            );
            const { assert!(MAX_DEPTH >= 200) };
        })
        .expect("spawn")
        .join()
        .expect("the deep tree's thread");
}

#[test]
fn a_tree_bigger_than_the_views_range_is_refused_and_leaves_the_page_alone() {
    let r = Rig::new();
    let mut view = View::new(HOST, VIEW_NODE_BASE, 5);
    let n = r.node("tree_a");
    let err = view.render(&n, None, &Options::default()).err();
    assert!(matches!(err, Some(TooBig { span: 5, .. })), "{err:?}");
    assert!(view.dom().is_none());
}

#[test]
fn an_extent_with_no_area_lands_nothing_and_says_so() {
    let mut r = Rig::new();
    let n = r.node("section_a");
    let flat = Extent {
        min: [0.0, 0.0],
        max: [0.0, 0.0],
        y_up: false,
        fit: Default::default(),
    };
    let out = r.view.render(&n, Some(&flat), &Options::default()).expect("fits");
    assert!(out.findings.iter().any(|f| f.code == "W007"), "{:?}", out.findings);
}
