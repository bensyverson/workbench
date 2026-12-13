//! Naming a view's elements (the wb run design, section 3 and its correction): the rendered tree of every view pane,
//! indexed by key path (an unkeyed node by its place among its element siblings), with each element's label, where it
//! landed, what listens above it and, for a Grip, the literals its move writes. A gesture's target is resolved here by
//! `el=`, `label=`, `grip=` or `view=` with `at=`; `names` lists the elements that take a gesture.
//!
//! A headless page has no layout, so a view's box is a fixed size (`BOX_WIDTH` wide, in the frame's proportions for a
//! framed view, `UNFRAMED_HEIGHT` high otherwise). What is under a point is the nearest element that takes a gesture,
//! landed within `HIT_RADIUS` pixels.

use super::hit::{self, Bounds};
use super::host::Host;
use super::print::{Shown, number, panes, quote_always, quoted};
use crate::live_bench::layer_px;
use wb_ui::dom::{DomNode, Kind};
use wb_ui::events::{box_point, frame_point};
use wb_ui::node::{Extent, Fit, GestureKind};

/// The width of a view's box, in CSS pixels.
pub(super) const BOX_WIDTH: f64 = 600.0;
/// The height of the box of a view with no frame to give it a shape.
/// The page's view box is twice as wide as high (web/host.css), which a uniform frame is fitted in.
pub(super) const PAGE_ASPECT: f64 = 2.0;
pub(super) const UNFRAMED_HEIGHT: f64 = 400.0;
/// How near a point is to an element's landed point for the element to be what is under it, in pixels.
pub(super) const HIT_RADIUS: f64 = 12.0;

/// What an element does with a gesture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Takes {
    Nothing,
    Press,
    Hold,
    Drag,
    Grip,
    /// Files dropped on it, and no pointer gesture.
    Drop,
}

/// One element of a view's rendered tree.
#[derive(Clone)]
pub(super) struct Entry {
    pub(super) path: String,
    pub(super) id: u32,
    /// What a person reads on it: the text drawn on it (inside it, or a pixel layer lifted onto it), else its fallback.
    pub(super) label: Option<String>,
    /// Its `aria-label` or `title`, which is its label when nothing is drawn on it.
    pub(super) fallback: Option<String>,
    /// The box its shapes draw, in the view's units, every transform above and on it applied.
    pub(super) bounds: Option<Bounds>,
    /// Each shape it and what is inside it draws, in the same units: the boxes a pointer is weighed against (a round
    /// shape's box is not: its disc is), and the aim of `names`.
    pub(super) regions: Vec<Bounds>,
    /// The transform on it or above it that the hit test cannot honor: it is refused rather than hit in the wrong place.
    pub(super) refusal: Option<String>,
    /// What its own shape takes of a pointer by being drawn (not its children's), `None` for a group, an unpainted shape,
    /// or one inside a lifted layer.
    pub(super) cover: Option<hit::Cover>,
    /// The path of the element drawn over all of it, when it takes a gesture and none of it is left to hit.
    pub(super) covered_by: Option<String>,
    /// The coordinate space it stands in: 0 for the view's own (an svg-rooted view is all one, and HTML flow's non-svg
    /// nodes), or the id of an embedded `<svg>` this is inside. Covering is judged only within one space (leaf `5lNdTg`).
    pub(super) space: u32,
    /// The nodes at or above it that listen, nearest first, each with the event kinds it listens to.
    pub(super) chain: Vec<(u32, Vec<u32>)>,
    pub(super) takes: Takes,
    /// The `.file` Control that files dropped here play into: its own `drop:`, else the nearest one above.
    pub(super) drop: Option<String>,
    /// Whether it carries an `over:` of its own, a slot a record drag's release fills.
    pub(super) over: bool,
    /// Whether the `drop:` is on the element itself, which is what `names` lists.
    pub(super) own_drop: bool,
    /// Where it landed: in frame units for a framed view, else in pixels from the box's top left.
    pub(super) point: Option<[f64; 2]>,
    /// The addresses a Grip's move writes.
    pub(super) writes: Vec<String>,
    /// The code the page's refusal carries on a Grip it draws disabled (`wb-disabled`, `[grip.disabled]`): the target
    /// has no literal to write, so a press holds nothing and a drag is refused with this code.
    pub(super) disabled: Option<String>,
    /// For a shape inside a lifted layer: the layer's point and its cover, which is tested in pixels about that point.
    /// The entry's own shapes, bounds and landed point are where they are drawn, in the frame's units about the point.
    pub(super) lifted: Option<([f64; 2], Option<hit::Cover>)>,
}

