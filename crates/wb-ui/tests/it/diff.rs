//! The diff from the page's last tree to the next, as DOM patches by node id: only what changed,
//! matched by place and by `key`, and rebuilding the same DOM in a page that applies them as
//! web/dom.js does (`common::page`).

use crate::common::page::Page;
use wb_abi::Patch;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

const HOST: u32 = 1;

fn el(tag: &str) -> DomNode {
    DomNode::element(tag, false)
}
fn keyed(tag: &str, key: &str, text: &str) -> DomNode {
    let mut d = el(tag).with_kids(vec![DomNode::text(text)]);
    d.key = Some(key.to_owned());
    d
}
fn list(items: &[(&str, &str)]) -> DomNode {
    el("ul").with_kids(items.iter().map(|(k, t)| keyed("li", k, t)).collect())
}
fn plain_list(items: &[&str]) -> DomNode {
    el("ul").with_kids(
        items
            .iter()
            .map(|t| el("li").with_kids(vec![DomNode::text(t)]))
            .collect(),
    )
}

/// A view and the page it shows on, kept in step.
struct Rig {
    view: View,
    page: Page,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            view: View::new(HOST, VIEW_NODE_BASE, 1000),
            page: Page::new(HOST),
        }
    }
    /// Shows `d`, applies what the diff says, and checks the page holds `d`.
    fn show(&mut self, d: DomNode) -> Vec<Patch> {
        let want = d.markup();
        let patches = self.view.show(d).expect("fits");
        self.page.apply(&patches);
        assert_eq!(self.page.markup_of_children(HOST), want, "the page after {patches:?}");
        assert_eq!(self.view.dom().map(DomNode::markup).as_deref(), Some(want.as_str()));
        patches
    }
}

#[test]
fn a_first_tree_makes_every_node_under_the_host_and_the_page_holds_it() {
    let mut r = Rig::new();
    let d = el("div").with_attr("class", "a").with_kids(vec![
        DomNode::text("hi"),
        el("span").with_kids(vec![DomNode::text("there")]),
    ]);
    let patches = r.show(d);
    assert!(
        matches!(&patches[0], Patch::Create { id, parent: HOST, tag, .. } if *id == VIEW_NODE_BASE && tag == "div")
    );
    assert_eq!(
        patches
            .iter()
            .filter(|p| matches!(p, Patch::Create { .. } | Patch::TextNode { .. }))
            .count(),
        4
    );
    assert_eq!(r.page.count(), 5);
}

#[test]
fn the_same_tree_again_changes_nothing() {
    let mut r = Rig::new();
    let d = || el("div").with_attr("class", "a").with_kids(vec![DomNode::text("hi")]);
    r.show(d());
    assert_eq!(r.show(d()), vec![]);
}

#[test]
fn a_changed_attribute_or_text_is_one_patch_and_a_removed_attribute_another() {
    let mut r = Rig::new();
    r.show(
        el("p")
            .with_attr("class", "a")
            .with_attr("title", "t")
            .with_kids(vec![DomNode::text("one")]),
    );
    let id = VIEW_NODE_BASE;
    let patches = r.show(
        el("p")
            .with_attr("class", "b")
            .with_attr("title", "t")
            .with_kids(vec![DomNode::text("one")]),
    );
    assert_eq!(
        patches,
        vec![Patch::Attr {
            id,
            name: "class".into(),
            value: "b".into()
        }]
    );
    let patches = r.show(el("p").with_attr("class", "b").with_kids(vec![DomNode::text("two")]));
    assert_eq!(
        patches,
        vec![
            Patch::RemoveAttr {
                id,
                name: "title".into()
            },
            Patch::Text {
                id: id + 1,
                text: "two".into()
            }
        ]
    );
}

#[test]
fn a_property_is_patched_when_it_changes_and_left_alone_when_it_does_not() {
    let mut r = Rig::new();
    let input = |v: &str| {
        let mut d = el("input").with_attr("type", "text");
        d.props.insert("value".into(), v.into());
        d
    };
    r.show(input("a"));
    let id = VIEW_NODE_BASE;
    assert_eq!(r.page.props(id).get("value").map(String::as_str), Some("a"));
    assert_eq!(r.show(input("a")), vec![]);
    assert_eq!(
        r.show(input("b")),
        vec![Patch::Prop {
            id,
            name: "value".into(),
            value: "b".into()
        }]
    );
}

#[test]
fn a_node_that_grows_or_shrinks_at_its_end_makes_or_removes_one_node() {
    let mut r = Rig::new();
    r.show(plain_list(&["a", "b"]));
    let patches = r.show(plain_list(&["a", "b", "c"]));
    assert_eq!(
        patches.iter().filter(|p| matches!(p, Patch::Create { .. })).count(),
        1,
        "{patches:?}"
    );
    assert!(
        patches
            .iter()
            .all(|p| !matches!(p, Patch::Remove { .. } | Patch::Move { .. }))
    );
    let patches = r.show(plain_list(&["a", "b"]));
    assert_eq!(patches.len(), 1);
    assert!(matches!(patches[0], Patch::Remove { .. }));
}

