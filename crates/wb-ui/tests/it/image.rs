//! The `image` node (`[image.node]`): read from a render, lowered to a canvas of the kit's own, and drawn through
//! one `Patch::Pixels` when its pixels are new. Two non-game pictures serve it besides an emulator's frame: a
//! reaction-diffusion heat map at 256 by 256 whose every pixel moves each frame, and a filter over a picture,
//! whose output only changes when its input does. The page is `common::page`.

use crate::common::{self, page::Page};
use std::rc::Rc;
use wb_abi::Patch;
use wb_abi::schema::VIEW_NODE_BASE;
use wb_ui::findings::misplaced;
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::{Image, Node};
use wb_ui::read::Reader;
use wb_ui::view::View;

const HOST: u32 = 1;

fn image(w: i64, h: i64, rgba: &Rc<Vec<u8>>) -> Node {
    Node::Image(Image {
        width: w,
        height: h,
        rgba: rgba.clone(),
    })
}

fn gradient(w: usize, h: usize, phase: u8) -> Rc<Vec<u8>> {
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&[(x as u8).wrapping_add(phase), y as u8, phase, 255]);
        }
    }
    Rc::new(px)
}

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
    fn show(&mut self, n: &Node) -> Vec<Patch> {
        let r = self.view.render(n, None, &Options::default()).expect("fits");
        self.page.apply(&r.patches);
        r.patches
    }
    fn canvas(&self) -> u32 {
        let c = self.view.canvases();
        assert!(c.is_empty(), "an image is no GPU canvas");
        let root = self.page.children(HOST)[0];
        let n = self.page.children(root);
        if n.is_empty() { root } else { n[0] }
    }
}

fn pixel_patches(ps: &[Patch]) -> Vec<&Patch> {
    ps.iter().filter(|p| matches!(p, Patch::Pixels { .. })).collect()
}

#[test]
fn an_image_node_is_read_from_a_programs_render() {
    let ck = common::checked(
        "bench 1
use view { Node, el, image }
fn pic() -> Node {
  var b = Bytes(count: 2 * 2 * 4)
  b.fill(7)
  b.setU32le(0, 0xff0000ff)
  return el(.div, .(), [image(2, 2, b)])
}
",
    );
    let v = common::run(&ck, "pic");
    let Node::El(div) = Reader::new(&ck).node(&v).expect("a node") else {
        panic!("a div")
    };
    let Node::Image(i) = &div.kids[0] else {
        panic!("an image")
    };
    assert_eq!((i.width, i.height), (2, 2));
    assert_eq!(&i.rgba[..8], &[0xff, 0, 0, 0xff, 7, 7, 7, 7]);
    assert_eq!(i.rgba.len(), 16);
}

#[test]
fn the_first_render_makes_a_canvas_of_the_images_size_and_draws_its_pixels_once() {
    let mut rig = Rig::new();
    let px = gradient(3, 2, 0);
    let patches = rig.show(&image(3, 2, &px));
    assert_eq!(pixel_patches(&patches).len(), 1, "{patches:?}");
    let id = rig.canvas();
    assert_eq!(
        rig.page.markup(id).split('>').next().unwrap(),
        r#"<canvas height="2" style="display:block;image-rendering:pixelated;max-width:100%;height:auto" width="3""#
    );
    assert_eq!(rig.page.pixels(id), Some(&(3, 2, px.to_vec())));
}

#[test]
fn a_patch_shares_the_nodes_bytes_and_copies_none() {
    let mut rig = Rig::new();
    let px = gradient(8, 8, 0);
    let patches = rig.show(&image(8, 8, &px));
    let Patch::Pixels { rgba, .. } = pixel_patches(&patches)[0] else {
        unreachable!()
    };
    assert!(Rc::ptr_eq(rgba, &px), "the patch holds the node's bytes");
}