/// What a pane gives every element as its tree is walked: the frame it lands in, the box's size in pixels, and the
/// Grips' literals.
type Scene<'a> = (Option<&'a Extent>, [f64; 2], &'a [(u32, Vec<String>)]);

/// What the elements above one carry down to it.
struct Above {
    /// Their transforms, composed, down to its parent and its own.
    matrix: hit::Affine,
    /// The first transform among them the hit test cannot honor.
    refusal: Option<String>,
    /// Their transforms, composed whatever they turn, down to its parent and its own; `None` once one cannot be read.
    exact: Option<hit::Affine>,
    /// The nearest `drop:` at or above.
    drop: Option<String>,
}

/// One rendered tree of a pane (a workbench pane stacks several): its elements and the box pointers are reported in.
pub(super) struct View {
    pub(super) pane: String,
    pub(super) extent: Option<Extent>,
    pub(super) size: [f64; 2],
    pub(super) entries: Vec<Entry>,
    /// A layer that takes every hit (`hits: .all`): its whole box is its own, drawn or bare.
    pub(super) blocks: bool,
    /// Whether a painted shape of it that takes no gesture still takes the pointer, as the page's `pointer-events` has it: in
    /// an ordinary view and a `hits: .all` layer, not in a `.marked` or `.none` one.
    pub(super) solid: bool,
    /// The pane's box in pixels: the bottom layer's.
    pub(super) pane_size: [f64; 2],
    /// Where this layer's box lies in the pane, `[left, top, width, height]` in pixels; `None` when it fills it.
    pub(super) boxed: Option<[f64; 4]>,
}

impl Entry {
    /// Whether it is painted at `p` of its layer `view`: a filled shape that holds it, or a shape of an element that takes
    /// a gesture.
    pub(super) fn paints(&self, view: &View, p: [f64; 2]) -> bool {
        // a lifted shape's own numbers are pixels from the layer's point, y down: its cover is tested there, while
        // its shapes are where they are drawn, in the frame's units about the layer's point
        let cover = match self.lifted {
            Some((at, cover)) => {
                let (a, b) = (view.to_pane(p), view.to_pane(at));
                cover.filter(|c| c.holds([a[0] - b[0], a[1] - b[1]]))
            }
            None => self.cover.filter(|c| c.holds(p)),
        };
        cover.is_some() || (self.takes != Takes::Nothing && self.holds(p))
    }

    /// Whether a pointer at `p` is on a shape of it: a circle or an ellipse takes the pointer by the disc it paints,
    /// not by its box (the page's SVG hit-testing); every other shape (a rect, a group's shapes, one the hit test does
    /// not model) by the boxes of its shapes.
    pub(super) fn holds(&self, p: [f64; 2]) -> bool {
        match self.cover {
            // a rect's box is the same through the cover's inverse or its own world box; the world box is what it was
            // weighed by, and the inverse's rounding would move a point on an edge
            Some(c) if c.round => c.holds(p),
            _ => self.regions.iter().any(|b| hit::contains(b, p)),
        }
    }
}

impl View {
    /// This layer's box in the pane: its top left pixel and its size.
    fn box_px(&self) -> ([f64; 2], [f64; 2]) {
        let [w, h] = self.pane_size;
        match self.boxed {
            None => ([0.0, 0.0], [w, h]),
            Some([l, t, bw, bh]) => ([l, t], [bw, bh]),
        }
    }

    /// The pane's pixel `px` as a point of this layer's own frame. The layer draws its frame in its box by its own extent, y
    /// direction included, so the frame edge between layers places the box and the picture is each layer's own (`[land.y]`).
    pub(super) fn local(&self, px: [f64; 2]) -> [f64; 2] {
        let (o, size) = self.box_px();
        let rel = [px[0] - o[0], px[1] - o[1]];
        self.extent
            .as_ref()
            .and_then(|e| frame_point(rel, size, e))
            .unwrap_or(rel)
    }

    /// The pane's pixel where a point of this layer's own frame is drawn: the inverse of `local`.
    pub(super) fn to_pane(&self, p: [f64; 2]) -> [f64; 2] {
        let (o, size) = self.box_px();
        let rel = self.extent.as_ref().and_then(|e| box_point(p, size, e)).unwrap_or(p);
        [o[0] + rel[0], o[1] + rel[1]]
    }

