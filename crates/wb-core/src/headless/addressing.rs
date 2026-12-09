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
use crate::live_bench::Place;
use wb_ui::dom::{DomNode, Kind};
use wb_ui::events::box_point;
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
    /// Each shape it and what is inside it draws, in the same units: a pointer is on it only in one of these.
    pub(super) regions: Vec<Bounds>,
    /// The transform on it or above it that the hit test cannot honor: it is refused rather than hit in the wrong place.
    pub(super) refusal: Option<String>,
    /// The box its own shape draws (not its children's), in the view's units, `None` for a group or a refused element.
    pub(super) shape: Option<Bounds>,
    /// The path of the element drawn over all of it, when it takes a gesture and none of it is left to hit.
    pub(super) covered_by: Option<String>,
    /// The nodes at or above it that listen, nearest first, each with the event kinds it listens to.
    pub(super) chain: Vec<(u32, Vec<u32>)>,
    pub(super) takes: Takes,
    /// Where it landed: in frame units for a framed view, else in pixels from the box's top left.
    pub(super) point: Option<[f64; 2]>,
    /// The addresses a Grip's move writes.
    pub(super) writes: Vec<String>,
}

/// What the elements above one carry down to it.
struct Above {
    /// Their transforms, composed, down to its parent and its own.
    matrix: hit::Affine,
    /// The first transform among them the hit test cannot honor.
    refusal: Option<String>,
}

/// One rendered tree of a pane (a workbench pane stacks several): its elements and the box pointers are reported in.
pub(super) struct View {
    pub(super) pane: String,
    pub(super) extent: Option<Extent>,
    pub(super) size: [f64; 2],
    pub(super) entries: Vec<Entry>,
    /// A layer that takes every hit (`hits: .all`): a shape of it that takes no gesture still stops the pointer.
    pub(super) blocks: bool,
    /// Where its frame sits in its pane's bottom layer's, `None` for the bottom or an equal frame.
    pub(super) place: Option<Place>,
}

impl Entry {
    /// Whether a pointer at `p` is on a shape of it.
    pub(super) fn holds(&self, p: [f64; 2]) -> bool {
        self.regions.iter().any(|b| hit::contains(b, p))
    }
}

impl View {
    /// A point of the pane's bottom frame, as this layer's own frame has it.
    pub(super) fn local(&self, at: [f64; 2]) -> [f64; 2] {
        let Some((scale, offset)) = &self.place else { return at };
        let pick = |v: &[f64], i: usize| v.get(i).or_else(|| v.first()).copied();
        let one = |i: usize| match (pick(scale, i), pick(offset, i)) {
            (Some(s), o) if s != 0.0 && s.is_finite() => (at[i] - o.unwrap_or(0.0)) / s,
            _ => at[i],
        };
        [one(0), one(1)]
    }

    /// A point of this layer's frame in the pane's bottom frame: the inverse of `local`.
    pub(super) fn to_bottom(&self, p: [f64; 2]) -> [f64; 2] {
        let Some((scale, offset)) = &self.place else { return p };
        let pick = |v: &[f64], i: usize| v.get(i).or_else(|| v.first()).copied();
        let one = |i: usize| match (pick(scale, i), pick(offset, i)) {
            (Some(s), o) if s != 0.0 && s.is_finite() => p[i] * s + o.unwrap_or(0.0),
            _ => p[i],
        };
        [one(0), one(1)]
    }

    /// Whether this layer's box takes a pointer at `at`, a point of the pane's bottom frame: a layer that takes every hit
    /// (`hits: .all`) holds its whole box, drawn or bare, as the page's layer element does (`[wb.stack]`).
    pub(super) fn walls(&self, at: [f64; 2]) -> bool {
        let p = to_px(self.extent.as_ref(), self.size, self.local(at));
        self.blocks && (0.0..=self.size[0]).contains(&p[0]) && (0.0..=self.size[1]).contains(&p[1])
    }

