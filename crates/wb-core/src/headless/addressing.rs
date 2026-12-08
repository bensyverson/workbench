//! Naming a view's elements (the wb run design, section 3 and its correction): the rendered tree of every view pane,
//! indexed by key path (an unkeyed node by its place among its element siblings), with each element's label, where it
//! landed, what listens above it and, for a Grip, the literals its move writes. A gesture's target is resolved here by
//! `el=`, `label=`, `grip=` or `view=` with `at=`; `names` lists the elements that take a gesture.
//!
//! A headless page has no layout, so a view's box is a fixed size (`BOX_WIDTH` wide, in the frame's proportions for a
//! framed view, `UNFRAMED_HEIGHT` high otherwise). What is under a point is the nearest element that takes a gesture,
//! landed within `HIT_RADIUS` pixels.

use super::Status;
use super::codes::UNRESOLVED;
use super::host::Host;
use super::print::{Shown, number, panes, quote_always, quoted};
use wb_ui::dom::{DomNode, Kind};
use wb_ui::node::{Extent, GestureKind};

/// The width of a view's box, in CSS pixels.
pub(super) const BOX_WIDTH: f64 = 600.0;
/// The height of the box of a view with no frame to give it a shape.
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
    pub(super) label: Option<String>,
    /// The nodes at or above it that listen, nearest first, each with the event kinds it listens to.
    pub(super) chain: Vec<(u32, Vec<u32>)>,
    pub(super) takes: Takes,
    /// Where it landed: in frame units for a framed view, else in pixels from the box's top left.
    pub(super) point: Option<[f64; 2]>,
    /// The addresses a Grip's move writes.
    pub(super) writes: Vec<String>,
}