    /// Whether this layer's box takes a pointer at the pane's pixel `px`: a layer that takes every hit (`hits: .all`) holds
    /// its whole box, drawn or bare, as the page's layer element does (`[wb.stack]`).
    pub(super) fn walls(&self, px: [f64; 2]) -> bool {
        let (o, size) = self.box_px();
        self.blocks && (o[0]..=o[0] + size[0]).contains(&px[0]) && (o[1]..=o[1] + size[1]).contains(&px[1])
    }

    /// What a pointer finds at the pane's pixel `px`, across every coordinate space of this layer.
    pub(super) fn under(&self, px: [f64; 2]) -> Option<usize> {
        hit::under(&self.entries, self.solid, None, self.local(px))
    }

    /// The boxes of every shape that takes a gesture or covers here, in the frame of layer `other`: where this layer may
    /// stand over what `other` draws.
    pub(super) fn boxes_in(&self, other: &View) -> Vec<hit::Bounds> {
        self.entries
            .iter()
            .flat_map(hit::standing)
            .map(|b| {
                let (a, z) = (
                    other.local(self.to_pane([b[0], b[1]])),
                    other.local(self.to_pane([b[2], b[3]])),
                );
                [a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1])]
            })
            .collect()
    }
}

/// A place a gesture is aimed at.
#[derive(Clone)]
pub(super) struct Target {
    pub(super) entry: Entry,
    pub(super) extent: Option<Extent>,
    pub(super) size: [f64; 2],
    /// Where the pointer goes, in frame units or pixels as the view is.
    pub(super) point: Option<[f64; 2]>,
}

impl Target {
    pub(super) fn to_px(&self, p: [f64; 2]) -> [f64; 2] {
        to_px(self.extent.as_ref(), self.size, p)
    }

    /// The pointer's point in the box: the target's own, else the box's center.
    pub(super) fn start(&self) -> [f64; 2] {
        self.point
            .map_or([self.size[0] / 2.0, self.size[1] / 2.0], |p| self.to_px(p))
    }
}

pub(super) fn to_px(extent: Option<&Extent>, size: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    extent.and_then(|e| box_point(p, size, e)).unwrap_or(p)
}

/// The frame a framed view's root stretches over its box: the `viewBox` of its `frame` layer, and which way y runs.
pub(super) fn extent_of(root: &DomNode) -> Option<Extent> {
    let layer = root
        .kids
        .iter()
        .find(|k| k.attrs.get("wb-layer").is_some_and(|l| l == "frame"))?;
    let v: Vec<f64> = layer
        .attrs
        .get("viewBox")?
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    let [x, top, w, h] = v[..] else { return None };
    let fit = match layer.attrs.get("preserveAspectRatio").map(String::as_str) {
        Some("none") | None => Fit::Stretch,
        Some(_) => Fit::Uniform,
    };
    let flipped = layer.kids.first().is_some_and(|g| {
        g.attrs
            .get("transform")
            .is_some_and(|t| t.replace(' ', "") == "scale(1-1)")
    });
    Some(if flipped {
        Extent {
            min: [x, -top - h],
            max: [x + w, -top],
            y_up: true,
            fit,
        }
    } else {
        Extent {
            min: [x, top],
            max: [x + w, top + h],
            y_up: false,
            fit,
        }
    })
}

pub(super) fn num(n: &DomNode, k: &str) -> Option<f64> {
    n.attrs.get(k)?.trim_end_matches("px").parse().ok()
}

/// The point a pixel layer (`wb-layer=at`) is lifted to, in frame units.
pub(super) fn lift_of(n: &DomNode, extent: Option<&Extent>) -> Option<[f64; 2]> {
    if n.attrs.get("wb-layer").is_none_or(|l| l != "at") {
        return None;
    }
    let pct = |k: &str| -> Option<f64> { n.attrs.get(k)?.strip_suffix('%')?.parse().ok() };
    let (x, y) = (pct("x")? / 100.0, pct("y")? / 100.0);
    let e = extent?;
    let (w, h) = (e.max[0] - e.min[0], e.max[1] - e.min[1]);
    Some([
        e.min[0] + x * w,
        if e.y_up { e.max[1] - y * h } else { e.min[1] + y * h },
    ])
}