#[test]
fn a_different_tag_is_a_new_node() {
    let mut r = Rig::new();
    r.show(el("div").with_kids(vec![el("b"), el("i")]));
    let patches = r.show(el("div").with_kids(vec![el("b"), el("em")]));
    assert!(patches.iter().any(|p| matches!(p, Patch::Remove { .. })));
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Create { tag, .. } | Patch::CreateBefore { tag, .. } if tag == "em"))
    );
    let patches = r.show(el("section").with_kids(vec![el("b"), el("em")]));
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Remove { id } if *id == VIEW_NODE_BASE)),
        "the root is replaced: {patches:?}"
    );
}

#[test]
fn text_and_elements_mix_as_siblings() {
    let mut r = Rig::new();
    r.show(el("p").with_kids(vec![
        DomNode::text("a "),
        el("b").with_kids(vec![DomNode::text("x")]),
        DomNode::text(" c"),
    ]));
    let patches = r.show(el("p").with_kids(vec![
        DomNode::text("a "),
        el("b").with_kids(vec![DomNode::text("y")]),
        DomNode::text(" d"),
    ]));
    assert_eq!(patches.len(), 2);
    assert!(patches.iter().all(|p| matches!(p, Patch::Text { .. })));
}

#[test]
fn keyed_children_keep_their_nodes_when_the_list_is_reordered_or_cut_in_the_middle() {
    let mut r = Rig::new();
    r.show(list(&[("a", "A"), ("b", "B"), ("c", "C"), ("d", "D")]));
    let ids = |r: &Rig| r.page.children(VIEW_NODE_BASE);
    let before = ids(&r);
    // c to the front: one move
    let patches = r.show(list(&[("c", "C"), ("a", "A"), ("b", "B"), ("d", "D")]));
    assert_eq!(
        patches,
        vec![Patch::Move {
            id: before[2],
            parent: VIEW_NODE_BASE,
            before: before[0]
        }]
    );
    assert_eq!(ids(&r), vec![before[2], before[0], before[1], before[3]]);
    // b removed from the middle: only its node goes, the others keep theirs and their text
    let patches = r.show(list(&[("c", "C"), ("a", "A"), ("d", "D")]));
    assert_eq!(patches.len(), 1, "{patches:?}");
    assert!(matches!(patches[0], Patch::Remove { id } if id == before[1]));
    assert_eq!(ids(&r), vec![before[2], before[0], before[3]]);
    // one inserted between: one node made, before the next
    let patches = r.show(list(&[("c", "C"), ("x", "X"), ("a", "A"), ("d", "D")]));
    assert_eq!(
        patches
            .iter()
            .filter(|p| matches!(p, Patch::CreateBefore { before, .. } if *before == ids(&r)[2]))
            .count(),
        1,
        "{patches:?}"
    );
    assert!(
        patches
            .iter()
            .all(|p| !matches!(p, Patch::Move { .. } | Patch::Remove { .. }))
    );
}

#[test]
fn an_unkeyed_list_that_loses_its_middle_patches_in_place_as_the_old_diff_did() {
    let mut r = Rig::new();
    r.show(plain_list(&["a", "b", "c"]));
    let patches = r.show(plain_list(&["a", "c"]));
    // positional: the second item's text changes, the last node goes
    assert_eq!(patches.len(), 2, "{patches:?}");
}

#[test]
fn a_reversal_of_keyed_children_moves_all_but_one() {
    let mut r = Rig::new();
    let items: Vec<(String, String)> = (0..6).map(|i| (format!("k{i}"), format!("t{i}"))).collect();
    let view = |v: &[(String, String)]| list(&v.iter().map(|(k, t)| (k.as_str(), t.as_str())).collect::<Vec<_>>());
    r.show(view(&items));
    let mut rev = items.clone();
    rev.reverse();
    let patches = r.show(view(&rev));
    assert_eq!(patches.iter().filter(|p| matches!(p, Patch::Move { .. })).count(), 5);
    assert_eq!(patches.len(), 5);
}