#[test]
fn an_image_that_did_not_change_sends_no_pixels() {
    let mut rig = Rig::new();
    let px = gradient(16, 16, 3);
    rig.show(&image(16, 16, &px));
    let same = rig.show(&image(16, 16, &px));
    assert!(same.is_empty(), "{same:?}");
    // equal bytes in another buffer are not a change either: a view that rebuilds its picture each frame costs nothing
    let again = rig.show(&image(16, 16, &gradient(16, 16, 3)));
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn a_changed_pixel_sends_one_patch_and_nothing_else() {
    let mut rig = Rig::new();
    rig.show(&image(16, 16, &gradient(16, 16, 0)));
    let id = rig.canvas();
    let next = gradient(16, 16, 1);
    let patches = rig.show(&image(16, 16, &next));
    assert_eq!(patches.len(), 1, "{patches:?}");
    assert!(matches!(&patches[0], Patch::Pixels { id: i, .. } if *i == id));
    assert_eq!(rig.page.pixels(id).unwrap().2, next.to_vec());
}

#[test]
fn a_resized_image_resizes_the_canvas_before_it_draws() {
    let mut rig = Rig::new();
    rig.show(&image(4, 4, &gradient(4, 4, 0)));
    let id = rig.canvas();
    let patches = rig.show(&image(8, 2, &gradient(8, 2, 0)));
    let at = |f: fn(&Patch) -> bool| patches.iter().position(f).unwrap();
    // setting a canvas's width clears it, so the attributes come first
    assert!(
        at(|p| matches!(p, Patch::Attr { name, .. } if name == "width")) < at(|p| matches!(p, Patch::Pixels { .. }))
    );
    assert!(rig.page.markup(id).contains(r#"width="8""#));
    assert_eq!(rig.page.pixels(id).unwrap().0, 8);
}

#[test]
fn a_filter_over_a_picture_redraws_only_when_its_input_moves() {
    // the second non-game leg: an output derived from a held input, here inverted; unchanged input, no patch
    let invert = |src: &[u8]| -> Rc<Vec<u8>> {
        Rc::new(
            src.chunks(4)
                .flat_map(|p| [255 - p[0], 255 - p[1], 255 - p[2], p[3]])
                .collect(),
        )
    };
    let src = gradient(32, 32, 9);
    let mut rig = Rig::new();
    rig.show(&image(32, 32, &invert(&src)));
    assert!(rig.show(&image(32, 32, &invert(&src))).is_empty());
    let moved = gradient(32, 32, 10);
    assert_eq!(pixel_patches(&rig.show(&image(32, 32, &invert(&moved)))).len(), 1);
}

#[test]
fn a_heat_map_of_256_by_256_changing_every_frame_makes_one_patch_a_frame() {
    let mut rig = Rig::new();
    for frame in 0..5u8 {
        let patches = rig.show(&image(256, 256, &gradient(256, 256, frame)));
        let n = pixel_patches(&patches).len();
        assert_eq!(n, 1, "frame {frame}: {patches:?}");
    }
}

#[test]
fn an_image_in_an_svg_is_a_foreign_object_of_its_pixels() {
    let mut rig = Rig::new();
    let px = gradient(4, 3, 0);
    let svg = Node::el("svg", vec![], vec![image(4, 3, &px)]);
    rig.show(&svg);
    let root = rig.page.children(HOST)[0];
    let fo = rig.page.children(root)[0];
    let m = rig.page.markup(fo);
    assert!(
        m.starts_with(r#"<foreignObject height="3" width="4" x="0" y="0"><canvas"#),
        "{m}"
    );
}

#[test]
fn an_image_whose_bytes_are_not_its_size_draws_nothing_and_is_a_finding() {
    let short = Rc::new(vec![0u8; 15]);
    let n = Node::el("div", vec![], vec![image(2, 2, &short)]);
    let f = misplaced(&n);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].code, "W016");
    assert!(
        f[0].message.contains("16") && f[0].message.contains("15"),
        "{}",
        f[0].message
    );
    let mut rig = Rig::new();
    let patches = rig.show(&n);
    assert!(pixel_patches(&patches).is_empty());
    assert!(
        land(&n, None, &Options::default())
            .findings
            .iter()
            .any(|f| f.code == "W016")
    );
}

#[test]
fn a_negative_size_is_a_finding_and_draws_nothing() {
    let n = image(-1, 4, &Rc::new(Vec::new()));
    let f = misplaced(&n);
    assert_eq!(f.iter().map(|f| f.code).collect::<Vec<_>>(), ["W016"]);
    assert!(pixel_patches(&Rig::new().show(&n)).is_empty());
}

#[test]
fn an_image_past_the_size_cap_is_a_finding_and_draws_nothing() {
    let cap = wb_ui::image::MAX_PIXELS;
    assert_eq!(cap, 4096 * 4096);
    // 4096 by 4097: one row over, with the bytes its size says (zeroed, so the allocation is lazy)
    let big = Rc::new(vec![0u8; 4096 * 4097 * 4]);
    let n = image(4096, 4097, &big);
    let f = misplaced(&n);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].code, "W016");
    assert!(f[0].message.contains("16777216"), "{}", f[0].message);
    assert!(pixel_patches(&Rig::new().show(&n)).is_empty());
    // exactly the cap is fine
    let ok = Rc::new(vec![0u8; 4096 * 4096 * 4]);
    assert!(misplaced(&image(4096, 4096, &ok)).is_empty());
}