/// The frame point where a point drawn in pixels about a lifted layer's point lands: the layer's point in the box's
/// pixels, the offset added, and back into the frame (`[land.at]`: the layer draws its numbers in pixels about it).
fn lifted_point(at: [f64; 2], size: [f64; 2], extent: Option<&Extent>, offset: [f64; 2]) -> Option<[f64; 2]> {
    let e = extent?;
    let o = to_px(extent, size, at);
    frame_point([o[0] + offset[0], o[1] + offset[1]], size, e)
}

/// Whether `own_point` reads the element's SVG geometry, which its transforms move, and not a pixel position.
fn is_svg_point(n: &DomNode) -> bool {
    (num(n, "cx").is_some() && num(n, "cy").is_some()) || (num(n, "x").is_some() && num(n, "y").is_some())
}

/// Whether `n` is an `<svg>` viewport, which opens a coordinate space of its own. The view's root svg is that space;
/// an `<svg>` embedded in HTML flow is a space headless cannot place against the others (leaf `5lNdTg`).
fn is_svg_viewport(n: &DomNode) -> bool {
    match &n.kind {
        Kind::Element { tag, svg: true } => tag == "svg",
        _ => false,
    }
}

/// Where an element landed by its own attributes: a shape's center, or an absolutely placed box's left and top.
pub(super) fn own_point(n: &DomNode) -> Option<[f64; 2]> {
    if let (Some(x), Some(y)) = (num(n, "cx"), num(n, "cy")) {
        return Some([x, y]);
    }
    if let (Some(x), Some(y)) = (num(n, "x"), num(n, "y")) {
        return Some([
            x + num(n, "width").unwrap_or(0.0) / 2.0,
            y + num(n, "height").unwrap_or(0.0) / 2.0,
        ]);
    }
    let style = n.attrs.get("style")?;
    let read = |k: &str| -> Option<f64> {
        style.split(';').find_map(|d| {
            let (name, v) = d.split_once(':')?;
            (name.trim() == k).then(|| v.trim().trim_end_matches("px").parse().ok())?
        })
    };
    Some([read("left")?, read("top")?])
}

/// The text drawn inside an element, its words joined by single spaces.
pub(super) fn drawn_text(n: &DomNode) -> Option<String> {
    fn text(n: &DomNode, out: &mut String) {
        match &n.kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { .. } => n.kids.iter().for_each(|k| text(k, out)),
        }
    }
    let mut t = String::new();
    text(n, &mut t);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

/// What a pointer gesture on `n` does. Every one starts with a pointer down, so an element nothing on its chain hears a
/// pointer down for (a generated form's `<input>`, which hears its value change) takes none: `control` or `set` writes it.
pub(super) fn takes(n: &DomNode, chain: &[(u32, Vec<u32>)]) -> Takes {
    let Some(g) = n.gestures.as_ref().filter(|_| n.holds.is_none()) else {
        return Takes::Nothing;
    };
    let otherwise = if g.drop.is_some() { Takes::Drop } else { Takes::Nothing };
    if !chain
        .iter()
        .any(|(_, k)| k.contains(&wb_abi::schema::event::POINTER_DOWN))
    {
        return otherwise;
    }
    match g.on.as_ref().map(|o| o.kind) {
        Some(GestureKind::Grip) => Takes::Grip,
        Some(GestureKind::Hold) => Takes::Hold,
        _ if g.drag.is_some() => Takes::Drag,
        None => otherwise,
        _ => Takes::Press,
    }
}

