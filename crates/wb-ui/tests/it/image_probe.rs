//! Review probes for the image node (revi87): the page a sequence of renders leaves equals the page one fresh render
//! of the last tree makes, over reorders, removals, size changes and invalid images.

use crate::common::page::Page;
use std::rc::Rc;
use wb_abi::Patch;
use wb_abi::schema::VIEW_NODE_BASE;
use wb_ui::findings::misplaced;
use wb_ui::image::{MAX_PIXELS, judge};
use wb_ui::lower::Options;
use wb_ui::node::{Image, Node, Value};
use wb_ui::view::View;

const HOST: u32 = 1;

fn img(w: i64, h: i64, fill: u8, len: Option<usize>) -> Node {
    let n = len.unwrap_or((w.max(0) * h.max(0) * 4) as usize);
    Node::Image(Image {
        width: w,
        height: h,
        rgba: Rc::new(vec![fill; n]),
    })
}

fn keyed(key: &str, kid: Node) -> Node {
    Node::el("div", vec![("key", Value::Str(key.into()))], vec![kid])
}

fn dump(page: &Page, id: u32, out: &mut String) {
    out.push_str(page.markup(id).split('>').next().unwrap());
    if let Some((w, h, b)) = page.pixels(id) {
        out.push_str(&format!("[{w}x{h}:{:?}]", b.iter().map(|x| *x as u32).sum::<u32>()));
    }
    for k in page.children(id) {
        dump(page, k, out);
    }
}

fn shown(page: &Page) -> String {
    let mut s = String::new();
    for k in page.children(HOST) {
        dump(page, k, &mut s);
    }
    s
}

fn fresh(n: &Node) -> String {
    let mut v = View::new(HOST, VIEW_NODE_BASE, 1000);
    let mut p = Page::new(HOST);
    p.apply(&v.render(n, None, &Options::default()).expect("fits").patches);
    shown(&p)
}

fn run(seq: &[Node]) {
    let mut v = View::new(HOST, VIEW_NODE_BASE, 1000);
    let mut p = Page::new(HOST);
    for (i, n) in seq.iter().enumerate() {
        p.apply(&v.render(n, None, &Options::default()).expect("fits").patches);
        assert_eq!(shown(&p), fresh(n), "step {i}");
    }
}

fn list(items: &[(&str, u8)]) -> Node {
    Node::el(
        "div",
        vec![],
        items.iter().map(|(k, f)| keyed(k, img(2, 2, *f, None))).collect(),
    )
}

#[test]
fn keyed_images_reorder_remove_insert_match_a_fresh_render() {
    run(&[
        list(&[("a", 1), ("b", 2), ("c", 3)]),
        list(&[("c", 3), ("a", 1), ("b", 2)]),
        list(&[("c", 3), ("b", 9), ("a", 1)]),
        list(&[("b", 9), ("a", 1)]),
        list(&[("z", 7), ("b", 9), ("a", 4)]),
        list(&[]),
        list(&[("a", 1)]),
    ]);
}

#[test]
fn unkeyed_images_removed_from_the_middle_match_a_fresh_render() {
    let l = |fs: &[u8]| Node::el("div", vec![], fs.iter().map(|f| img(2, 2, *f, None)).collect());
    run(&[l(&[1, 2, 3]), l(&[1, 3]), l(&[3]), l(&[3, 4, 5]), l(&[])]);
}

#[test]
fn an_image_that_goes_invalid_and_back_matches_a_fresh_render() {
    let wrap = |i: Node| Node::el("div", vec![], vec![Node::text("x"), i]);
    run(&[
        wrap(img(2, 2, 5, None)),
        wrap(img(2, 2, 5, Some(15))), // bytes do not make the size: nothing drawn
        wrap(img(2, 2, 5, None)),
        wrap(img(2, 2, 6, None)),
        wrap(img(-1, 2, 0, Some(0))),
        wrap(img(0, 0, 0, Some(0))),
        wrap(img(3, 1, 8, None)),
        wrap(img(1, 3, 8, None)), // same bytes length and sum, other size
    ]);
}

#[test]
fn same_size_same_length_other_bytes_and_a_swapped_size_are_redrawn() {
    let mut v = View::new(HOST, VIEW_NODE_BASE, 1000);
    v.render(&img(4, 1, 1, None), None, &Options::default()).unwrap();
    let p = v
        .render(&img(1, 4, 1, None), None, &Options::default())
        .unwrap()
        .patches;
    assert!(
        p.iter().any(|p| matches!(
            p,
            Patch::Pixels {
                width: 1,
                height: 4,
                ..
            }
        )),
        "{p:?}"
    );
}

#[test]
fn two_images_in_a_view_both_draw() {
    let n = Node::el("div", vec![], vec![img(1, 1, 1, None), img(2, 1, 2, None)]);
    let mut v = View::new(HOST, VIEW_NODE_BASE, 1000);
    let p = v.render(&n, None, &Options::default()).unwrap().patches;
    let px: Vec<_> = p.iter().filter(|p| matches!(p, Patch::Pixels { .. })).collect();
    assert_eq!(px.len(), 2);
    run(&[n]);
}

#[test]
fn the_size_edges_of_the_cap() {
    let ok = |w: i64, h: i64| {
        judge(&Image {
            width: w,
            height: h,
            rgba: Rc::new(vec![0; (w * h * 4) as usize]),
        })
    };
    assert!(ok(1, 1).unwrap().is_some());
    assert!(ok(1, 1).unwrap().is_some());
    // the pixel cap alone no longer admits a thin image: a side is capped too (MAX_SIDE, leaf 4GB33m: browsers cap a
    // canvas side, and a canvas past it draws nothing)
    assert!(ok(16_777_216, 1).is_err());
    assert!(ok(1, 16_777_216).is_err());
    assert!(ok(32767, 1).unwrap().is_some());
    assert!(ok(1, 32767).unwrap().is_some());
    assert!(ok(32768, 1).is_err());
    assert!(ok(4096, 4096).unwrap().is_some());
    let empty = |w: i64, h: i64| {
        judge(&Image {
            width: w,
            height: h,
            rgba: Rc::new(vec![]),
        })
    };
    for (w, h) in [
        (i64::MAX, 0),
        (0, i64::MAX),
        (i64::MAX, i64::MAX),
        (i64::MIN, 0),
        (0, -1),
        (i64::MAX, 1),
        (1 << 32, 1 << 32),
        (1 << 31, 3),
    ] {
        let _ = empty(w, h); // must not panic or overflow
    }
    assert!(empty(i64::MAX, 0).unwrap().is_none());
    assert!(empty(i64::MAX, i64::MAX).is_err());
    assert!(empty(1 << 32, 1).is_err());
    assert_eq!(MAX_PIXELS, 16_777_216);
    // and the checks that read a node
    assert!(
        misplaced(&Node::Image(Image {
            width: i64::MAX,
            height: i64::MAX,
            rgba: Rc::new(vec![])
        }))
        .len()
            == 1
    );
}
