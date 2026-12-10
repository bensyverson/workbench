//! Lens Bench's drawn text never overlaps its own (leaf QQvpsr): the plots and the cross-section put every label in a
//! pixel layer at a point of the frame, with sizes in pixels, and the page stretches the frame to a 2 : 1 box as wide as
//! its pane. At a laptop window's cell (about 390 by 195 pixels) the old 640 by 360 canvas stacked its rows closer than
//! the text is tall. This reads the page's patches as a tree, places each label's estimated box in a 390 by 195 box
//! (the smallest cell the layout is held to; a larger one only spreads the labels) and refuses two boxes that meet.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use std::collections::BTreeMap;
use wb_abi::{Patch, RunFile};
use wb_core::live_bench::LiveBench;

/// The smallest box a view is held to, in pixels: a 1500 by 950 window's cell less the pane's padding and border.
const BOX_W: f64 = 390.0;
const BOX_H: f64 = 195.0;
/// Glyph width as a share of the font size, for a run of mixed text: Helvetica's digits are 0.556 and its lowercase
/// letters about 0.5; a bold run is about 0.58.
const GLYPH: f64 = 0.52;
const GLYPH_BOLD: f64 = 0.58;

#[derive(Default)]
struct Node {
    parent: u32,
    tag: String,
    attrs: BTreeMap<String, String>,
    text: String,
}

#[derive(Default)]
struct Tree(BTreeMap<u32, Node>);

impl Tree {
    fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            match p {
                Patch::Create { id, parent, tag, .. } | Patch::CreateBefore { id, parent, tag, .. } => {
                    self.0.insert(
                        *id,
                        Node {
                            parent: *parent,
                            tag: tag.clone(),
                            ..Node::default()
                        },
                    );
                }
                Patch::Attr { id, name, value } => {
                    if let Some(n) = self.0.get_mut(id) {
                        n.attrs.insert(name.clone(), value.clone());
                    }
                }
                Patch::RemoveAttr { id, name } => {
                    if let Some(n) = self.0.get_mut(id) {
                        n.attrs.remove(name);
                    }
                }
                Patch::Text { id, text } => {
                    if let Some(n) = self.0.get_mut(id) {
                        n.text = text.clone();
                    }
                }
                Patch::TextNode { parent, text, .. } => {
                    if let Some(n) = self.0.get_mut(parent) {
                        n.text.push_str(text);
                    }
                }
                Patch::Remove { id } => {
                    self.0.remove(id);
                }
                Patch::Move { id, parent, .. } => {
                    if let Some(n) = self.0.get_mut(id) {
                        n.parent = *parent;
                    }
                }
                _ => {}
            }
        }
    }

    /// The `at` layer a label sits in, and the view's root `svg` (the one with no layer name).
    fn placed(&self, id: u32) -> Option<(f64, f64, u32)> {
        let mut at = None;
        let mut cur = self.0.get(&id)?.parent;
        while let Some(n) = self.0.get(&cur) {
            if n.tag == "svg" {
                match n.attrs.get("wb-layer").map(String::as_str) {
                    Some("at") if at.is_none() => {
                        let pct = |k: &str| n.attrs.get(k)?.trim_end_matches('%').parse::<f64>().ok();
                        at = Some((pct("x")?, pct("y")?));
                    }
                    None => return at.map(|(x, y)| (x, y, cur)),
                    _ => {}
                }
            }
            cur = n.parent;
        }
        None
    }
}

#[derive(Debug)]
struct Label {
    text: String,
    view: u32,
    /// Left, top, right, bottom in the box's pixels.
    at: [f64; 4],
}