#[test]
fn a_node_asks_for_listeners_and_a_marked_box_once() {
    let mut r = Rig::new();
    let make = |kinds: Vec<u32>, boxed: bool| {
        let mut d = el("div");
        d.listens = kinds;
        d.mark_box = boxed;
        d
    };
    let patches = r.show(make(vec![event::POINTER_DOWN, event::ACTIVATE], true));
    let id = VIEW_NODE_BASE;
    assert!(patches.contains(&Patch::Listen {
        id,
        event: event::POINTER_DOWN
    }));
    assert!(patches.contains(&Patch::Listen {
        id,
        event: event::ACTIVATE
    }));
    assert!(patches.contains(&Patch::MarkBox { id }));
    assert_eq!(r.page.listens(id), vec![event::POINTER_DOWN, event::ACTIVATE]);
    assert!(r.page.boxed(id));
    assert_eq!(r.show(make(vec![event::POINTER_DOWN, event::ACTIVATE], true)), vec![]);
    let patches = r.show(make(
        vec![event::POINTER_DOWN, event::POINTER_UP, event::ACTIVATE],
        true,
    ));
    assert_eq!(
        patches,
        vec![Patch::Listen {
            id,
            event: event::POINTER_UP
        }]
    );
}

#[test]
fn ids_come_from_the_views_own_range_and_a_matched_node_keeps_its_id() {
    let mut r = Rig::new();
    r.show(plain_list(&["a", "b"]));
    let first = r.page.children(VIEW_NODE_BASE);
    r.show(plain_list(&["a", "b", "c"]));
    assert_eq!(&r.page.children(VIEW_NODE_BASE)[..2], &first[..]);
    assert!(r.page.children(VIEW_NODE_BASE).iter().all(|i| *i >= VIEW_NODE_BASE));
}

#[test]
fn a_range_that_runs_out_clears_the_view_and_starts_again() {
    let mut view = View::new(HOST, 5000, 12);
    let mut page = Page::new(HOST);
    let mut shown = 0;
    for i in 0..20 {
        // the root's tag changes each time, so every render makes its nodes again
        let mut d = plain_list(&["a", "b"]);
        d.kind = wb_ui::dom::Kind::Element {
            tag: if i % 2 == 0 { "ul" } else { "ol" }.into(),
            svg: false,
        };
        let want = d.markup();
        let patches = view.show(d).expect("fits");
        if patches.iter().any(|p| matches!(p, Patch::Clear { id: HOST })) {
            shown += 1;
        }
        page.apply(&patches);
        assert_eq!(page.markup_of_children(HOST), want);
    }
    assert!(shown >= 1, "the 12 ids ran out and the view was cleared and rebuilt");
}

/// A deterministic generator, so the property test is the same on every run.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn random_tree(g: &mut Lcg, depth: u32) -> DomNode {
    const TAGS: [&str; 3] = ["div", "span", "li"];
    let mut d = el(TAGS[g.next(3) as usize]);
    for name in ["a", "b", "c"] {
        if g.next(3) == 0 {
            d = d.with_attr(name, &g.next(3).to_string());
        }
    }
    if g.next(4) == 0 {
        d.props.insert("value".into(), g.next(3).to_string());
    }
    if g.next(3) == 0 {
        d.listens = [event::ACTIVATE, event::POINTER_DOWN]
            .into_iter()
            .filter(|_| g.next(2) == 0)
            .collect();
        d.listens.sort_unstable();
    }
    if depth > 0 {
        let n = g.next(6);
        let mut kids: Vec<DomNode> = Vec::new();
        let mut used = Vec::new();
        for _ in 0..n {
            if g.next(4) == 0 {
                kids.push(DomNode::text(&format!("t{}", g.next(3))));
                continue;
            }
            let mut k = random_tree(g, depth - 1);
            if g.next(2) == 0 {
                let key = g.next(8);
                if !used.contains(&key) {
                    used.push(key);
                    k.key = Some(key.to_string());
                }
            }
            kids.push(k);
        }
        d.kids = kids;
    }
    d
}

#[test]
fn any_two_trees_diff_to_patches_that_rebuild_the_second() {
    let mut g = Lcg(7);
    for round in 0..400 {
        let mut r = Rig::new();
        let a = random_tree(&mut g, 3);
        r.show(a);
        // a few edits in a row, each applied to the page before the next diff
        for _ in 0..3 {
            let b = random_tree(&mut g, 3);
            r.show(b);
        }
        assert!(r.page.count() > 1, "round {round}");
    }
}

#[test]
fn reset_empties_the_host_and_forgets_the_tree() {
    let mut r = Rig::new();
    r.show(plain_list(&["a"]));
    let patches = r.view.reset();
    assert_eq!(patches, vec![Patch::Clear { id: HOST }]);
    r.page.apply(&patches);
    assert_eq!(r.page.count(), 1);
    assert!(r.view.dom().is_none());
    // a view shown again after a reset starts its ids again
    let patches = r.view.show(plain_list(&["a"])).expect("fits");
    r.page.apply(&patches);
    assert_eq!(r.page.children(HOST), vec![VIEW_NODE_BASE]);
}