/// Every element of one rendered tree, the root first: a keyed one by its key, an unkeyed one by its place among its
/// element siblings.
pub(super) fn view_of(pane: &str, root: &DomNode, grips: &[(u32, Vec<String>)], solid: bool) -> View {
    #[allow(
        clippy::too_many_arguments,
        reason = "the walk threads the node, its path, the listener chain, the lift point, the scene, the transforms above it, the entries, and the coordinate-space allocator (leaf `5lNdTg`)"
    )]
    fn walk(
        n: &DomNode,
        path: &str,
        chain: &mut Vec<(u32, Vec<u32>)>,
        lift: Option<[f64; 2]>,
        scene: Scene<'_>,
        above: &Above,
        out: &mut (Vec<Entry>, Vec<([f64; 2], String)>),
        split: bool,
        space: u32,
        next: &mut u32,
    ) {
        let (extent, size, grips) = scene;
        let mut place = 0;
        let keys: Vec<&str> = n.kids.iter().filter_map(|k| k.key.as_deref()).collect();
        for k in &n.kids {
            if k.tag().is_none() {
                continue;
            }
            // an unkeyed element whose place is also a sibling's key is written `#<place>`, so no two paths are alike
            let seg = k.key.clone().unwrap_or_else(|| {
                let at = place.to_string();
                if keys.contains(&at.as_str()) {
                    format!("#{at}")
                } else {
                    at
                }
            });
            place += 1;
            let p = format!("{path}/{seg}");
            let pushed = !k.listens.is_empty();
            if pushed {
                chain.insert(0, (k.id, k.listens.clone()));
            }
            let lift = lift_of(k, extent).or(lift);
            if let (Some(p), Some(t)) = (lift_of(k, extent), drawn_text(k)) {
                out.1.push((p, t));
            }
            // the transforms down to `k`, its own included; the first one the hit test cannot honor stays
            let exact = above
                .exact
                .and_then(|m| hit::exact_transform(n, k).ok().map(|t| hit::then(m, t)));
            let drop = k.attrs.get(wb_ui::file_gestures::DROP).or(above.drop.as_ref()).cloned();
            let here = match (&above.refusal, hit::own_transform(n, k)) {
                (None, Ok(t)) => Above {
                    matrix: hit::then(above.matrix, t),
                    refusal: None,
                    exact,
                    drop,
                },
                (None, Err(step)) => Above {
                    matrix: above.matrix,
                    refusal: Some(step),
                    exact,
                    drop,
                },
                (Some(r), _) => Above {
                    matrix: above.matrix,
                    refusal: Some(r.clone()),
                    exact,
                    drop,
                },
            };
            // a lifted element draws in pixels about the layer's point: aim at where its own shapes land
            let point = match lift {
                Some(at) => own_point(k)
                    .filter(|_| is_svg_point(k))
                    .and_then(|c| lifted_point(at, size, extent, c))
                    .or(Some(at)),
                None => own_point(k).map(|q| {
                    if is_svg_point(k) {
                        hit::apply_point(here.matrix, q)
                    } else {
                        q
                    }
                }),
            };
            // an `<svg>` embedded in HTML flow opens a coordinate space of its own. Headless has no layout to place
            // those spaces apart, so one's shapes are no cover of another's (leaf `5lNdTg`); each gets a fresh id.
            let k_space = if split && is_svg_viewport(k) {
                let s = *next;
                *next += 1;
                s
            } else {
                space
            };
            let mut made = entry(k, &p, chain, point, grips, &here, k_space);
            // a shape in a lifted layer is drawn in pixels about its own origin: it is no cover of the frame's points
            made.cover = made.cover.filter(|_| lift.is_none());
            made.lifted = lift.map(|at| {
                // its shapes are hit-tested in the frame's units: each pixel box goes where it is drawn about `at`
                let into = |b: Bounds| -> Option<Bounds> {
                    let a = lifted_point(at, size, extent, [b[0], b[1]])?;
                    let z = lifted_point(at, size, extent, [b[2], b[3]])?;
                    Some([a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1])])
                };
                made.regions = made.regions.iter().filter_map(|b| into(*b)).collect();
                made.bounds = made.bounds.and_then(into);
                (at, here.exact.and_then(|m| hit::lifted_cover(k, m)))
            });
            out.0.push(made);
            walk(k, &p, chain, lift, scene, &here, out, split, k_space, next);
            if pushed {
                chain.remove(0);
            }
        }
    }
    fn entry(
        n: &DomNode,
        path: &str,
        chain: &[(u32, Vec<u32>)],
        point: Option<[f64; 2]>,
        grips: &[(u32, Vec<String>)],
        above: &Above,
        space: u32,
    ) -> Entry {
        let (bounds, inside) = match hit::bounds_of(n) {
            Ok(b) => (b, None),
            Err(step) => (None, Some(step)),
        };
        let refusal = above.refusal.clone().or(inside);
        let bounds = bounds
            .filter(|_| refusal.is_none())
            .map(|b| hit::apply(above.matrix, b));
        let regions: Vec<Bounds> = hit::regions_of(n)
            .unwrap_or_default()
            .into_iter()
            .filter(|_| refusal.is_none())
            .map(|b| hit::apply(above.matrix, b))
            .collect();
        let cover = above.exact.and_then(|m| hit::cover_of(n, m));
        Entry {
            lifted: None,
            regions,
            cover,
            refusal,
            covered_by: None,
            space,
            path: path.to_owned(),
            id: n.id,
            label: drawn_text(n),
            fallback: n.attrs.get("aria-label").or_else(|| n.attrs.get("title")).cloned(),
            bounds,
            chain: chain.to_vec(),
            takes: takes(n, chain),
            drop: above.drop.clone(),
            over: n.gestures.as_ref().is_some_and(|g| g.over.is_some()),
            own_drop: n.attrs.contains_key(wb_ui::file_gestures::DROP),
            point,
            writes: grips
                .iter()
                .find(|(id, _)| *id == n.id)
                .map(|(_, t)| t.clone())
                .unwrap_or_default(),
            disabled: n.attrs.get("wb-disabled").cloned(),
        }
    }
    let extent = extent_of(root);
    let size = match &extent {
        // a uniform frame is letterboxed in the page's box (`PAGE_ASPECT`), not drawn in its own proportions
        Some(e) if e.fit == Fit::Uniform => [BOX_WIDTH, BOX_WIDTH / PAGE_ASPECT],
        Some(e) => [
            BOX_WIDTH,
            (BOX_WIDTH * (e.max[1] - e.min[1]) / (e.max[0] - e.min[0])).max(1.0),
        ],
        None => [BOX_WIDTH, UNFRAMED_HEIGHT],
    };
    let mut chain = Vec::new();
    if !root.listens.is_empty() {
        chain.push((root.id, root.listens.clone()));
    }
    let top = Above {
        matrix: hit::IDENTITY,
        refusal: None,
        exact: Some(hit::IDENTITY),
        drop: root.attrs.get(wb_ui::file_gestures::DROP).cloned(),
    };
    // An svg-rooted view is one coordinate space; an HTML-flow view's embedded `<svg>`s sit where a layout headless
    // has not placed them, so each gets a space of its own and they are not judged to cover one another (leaf `5lNdTg`).
    let split = !is_svg_viewport(root);
    let mut next_space = 1;
    let mut acc = (
        vec![entry(root, pane, &chain, own_point(root), grips, &top, 0)],
        Vec::new(),
    );
    walk(
        root,
        pane,
        &mut chain,
        None,
        (extent.as_ref(), size, grips),
        &top,
        &mut acc,
        split,
        0,
        &mut next_space,
    );
    let (mut entries, texts) = acc;
    // a letter drawn in a pixel layer lifted off its key is that key's text: the element that takes a gesture there
    for (p, t) in texts {
        if let Some(i) = hit::under(&entries, false, None, p) {
            let l = &mut entries[i].label;
            *l = Some(l.take().map_or(t.clone(), |old| format!("{old} {t}")));
        }
    }
    for i in 0..entries.len() {
        if entries[i].label.is_none() {
            entries[i].label = entries[i].fallback.clone();
        }
        let aimable = entries[i].takes != Takes::Nothing && entries[i].bounds.is_some();
        if !aimable {
            continue;
        }
        // a point that lands on another element is not where this one is: aim at a part of it that shows, else it is
        // covered. Covering is weighed only within the element's own coordinate space (leaf `5lNdTg`).
        let space = Some(entries[i].space);
        let hit_self = entries[i]
            .point
            .is_some_and(|p| hit::under(&entries, solid, space, p) == Some(i));
        if !hit_self {
            entries[i].point = hit::landed(&entries, solid, i);
        }
        if entries[i].point.is_none() {
            let b = entries[i].regions.first().copied().unwrap_or_default();
            let center = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
            entries[i].covered_by = hit::under(&entries, solid, space, center).map(|o| entries[o].path.clone());
        }
    }
    View {
        pane: pane.to_owned(),
        extent,
        size,
        entries,
        blocks: false,
        solid,
        pane_size: size,
        boxed: None,
    }
}

