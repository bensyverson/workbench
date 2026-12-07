//! S405 (`[wb.page-text]`, `[wb.views]`, `[wb.stack]`): a part with neither a `text` hook nor a view placed in the page
//! tree (one with views and no `text` shows its views, each a cell), a part, a view or a generated view placed twice, a stack of fewer than two views, a stacked view with no frame or one that is not 2-D;
//! and the stack's placement, by the frame path from each view's frame to the bottom one's (S251 with none). A part
//! left out of the tree is not refused.

use crate::cx::Cx;
use crate::frames::{Graph, frame_decl, node_of_frame};
use crate::value::Cell;
use bench_check::{DeclInfo, UiEntryKind};
use wb_run::composed::Layer;

/// The views and panels the part `name`'s package declares, in order.
fn views_of(cx: &Cx, name: &str) -> Vec<String> {
    let Some(p) = cx.parts.iter().find(|p| p.name == name) else {
        return Vec::new();
    };
    cx.ck
        .uis
        .iter()
        .filter(|u| u.root == p.language.root)
        .flat_map(|u| &u.entries)
        .filter(|e| matches!(e.kind, UiEntryKind::View | UiEntryKind::Panel))
        .map(|e| e.name.clone())
        .collect()
}

fn has_text(cx: &Cx, name: &str) -> bool {
    cx.parts
        .iter()
        .find(|p| p.name == name)
        .is_some_and(|p| p.language.hooks.iter().any(|h| h.name == "text"))
}

fn walk(cx: &Cx, c: &Cell, placed: &mut Vec<String>, twice: &mut Vec<String>) {
    let mut place = |name: String| {
        if placed.contains(&name) {
            if !twice.contains(&name) {
                twice.push(name);
            }
        } else {
            placed.push(name);
        }
    };
    match c {
        Cell::Part(p) if !has_text(cx, p) && !views_of(cx, p).is_empty() => {
            // a part with views and no `text` is its views
            for v in views_of(cx, p) {
                place(format!("view `{p}.view.{v}`"));
            }
        }
        Cell::Part(p) => place(format!("part `{p}`")),
        Cell::View(v) => place(format!("view `.{v}`")),
        Cell::PartView { part, view } => place(format!("view `{part}.view.{view}`")),
        Cell::Stack(layers) => layers
            .iter()
            .for_each(|l| place(format!("view `{}.view.{}`", l.part, l.view))),
        Cell::Row(xs) | Cell::Column(xs) => xs.iter().for_each(|(_, x)| walk(cx, x, placed, twice)),
        Cell::Tabs(xs) => xs.iter().for_each(|x| walk(cx, x, placed, twice)),
    }
}

pub fn check(cx: &mut Cx) {
    let Some((cell, site)) = cx.wb.show.clone() else { return };
    let (mut placed, mut twice) = (Vec::new(), Vec::new());
    walk(cx, &cell, &mut placed, &mut twice);
    // a part left in `placed` as a part has no `text` hook and no views (the others became their views)
    let mute: Vec<String> = cx
        .parts
        .iter()
        .filter(|p| !has_text(cx, &p.name))
        .map(|p| format!("part `{}`", p.name))
        .collect();
    for key in mute {
        if placed.contains(&key) {
            let message = format!("{key} has no `text` hook and no views, so its cell would show nothing");
            cx.error(
                site,
                "S405",
                message,
                "leave it out of the tree, or ask its package for a `text` hook or a view",
            );
        }
    }
    for what in twice {
        cx.error(
            site,
            "S405",
            format!("{what} is placed twice in the page tree"),
            "place it once",
        );
    }
}

/// The frame the view `view` of part `part` draws in (`-> Node @ <F>`), by name.
fn view_frame(cx: &Cx, part: usize, view: &str) -> Option<String> {
    let root = cx.parts[part].language.root;
    cx.ck
        .uis
        .iter()
        .filter(|u| u.root == root)
        .flat_map(|u| &u.entries)
        .find(|e| e.name == view && matches!(e.kind, UiEntryKind::View | UiEntryKind::Panel))
        .and_then(|e| e.frame.clone())
}