#[test]
fn an_empty_image_is_nothing_to_draw_and_no_finding() {
    let n = image(0, 0, &Rc::new(Vec::new()));
    assert!(misplaced(&n).is_empty());
    assert!(pixel_patches(&Rig::new().show(&n)).is_empty());
}

#[test]
fn a_framed_view_whose_root_is_an_image_says_so() {
    let n = image(1, 1, &Rc::new(vec![0; 4]));
    let extent = wb_ui::node::Extent {
        min: [0.0, 0.0],
        max: [1.0, 1.0],
        y_up: true,
        fit: Default::default(),
    };
    let l = land(&n, Some(&extent), &Options::default());
    assert!(
        l.findings.iter().any(|f| f.message.contains("an image")),
        "{:?}",
        l.findings
    );
}

/// The frame layer's markup of a framed view whose root holds `kids`, in a 0..8 by 0..6 frame.
fn framed(kids: Vec<Node>, y_up: bool) -> String {
    let extent = wb_ui::node::Extent {
        min: [0.0, 0.0],
        max: [8.0, 6.0],
        y_up,
        fit: Default::default(),
    };
    let mut rig = Rig::new();
    let n = Node::el("svg", vec![], kids);
    let r = rig.view.render(&n, Some(&extent), &Options::default()).expect("fits");
    rig.page.apply(&r.patches);
    let root = rig.page.children(HOST)[0];
    rig.page.markup(rig.page.children(root)[0])
}

#[test]
fn an_image_in_a_framed_view_is_a_foreign_object_at_the_frames_origin_in_frame_units() {
    let px = gradient(4, 3, 0);
    let m = framed(vec![image(4, 3, &px)], false);
    assert!(
        m.contains(r#"<foreignObject height="3" width="4" x="0" y="0"><canvas"#),
        "{m}"
    );
}

#[test]
fn an_image_in_a_frame_whose_y_runs_up_stands_upright_on_the_origin() {
    // the geometry is flipped, so the image is flipped back and spans y 0..3: its top row is the greatest y
    let px = gradient(4, 3, 0);
    let flipped = r#"<foreignObject height="3" transform="scale(1 -1)" width="4" x="0" y="-3"><canvas"#;
    let m = framed(vec![image(4, 3, &px)], true);
    assert!(m.contains(flipped), "{m}");
    // and inside a group, whose own transform places it, and between shapes, which keep their order
    let grouped = Node::el("g", vec![], vec![image(4, 3, &px)]);
    let m = framed(vec![Node::el("rect", vec![], vec![]), grouped], true);
    let (rect, at) = (m.find("<rect").expect(&m), m.find(flipped).expect(&m));
    assert!(rect < at, "{m}");
}

#[test]
fn a_side_past_the_side_cap_is_a_finding_that_names_the_side_and_the_cap() {
    // a canvas side past 32767 draws nothing in Firefox (documented, unmeasured here); Chrome stops at 65535
    assert_eq!(wb_ui::image::MAX_SIDE, 32767);
    for (w, h) in [(32768, 1), (1, 32768), (16_777_216, 1), (1, 16_777_216)] {
        let bytes = Rc::new(vec![0u8; (w * h * 4) as usize]);
        let f = misplaced(&image(w, h, &bytes));
        assert_eq!(f.len(), 1, "{w} by {h}: {f:?}");
        assert_eq!(f[0].code, "W016");
        assert!(
            f[0].message.contains(&w.to_string())
                && f[0].message.contains(&h.to_string())
                && f[0].message.contains("32767"),
            "{}",
            f[0].message
        );
        assert!(f[0].fix.contains("32767"), "{}", f[0].fix);
        assert!(pixel_patches(&Rig::new().show(&image(w, h, &bytes))).is_empty());
    }
}

#[test]
fn the_thin_extremes_at_the_side_cap_still_draw() {
    for (w, h) in [(32767, 1), (1, 32767)] {
        let bytes = Rc::new(vec![0u8; (w * h * 4) as usize]);
        assert!(misplaced(&image(w, h, &bytes)).is_empty(), "{w} by {h}");
        assert_eq!(pixel_patches(&Rig::new().show(&image(w, h, &bytes))).len(), 1);
    }
}

#[test]
fn a_long_side_with_no_pixels_is_still_nothing_to_draw() {
    assert!(misplaced(&image(40000, 0, &Rc::new(Vec::new()))).is_empty());
    assert!(misplaced(&image(0, 40000, &Rc::new(Vec::new()))).is_empty());
}