    /// What a pointer finds at `at`, a point of the pane's bottom frame.
    pub(super) fn under(&self, at: [f64; 2]) -> Option<usize> {
        hit::under(&self.entries, self.blocks, self.local(at))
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

/// Whether `own_point` reads the element's SVG geometry, which its transforms move, and not a pixel position.
fn is_svg_point(n: &DomNode) -> bool {
    (num(n, "cx").is_some() && num(n, "cy").is_some()) || (num(n, "x").is_some() && num(n, "y").is_some())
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
    if !chain
        .iter()
        .any(|(_, k)| k.contains(&wb_abi::schema::event::POINTER_DOWN))
    {
        return Takes::Nothing;
    }
    match g.on.as_ref().map(|o| o.kind) {
        Some(GestureKind::Grip) => Takes::Grip,
        Some(GestureKind::Hold) => Takes::Hold,
        _ if g.drag.is_some() => Takes::Drag,
        _ => Takes::Press,
    }
}

/// Every element of one rendered tree, the root first: a keyed one by its key, an unkeyed one by its place among its
/// element siblings.
pub(super) fn view_of(pane: &str, root: &DomNode, grips: &[(u32, Vec<String>)]) -> View {
    fn walk(
        n: &DomNode,
        path: &str,
        chain: &mut Vec<(u32, Vec<u32>)>,
        lift: Option<[f64; 2]>,
        scene: (Option<&Extent>, &[(u32, Vec<String>)]),
        above: &Above,
        out: &mut (Vec<Entry>, Vec<([f64; 2], String)>),
    ) {
        let (extent, grips) = scene;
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
            let here = match (&above.refusal, hit::own_transform(n, k)) {
                (None, Ok(t)) => Above {
                    matrix: hit::then(above.matrix, t),
                    refusal: None,
                },
                (None, Err(step)) => Above {
                    matrix: above.matrix,
                    refusal: Some(step),
                },
                (Some(r), _) => Above {
                    matrix: above.matrix,
                    refusal: Some(r.clone()),
                },
            };
            let point = lift.or_else(|| {
                own_point(k).map(|q| {
                    if is_svg_point(k) {
                        hit::apply_point(here.matrix, q)
                    } else {
                        q
                    }
                })
            });
            out.0.push(entry(k, &p, chain, point, grips, &here));
            walk(k, &p, chain, lift, scene, &here, out);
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
        let shape = hit::own_shape(n)
            .filter(|_| refusal.is_none())
            .map(|b| hit::apply(above.matrix, b));
        Entry {
            regions,
            shape,
            refusal,
            covered_by: None,
            path: path.to_owned(),
            id: n.id,
            label: drawn_text(n),
            fallback: n.attrs.get("aria-label").or_else(|| n.attrs.get("title")).cloned(),
            bounds,
            chain: chain.to_vec(),
            takes: takes(n, chain),
            point,
            writes: grips
                .iter()
                .find(|(id, _)| *id == n.id)
                .map(|(_, t)| t.clone())
                .unwrap_or_default(),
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
    };
    let mut acc = (
        vec![entry(root, pane, &chain, own_point(root), grips, &top)],
        Vec::new(),
    );
    walk(root, pane, &mut chain, None, (extent.as_ref(), grips), &top, &mut acc);
    let (mut entries, texts) = acc;
    // a letter drawn in a pixel layer lifted off its key is that key's text: the element that takes a gesture there
    for (p, t) in texts {
        if let Some(i) = hit::topmost(&entries, p) {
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
        // a point that lands on another element is not where this one is: aim at a part of it that shows, else it is covered
        let hit_self = entries[i].point.is_some_and(|p| hit::topmost(&entries, p) == Some(i));
        if !hit_self {
            entries[i].point = hit::landed(&entries, i);
        }
        if entries[i].point.is_none() {
            let b = entries[i].regions.first().copied().unwrap_or_default();
            let center = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
            entries[i].covered_by = hit::topmost(&entries, center).map(|o| entries[o].path.clone());
        }
    }
    View {
        pane: pane.to_owned(),
        extent,
        size,
        entries,
        blocks: false,
        place: None,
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
        out.extend(trees.into_iter().enumerate().map(|(at, t)| {
            let mut v = view_of(&name, t, &grips);
            v.blocks = hits.get(at) == Some(&wb_run::composed::Hits::All);
            v.place = places.get(at).cloned().flatten();
            if hits.get(at) == Some(&wb_run::composed::Hits::None) {
                for e in &mut v.entries {
                    e.takes = Takes::Nothing;
                    e.covered_by = None;
                }
            }
            v
        }));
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
            let line = match (&e.refusal, &e.covered_by) {
                (Some(step), _) => {
                    about.push(format!("not reachable: under transform {step}"));
                    format!("# {line}")
                }
                (None, Some(over)) => {
                    about.push(format!("not reachable: covered by {}", quoted(over)));
                    format!("# {line}")
                }
                (None, None) => line,
            };
            out.push((line, about.join(" ")));
        }
    }
    out
}