/// The rendered trees of every view pane, indexed.
pub(super) fn views(host: &Host) -> Vec<View> {
    let mut out = Vec::new();
    for (i, (name, _, shown)) in panes(host).into_iter().enumerate() {
        let trees = match shown {
            Shown::Trees(trees) | Shown::Panels(_, trees) => trees,
            _ => continue,
        };
        let grips = match (host.run.live(), host.run.bench()) {
            (Some(l), _) => l.grip_targets(i),
            (None, Some(b)) => b.grip_targets(i),
            (None, None) => Vec::new(),
        };
        // a layer set to `hits: .none` is never hit: a pointer passes through to the layer below
        let hits = host.run.bench().map(|b| b.pane_hits(i)).unwrap_or_default();
        let places = host.run.bench().map(|b| b.pane_places(i)).unwrap_or_default();
        // a pane of one layer is an ordinary view, whose plain shapes take the pointer; a stack's layers take what `hits` says
        let stacked = trees.len() > 1;
        let mut layers: Vec<View> = trees
            .into_iter()
            .enumerate()
            .map(|(at, t)| {
                let hit = hits.get(at).copied();
                let mut v = view_of(&name, t, &grips, !stacked || hit == Some(wb_run::composed::Hits::All));
                v.blocks = hit == Some(wb_run::composed::Hits::All);
                if hit == Some(wb_run::composed::Hits::None) {
                    for e in &mut v.entries {
                        e.takes = Takes::Nothing;
                        e.covered_by = None;
                    }
                }
                v
            })
            .collect();
        // each layer lies where the frame edge puts its extent in the bottom layer's, drawn in the pane as the bottom's
        // fit says: a uniform bottom letterboxes its drawing, and the box lies inside that rectangle (`[land.units]`)
        if let Some((bottom, rest)) = layers.split_first_mut() {
            for (at, v) in rest.iter_mut().enumerate() {
                v.pane_size = bottom.size;
                v.boxed = match (places.get(at + 1).and_then(Option::as_ref), v.extent, bottom.extent) {
                    (Some(place), Some(mine), Some(base)) => layer_px(place, &mine, &base, bottom.size),
                    _ => None,
                };
            }
        }
        out.extend(layers);
    }
    out
}