fn labels(tree: &Tree) -> Vec<Label> {
    let mut out = Vec::new();
    for (&id, n) in &tree.0 {
        if n.tag != "text" || n.text.is_empty() {
            continue;
        }
        let Some((px, py, view)) = tree.placed(id) else {
            continue;
        };
        let num = |k: &str| n.attrs.get(k).and_then(|v| v.parse::<f64>().ok());
        let size = num("font-size").unwrap_or(16.0);
        let (x, y) = (
            px / 100.0 * BOX_W + num("dx").unwrap_or(0.0),
            py / 100.0 * BOX_H + num("dy").unwrap_or(0.0),
        );
        let bold = n.attrs.get("font-weight").is_some_and(|w| w == "bold" || w == "700");
        let len = n.text.chars().count() as f64 * size * if bold { GLYPH_BOLD } else { GLYPH };
        let rotated = n.attrs.get("transform").is_some_and(|t| t.contains("rotate"));
        let at = if rotated {
            [x - size / 2.0, y - len / 2.0, x + size / 2.0, y + len / 2.0]
        } else {
            let left = match n.attrs.get("text-anchor").map(String::as_str) {
                Some("middle") => x - len / 2.0,
                Some("end") => x - len,
                _ => x,
            };
            // y is the baseline: the glyphs rise by most of the size
            [left, y - size * 0.8, left + len, y + size * 0.1]
        };
        out.push(Label {
            text: n.text.clone(),
            view,
            at,
        });
    }
    out
}

fn meet(a: &Label, b: &Label) -> bool {
    let (p, q) = (a.at, b.at);
    p[0] < q[2] && q[0] < p[2] && p[1] < q[3] && q[1] < p[3]
}

/// Every pair of labels of one view, and whether any left its box.
fn collisions(tree: &Tree) -> Vec<String> {
    let all = labels(tree);
    let mut bad = Vec::new();
    for (i, a) in all.iter().enumerate() {
        // a label may run past the box's right edge only when it is a long note; none of ours may
        if a.at[0] < -1.0 || a.at[2] > BOX_W + 6.0 {
            bad.push(format!("{:?} leaves the box: {:?}", a.text, a.at));
        }
        for b in &all[i + 1..] {
            if a.view == b.view && meet(a, b) {
                bad.push(format!("{:?} {:?} meets {:?} {:?}", a.text, a.at, b.text, b.at));
            }
        }
    }
    bad
}

fn the_page() -> Tree {
    page_over(&run_files())
}

fn page_over(files: &[RunFile]) -> Tree {
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, files)
        .expect("composes")
        .expect("holds a workbench");
    let mut tree = Tree::default();
    tree.apply(&b.show());
    tree
}

/// The text of the views that draw the lens (the cross-section and the four plots) is in the tree.
#[test]
fn the_labels_are_read_from_the_page() {
    let tree = the_page();
    let words: Vec<String> = labels(&tree).into_iter().map(|l| l.text).collect();
    for needle in [
        "stop f/2.0",
        "image plane",
        "Ray fans",
        "pupil height (mm)",
        "Aberrations",
    ] {
        assert!(words.iter().any(|w| w.contains(needle)), "{needle:?} in {words:?}");
    }
}

/// QQvpsr: no label of the cross-section or a plot meets another at the smallest cell, with one wavelength.
#[test]
fn no_label_meets_another_at_a_laptop_cell() {
    let tree = the_page();
    let bad = collisions(&tree);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The same with three wavelengths traced (a key of three, and the axial color line) and the corner field point: the
/// Controls' defaults, which a person's pick sets, changed in the package's text.
#[test]
fn no_label_meets_another_with_three_wavelengths() {
    let mut files = run_files();
    for f in &mut files {
        if f.path.ends_with("design.bench") {
            let was = f.text().expect("a module").to_owned();
            let now = was
                .replace("bands: Bands = .d,", "bands: Bands = .fdc,")
                .replace("field: Field = .axis,", "field: Field = .corner,");
            assert_ne!(now, was, "the defaults are where the test looks");
            f.bytes = now.into_bytes();
        }
    }
    let tree = page_over(&files);
    let words: Vec<String> = labels(&tree).into_iter().map(|l| l.text).collect();
    assert!(
        words.iter().any(|w| w.contains("F 486 nm")),
        "three wavelengths are drawn: {words:?}"
    );
    assert!(
        words.iter().any(|w| w.contains("axial color: the F focus")),
        "{words:?}"
    );
    let bad = collisions(&tree);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