/// One rendered tree of a pane (a workbench pane stacks several): its elements and the box pointers are reported in.
pub(super) struct View {
    pub(super) pane: String,
    pub(super) extent: Option<Extent>,
    pub(super) size: [f64; 2],
    pub(super) entries: Vec<Entry>,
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
    let Some(e) = extent else { return p };
    let (w, h) = (e.max[0] - e.min[0], e.max[1] - e.min[1]);
    let u = (p[0] - e.min[0]) / w;
    let v = if e.y_up {
        (e.max[1] - p[1]) / h
    } else {
        (p[1] - e.min[1]) / h
    };
    [u * size[0], v * size[1]]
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
        }
    } else {
        Extent {
            min: [x, top],
            max: [x + w, top + h],
            y_up: false,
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

/// What a person reads on an element: its own text, else its `aria-label` or `title`.
pub(super) fn label(n: &DomNode) -> Option<String> {
    fn text(n: &DomNode, out: &mut String) {
        match &n.kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { .. } => n.kids.iter().for_each(|k| text(k, out)),
        }
    }
    let mut t = String::new();
    text(n, &mut t);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if !t.is_empty() {
        return Some(t);
    }
    n.attrs.get("aria-label").or_else(|| n.attrs.get("title")).cloned()
}

pub(super) fn takes(n: &DomNode) -> Takes {
    let Some(g) = n.gestures.as_ref().filter(|_| n.holds.is_none()) else {
        return Takes::Nothing;
    };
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
        extent: Option<&Extent>,
        grips: &[(u32, Vec<String>)],
        out: &mut Vec<Entry>,
    ) {
        let mut place = 0;
        for k in &n.kids {
            if k.tag().is_none() {
                continue;
            }
            let seg = k.key.clone().unwrap_or_else(|| place.to_string());
            place += 1;
            let p = format!("{path}/{seg}");
            let pushed = !k.listens.is_empty();
            if pushed {
                chain.insert(0, (k.id, k.listens.clone()));
            }
            let lift = lift_of(k, extent).or(lift);
            out.push(entry(k, &p, chain, lift.or_else(|| own_point(k)), grips));
            walk(k, &p, chain, lift, extent, grips, out);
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
    ) -> Entry {
        Entry {
            path: path.to_owned(),
            id: n.id,
            label: label(n),
            chain: chain.to_vec(),
            takes: takes(n),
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
    let mut entries = vec![entry(root, pane, &chain, own_point(root), grips)];
    walk(root, pane, &mut chain, None, extent.as_ref(), grips, &mut entries);
    View {
        pane: pane.to_owned(),
        extent,
        size,
        entries,
    }
}

/// The rendered trees of every view pane, indexed.
pub(super) fn views(host: &Host) -> Vec<View> {
    let mut out = Vec::new();
    for (i, (name, _, shown)) in panes(host).into_iter().enumerate() {
        let Shown::Trees(trees) = shown else { continue };
        let grips = match (host.run.live(), host.run.bench()) {
            (Some(l), _) => l.grip_targets(i),
            (None, Some(b)) => b.grip_targets(i),
            (None, None) => Vec::new(),
        };
        out.extend(trees.into_iter().map(|t| view_of(&name, t, &grips)));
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
    for v in &views {
        for e in v.entries.iter().filter(|e| e.takes != Takes::Nothing) {
            let el = format!("el={}", quoted(&e.path));
            let line = match e.takes {
                // a Grip is named by the literal it writes, when no other Grip writes the same one
                Takes::Grip => match e.writes.first().filter(|a| writes(a) == 1) {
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
            out.push((line, about.join(" ")));
        }
    }
    out
}

pub(super) fn unresolved(message: String, tip: String) -> Status {
    Status::error(UNRESOLVED, message, tip)
}

/// The point `x,y` an argument writes.
pub(super) fn point_arg(name: &str, text: &str) -> Result<[f64; 2], Status> {
    let bad = || {
        unresolved(
            format!("`{name}={text}` is not a point"),
            format!("write two numbers, `{name}=<x>,<y>`, in the view's frame units"),
        )
    };
    let (x, y) = text.split_once(',').ok_or_else(bad)?;
    match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) if x.is_finite() && y.is_finite() => Ok([x, y]),
        _ => Err(bad()),
    }
}

/// A short list of what could be meant, for a tip.
pub(super) fn some(items: impl IntoIterator<Item = String>) -> String {
    let all: Vec<String> = items.into_iter().collect();
    let shown: Vec<&str> = all.iter().take(8).map(String::as_str).collect();
    let more = all.len().saturating_sub(shown.len());
    if more > 0 {
        format!("{}, and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

/// The element a command names, or the refusal that says why none.
pub(super) fn resolve(host: &Host, cmd: &wb_verbs::Command) -> Result<Target, Status> {
    let views = views(host);
    let pane_known = || some(views.iter().map(|v| v.pane.clone()));
    let target = |v: &View, e: &Entry, point: Option<[f64; 2]>| Target {
        entry: e.clone(),
        extent: v.extent,
        size: v.size,
        point: point.or(e.point),
    };
    if let Some(path) = cmd.get("el").map(super::print::book_path) {
        let path = path.as_str();
        let pane = views
            .iter()
            .map(|v| v.pane.as_str())
            .filter(|p| path == *p || path.starts_with(&format!("{p}/")))
            .max_by_key(|p| p.len());
        let Some(pane) = pane else {
            return Err(unresolved(
                format!("`el={path}` names no view"),
                format!(
                    "an element starts with its view's pane: {}; `names` lists them",
                    pane_known()
                ),
            ));
        };
        let found: Vec<(&View, &Entry)> = views
            .iter()
            .filter(|v| v.pane == pane)
            .flat_map(|v| v.entries.iter().map(move |e| (v, e)))
            .filter(|(_, e)| e.path == path)
            .collect();
        return match found.as_slice() {
            [(v, e)] => Ok(target(v, e, None)),
            [] => {
                // the nearest path that exists, and what is under it
                let mut up = path.to_owned();
                let kids = loop {
                    let Some((head, _)) = up.rsplit_once('/') else {
                        break Vec::new();
                    };
                    up = head.to_owned();
                    let under: Vec<String> = views
                        .iter()
                        .filter(|v| v.pane == pane)
                        .flat_map(|v| &v.entries)
                        .filter(|e| e.path.rsplit_once('/').is_some_and(|(h, _)| h == up))
                        .map(|e| e.path.clone())
                        .collect();
                    if !under.is_empty() {
                        break under;
                    }
                };
                Err(unresolved(
                    format!("no element `{path}`"),
                    format!("under `{up}` there are {}; `names` lists them", some(kids)),
                ))
            }
            many => Err(unresolved(
                format!("`el={path}` is in {} stacked layers of the pane", many.len()),
                "address an element by `label=` or `grip=` instead".to_owned(),
            )),
        };
    }
    if let Some(address) = cmd.get("grip") {
        let found: Vec<(&View, &Entry)> = views
            .iter()
            .flat_map(|v| v.entries.iter().map(move |e| (v, e)))
            .filter(|(_, e)| e.writes.iter().any(|w| w == address))
            .collect();
        return match found.as_slice() {
            [(v, e)] => Ok(target(v, e, None)),
            [] => {
                let all = views.iter().flat_map(|v| &v.entries).flat_map(|e| e.writes.clone());
                Err(unresolved(
                    format!("no Grip writes `{address}`"),
                    format!("the Grips write {}", some(all)),
                ))
            }
            many => Err(unresolved(
                format!("{} Grips write `{address}`", many.len()),
                format!(
                    "address one by its path: {}",
                    some(many.iter().map(|(_, e)| format!("el={}", e.path)))
                ),
            )),
        };
    }
    let wanted_view = cmd.get("view").map(super::print::book_spelling);
    let wanted_view = wanted_view.as_deref();
    let scoped: Vec<&View> = match wanted_view {
        Some(name) => {
            let v: Vec<&View> = views.iter().filter(|v| v.pane == name).collect();
            if v.is_empty() {
                return Err(unresolved(
                    format!("no view `{name}`"),
                    format!("the views are {}", pane_known()),
                ));
            }
            v
        }
        None => views.iter().collect(),
    };
    if let Some(text) = cmd.get("label") {
        let hits: Vec<(&View, &Entry)> = scoped
            .iter()
            .flat_map(|v| v.entries.iter().map(move |e| (*v, e)))
            .filter(|(_, e)| e.takes != Takes::Nothing && e.label.as_deref() == Some(text))
            .collect();
        // an element that holds another with the same label is the outer of the two: the inner one is what is pressed
        let hits: Vec<(&View, &Entry)> = hits
            .iter()
            .filter(|(v, e)| {
                !hits
                    .iter()
                    .any(|(w, o)| std::ptr::eq(*v, *w) && o.path.starts_with(&format!("{}/", e.path)))
            })
            .copied()
            .collect();
        return match hits.as_slice() {
            [(v, e)] => Ok(target(v, e, None)),
            [] => {
                let labels = scoped
                    .iter()
                    .flat_map(|v| &v.entries)
                    .filter(|e| e.takes != Takes::Nothing)
                    .filter_map(|e| e.label.as_deref().map(quote_always));
                Err(unresolved(
                    format!("no element labeled \"{text}\""),
                    format!("the labels are {}; `names` lists them", some(labels)),
                ))
            }
            many => Err(unresolved(
                format!("{} elements are labeled \"{text}\"", many.len()),
                format!(
                    "address one by its path: {}",
                    some(many.iter().map(|(_, e)| format!("el={}", e.path)))
                ),
            )),
        };
    }
    // by place: the nearest element that takes a gesture, landed within `HIT_RADIUS`; else the view's own box
    let text = cmd.get("at").unwrap_or("");
    let at = point_arg("at", text)?;
    let [v] = scoped.as_slice() else {
        return Err(unresolved(
            format!("{} views are named `{}`", scoped.len(), wanted_view.unwrap_or("")),
            "name one view with `view=<pane>`".to_owned(),
        ));
    };
    let px = to_px(v.extent.as_ref(), v.size, at);
    let near = v
        .entries
        .iter()
        .filter(|e| e.takes != Takes::Nothing)
        .filter_map(|e| {
            let p = to_px(v.extent.as_ref(), v.size, e.point?);
            let d = ((p[0] - px[0]).powi(2) + (p[1] - px[1]).powi(2)).sqrt();
            (d <= HIT_RADIUS).then_some((d, e))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
        .unwrap_or(&v.entries[0]);
    Ok(target(v, near, Some(at)))
}

/// The nearest node at or above the element that listens to `kind`.
pub(super) fn listener(t: &Target, kind: u32) -> Option<u32> {
    t.entry.chain.iter().find(|(_, k)| k.contains(&kind)).map(|(id, _)| *id)
}