/// Every element that takes a gesture, as a `names` row: its line, then what to know of it (where it landed and its label).
pub(crate) fn element_names(host: &Host) -> Vec<(String, String)> {
    let views = views(host);
    let writes = |a: &str| {
        views
            .iter()
            .flat_map(|v| &v.entries)
            .filter(|e| e.writes.iter().any(|w| w == a))
            .count()
    };
    let mut out = Vec::new();
    for (at, v) in views.iter().enumerate() {
        for e in v.entries.iter().filter(|e| e.takes != Takes::Nothing) {
            let el = format!("el={}", quoted(&e.path));
            // a Grip is named by the literal it writes, when no other Grip writes the same one
            let by_literal = e.takes == Takes::Grip && e.writes.first().is_some_and(|a| writes(a) == 1);
            // a path a layer drawn over this one also has is the upper layer's: `el=` finds that one
            let shadowed = !by_literal
                && views[at + 1..]
                    .iter()
                    .filter(|w| w.pane == v.pane)
                    .any(|w| w.entries.iter().any(|o| o.path == e.path && o.takes != Takes::Nothing));
            if shadowed {
                continue;
            }
            let line = match e.takes {
                Takes::Grip => match e.writes.first().filter(|_| by_literal) {
                    Some(a) => format!("drag grip={} by=0,0", quoted(a)),
                    None => format!("drag {el} by=0,0"),
                },
                Takes::Drag => format!("drag {el} by=0,0"),
                Takes::Hold => format!("hold {el} for=0.5"),
                // a file is the script's to name, so the line is a comment until it does
                Takes::Drop => format!("# drop {el} path=<file>"),
                _ => format!("press {el}"),
            };
            let mut about = Vec::new();
            if let Some([x, y]) = e.point {
                about.push(format!("at {},{}", number(x), number(y)));
            }
            if let Some(l) = &e.label {
                about.push(format!("label {}", quote_always(l)));
            }
            // a line that would be refused is a comment, so `names` offers nothing that cannot run
            let line = if let Some(code) = &e.disabled {
                // a Grip the page draws disabled holds nothing on a press: its line is refused here too, with the code drawn
                about.push(format!("not draggable: the page draws its handle disabled ({code})"));
                format!("# {line}")
            } else {
                match (&e.refusal, &e.covered_by) {
                    (Some(step), _) => {
                        about.push(format!("not reachable: under transform {step}"));
                        format!("# {line}")
                    }
                    (None, Some(over)) => {
                        about.push(format!("not reachable: covered by {}", quoted(over)));
                        format!("# {line}")
                    }
                    (None, None) => line,
                }
            };
            out.push((line, about.join(" ")));
            if e.own_drop && e.takes != Takes::Drop {
                out.push((format!("# drop {el} path=<file>"), String::new()));
            }
        }
    }
    out
}