fn stack(cx: &mut Cx, g: &mut Graph, site: crate::value::Site, layers: &[Layer]) -> Vec<Layer> {
    let mut out: Vec<Layer> = layers.to_vec();
    if layers.len() < 2 {
        cx.error(
            site,
            "S405",
            "a stack holds two or more views".to_owned(),
            "add the views it lays over the first, or place the one view as a cell",
        );
        return out;
    }
    // each view's frame node, or the finding that it has none
    let mut nodes: Vec<Option<usize>> = Vec::new();
    for l in &mut out {
        let text = format!("{}.view.{}", l.part, l.view);
        let part = crate::ends::part_index(&cx.parts, &l.part);
        let named = part.and_then(|p| view_frame(cx, p, &l.view).map(|f| (p, f)));
        let Some((p, name)) = named else {
            cx.error(
                site,
                "S405",
                format!("the stacked view `{text}` draws in no frame, so no frame path can place it"),
                "write the view `-> Node @ <F>` with a 2-D frame, or place it outside the stack",
            );
            nodes.push(None);
            continue;
        };
        let Some(d) = frame_decl(cx, p, &name) else {
            nodes.push(None);
            continue;
        };
        let n = node_of_frame(g, cx, p, d);
        let dims = match cx.ck.decl(d) {
            Some(DeclInfo::Frame(f)) => f.dims,
            _ => None,
        };
        if dims != Some(2) {
            cx.error(
                site,
                "S405",
                format!("the stacked view `{text}` draws in `{name}`, which is not a 2-D frame"),
                "a stacked view draws in a frame of 2 dimensions",
            );
            nodes.push(None);
            continue;
        }
        l.frame = Some(g.nodes[n].name.clone());
        nodes.push(Some(n));
    }
    let Some(bottom) = nodes[0] else { return out };
    for (i, l) in out.iter_mut().enumerate().skip(1) {
        let Some(n) = nodes[i] else { continue };
        let Some(path) = g.path(n, bottom) else {
            if g.refused.contains(&(n.min(bottom), n.max(bottom))) {
                continue;
            }
            let bare = |s: &str| s.rsplit('.').next().unwrap_or(s).to_owned();
            let (a, b) = (g.nodes[n].name.clone(), g.nodes[bottom].name.clone());
            let (pa, pb) = (l.part.clone(), layers[0].part.clone());
            let message = format!(
                "the stacked view `{}.view.{}` draws in {a}, the bottom view in {b}, and no frame path joins them",
                l.part, l.view
            );
            cx.error(
                site,
                "S251",
                message,
                format!(
                    "join the frames: `.edge(from: {pa}.frame.{}, to: {pb}.frame.{}, scale: [<n>], offset: [<x>])`",
                    bare(&a),
                    bare(&b)
                ),
            );
            continue;
        };
        l.place = Some((path.aff.scale.clone(), path.aff.offset.clone()));
    }
    out
}

fn resolve(cx: &mut Cx, g: &mut Graph, site: crate::value::Site, c: &Cell) -> Cell {
    match c {
        // a part with views and no `text` is a cell for each view, one share apiece
        Cell::Part(p) if !has_text(cx, p) && !views_of(cx, p).is_empty() => {
            let mut cells: Vec<(f64, Cell)> = views_of(cx, p)
                .into_iter()
                .map(|view| (1.0, Cell::PartView { part: p.clone(), view }))
                .collect();
            if cells.len() == 1 {
                cells.remove(0).1
            } else {
                Cell::Column(cells)
            }
        }
        Cell::Stack(layers) => Cell::Stack(stack(cx, g, site, layers)),
        Cell::Row(xs) => Cell::Row(xs.iter().map(|(w, x)| (*w, resolve(cx, g, site, x))).collect()),
        Cell::Column(xs) => Cell::Column(xs.iter().map(|(w, x)| (*w, resolve(cx, g, site, x))).collect()),
        Cell::Tabs(xs) => Cell::Tabs(xs.iter().map(|x| resolve(cx, g, site, x)).collect()),
        other => other.clone(),
    }
}

/// The page tree with each stack's layers placed (`[wb.stack]`), and the findings of those that cannot be.
pub fn stacks(cx: &mut Cx, g: &mut Graph) -> Option<Cell> {
    let (cell, site) = cx.wb.show.clone()?;
    Some(resolve(cx, g, site, &cell))
}
