//! `layouts`: the page laid out at window sizes with no browser (the wb run design, section 6). Per size: the dock (one
//! column, or its splits) and each pane's pixel size from the chrome's own metrics, each panel solved at its pane's size by
//! wb-panel (the solver the page uses) with what does not fit and the fix it tried, each framed view's elements that land
//! outside its box, and each view written as HTML flow listed as unmeasured, because the browser's CSS lays it out.
//!
//! Every finding is a note (Ben, 2026-12-08: a crowded interface may expect an overflow). It is a warning only where the
//! author wrote that the box must fit: `.fit` overflowing, `.px(n)` squeezed (`wb_panel::declared`). Nothing here fails.

use super::codes::UNRESOLVED;
use super::host::Host;
use super::print::FIXED;
use super::{Row, Status};
use crate::chrome::metrics::{self, PANE_PAD, PANEL_BORDER_PX, PANEL_MIN_PX, PaneSize};
use crate::page;
use wb_panel::{Monospace, NodeType, SolvedBox, declared};
use wb_ui::dom::DomNode;

/// A phone, a Claude artifact's pane, a desktop.
pub const DEFAULT_SIZES: [(u32, u32); 3] = [(390, 844), (720, 900), (1440, 900)];

const HEADER: &str = "text widths are the monospace upper bound: a panel that fits here fits in the page, and a near miss here may fit there; chrome sizes are one row of each strip, so a pane may be shorter in the page; views written as HTML flow are laid out by the browser's CSS and are listed as unmeasured";

/// One thing a view pane stacks, as `layouts` reads it.
enum Item<'a> {
    Panel(String, Option<&'a wb_panel::Node>),
    Framed(String, &'a DomNode),
    Unmeasured(String, &'static str),
}

const HTML_FLOW: &str = "written as HTML flow, laid out by the browser's CSS (the live-page bridge measures it)";
const FORM: &str = "the page's generated form is HTML flow, laid out by the browser's CSS";

/// `layouts [size=<w>x<h>]`: every size asked for, or the three defaults.
pub(crate) fn layouts(host: &Host, size: Option<&str>, rows: &mut Vec<Row>) -> Status {
    let sizes = match size {
        None => DEFAULT_SIZES.to_vec(),
        Some(s) => match parse_size(s) {
            Some(one) => vec![one],
            None => {
                return Status::error(
                    UNRESOLVED,
                    format!("`size={s}` is not <w>x<h> in whole pixels"),
                    "write `size=390x844`",
                );
            }
        },
    };
    rows.push(Row::Layout(HEADER.to_owned()));
    for (w, h) in sizes {
        one_size(host, f64::from(w), f64::from(h), rows);
    }
    Status::Ok
}

fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    let whole = |n: &str| n.parse::<u32>().ok().filter(|n| *n > 0);
    Some((whole(w)?, whole(h)?))
}

fn px(n: f64) -> String {
    format!("{}", n.round() as i64)
}

/// A pane's name as the commands say it: a view's own, or a fixed pane's.
fn pane_name(host: &Host, p: &crate::chrome::dock::Pane) -> String {
    FIXED
        .iter()
        .find(|(_, h)| *h == p.host)
        .map(|(n, _)| (*n).to_owned())
        .or_else(|| (p.host == page::ASK_HOST).then(|| "ask".to_owned()))
        .or_else(|| {
            let slot = (0..view_count(host)).find(|&i| page::view_host(i) == p.host)?;
            view_name(host, slot)
        })
        .unwrap_or_else(|| p.title.clone())
}

fn view_count(host: &Host) -> usize {
    host.run
        .live()
        .map(|l| l.views().len())
        .or_else(|| host.run.bench().map(|b| b.views().len()))
        .unwrap_or(0)
}

fn view_name(host: &Host, slot: usize) -> Option<String> {
    if let Some(l) = host.run.live() {
        return l.views().get(slot).map(|v| v.name.clone());
    }
    host.run
        .bench()?
        .views()
        .get(slot)
        .map(|n| super::print::book_spelling(n))
}

/// What view `slot` holds, to be measured.
fn held(host: &Host, slot: usize) -> Vec<Item<'_>> {
    if let Some(live) = host.run.live() {
        let Some(v) = live.views().get(slot) else {
            return Vec::new();
        };
        if v.kind == bench_check::UiEntryKind::Panel {
            return vec![Item::Panel(v.name.clone(), live.panel_node(slot))];
        }
        return match live.view_dom(slot) {
            Some(d) if is_framed(d) => vec![Item::Framed(v.name.clone(), d)],
            Some(_) => vec![Item::Unmeasured(v.name.clone(), HTML_FLOW)],
            None => vec![Item::Unmeasured(v.name.clone(), FORM)],
        };
    }
    let Some(bench) = host.run.bench() else {
        return Vec::new();
    };
    let name = bench.views().get(slot).cloned().unwrap_or_default();
    let panels = bench.pane_panels(slot);
    match bench.pane_shows(slot) {
        Some(crate::live_bench::PaneShows::Layers(layers)) => {
            let stacked = layers.len() > 1;
            layers
                .into_iter()
                .map(|(part, view, dom)| {
                    let label = if stacked {
                        format!("{name}/{view}")
                    } else {
                        view.to_owned()
                    };
                    if let Some((_, _, node)) = panels.iter().find(|(p, v, _)| *p == part && *v == view) {
                        return Item::Panel(label, *node);
                    }
                    match dom {
                        Some(d) if is_framed(d) => Item::Framed(label, d),
                        _ => Item::Unmeasured(label, HTML_FLOW),
                    }
                })
                .collect()
        }
        Some(_) => vec![Item::Unmeasured(
            name,
            "a text or form pane, laid out by the browser's CSS",
        )],
        None => Vec::new(),
    }
}

fn one_size(host: &Host, w: f64, h: f64, rows: &mut Vec<Row>) {
    let dock = host.editor.dock();
    let arranged = metrics::arrange(dock.layout(), w, h, page::PANE_EDITOR);
    let at = format!("{}x{}", px(w), px(h));
    let how = if arranged.narrow {
        format!(
            "one column of sections (the dock is at or under {} px)",
            metrics::NARROW_PX
        )
    } else {
        let tiles = dock.layout().tiles().len();
        format!("splits, {tiles} tile(s) under a {} px bar", px(metrics::BAR_PX))
    };
    rows.push(Row::Layout(format!("window {at}: {how}")));
    for size in &arranged.panes {
        let Some(pane) = dock.panes().iter().find(|p| p.id == size.pane) else {
            continue;
        };
        let name = pane_name(host, pane);
        rows.push(Row::Layout(format!("  {name}  {}", describe(size))));
        let Some(slot) = (0..view_count(host)).find(|&i| page::view_host(i) == pane.host) else {
            continue;
        };
        for item in held(host, slot) {
            measure(&at, size, item, rows);
        }
    }
}

fn describe(s: &PaneSize) -> String {
    let hidden = if s.shown {
        ""
    } else {
        "  (a hidden tab: sized as when chosen)"
    };
    match s.h {
        Some(h) => format!("{}x{}{hidden}", px(s.w), px(h)),
        None => format!("{} wide, as tall as its content{hidden}", px(s.w)),
    }
}

fn measure(at: &str, pane: &PaneSize, item: Item<'_>, rows: &mut Vec<Row>) {
    match item {
        Item::Unmeasured(name, why) => rows.push(Row::Layout(format!("    {name}: unmeasured, {why}"))),
        Item::Framed(name, dom) => framed(&name, dom, rows),
        Item::Panel(name, None) => rows.push(Row::Layout(format!("    {name}: a panel not rendered yet, unmeasured"))),
        Item::Panel(name, Some(node)) => {
            let inset = 2.0 * PANEL_BORDER_PX;
            let cell_w = (pane.w - 2.0 * PANE_PAD - inset).max(0.0);
            let cell_h = pane.h.map_or(PANEL_MIN_PX, |h| (h - 2.0 * PANE_PAD).max(PANEL_MIN_PX)) - inset;
            panel(at, &name, node, (cell_w, cell_h), rows);
        }
    }
}

/// A panel solved at its pane's size: what does not fit, as a note, or as a warning where the author wrote it must.
fn panel(at: &str, name: &str, node: &wb_panel::Node, cell: (f64, f64), rows: &mut Vec<Row>) {
    let size = format!("{}x{}", px(cell.0), px(cell.1));
    let inspected = match wb_panel::inspect(node, cell.0, cell.1, &Monospace) {
        Ok(i) => i,
        Err(e) => {
            rows.push(Row::Note(format!("{at} {name}: not solved at {size}: {}", e.0)));
            return;
        }
    };
    let root = &inspected.solved.root;
    if !inspected.solved.diagnostics.is_empty() {
        rows.push(Row::Note(format!(
            "{at} {name}: the panel has {} mistake(s) and is not drawn; `wb preview` names them",
            inspected.solved.diagnostics.len()
        )));
        return;
    }
    let mut findings = 0;
    for p in &inspected.problems {
        findings += 1;
        let more = match p.paths.len() {
            0 | 1 => String::new(),
            n => format!(" and {} more", n - 1),
        };
        let unseen = if p.unseen { " (scrolled out of sight)" } else { "" };
        let fault = declared::fault(root, p);
        let wrote = fault
            .as_ref()
            .map_or_else(String::new, |f| format!(" (you wrote {} on {})", f.declared, f.path));
        let line = format!(
            "{at} {name} at {size}: {} at {}{more}: {}{unseen}{wrote}  fix: {}",
            p.kind.as_str(),
            p.path,
            p.detail,
            p.fix
        );
        rows.push(if fault.is_some() {
            Row::Warn(line)
        } else {
            Row::Note(line)
        });
    }
    let wrapped = wrapped_texts(root);
    if let Some(first) = wrapped.first() {
        findings += 1;
        rows.push(Row::Note(format!(
            "{at} {name} at {size}: {} text(s) wrap onto more than one line, the first at {first}",
            wrapped.len()
        )));
    }
    if findings == 0 {
        rows.push(Row::Layout(format!(
            "    {name}: panel solved at {size}, nothing overflows"
        )));
    } else {
        rows.push(Row::Layout(format!(
            "    {name}: panel solved at {size}, {findings} finding(s)"
        )));
    }
}

/// The paths of the texts the solver wrapped, outer first.
fn wrapped_texts(root: &SolvedBox) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(b: &SolvedBox, out: &mut Vec<String>) {
        if b.kind == NodeType::Text && b.lines.as_ref().is_some_and(|l| l.len() > 1) {
            out.push(b.path.clone());
        }
        for c in &b.children {
            walk(c, out);
        }
    }
    walk(root, &mut out);
    out
}

fn is_framed(dom: &DomNode) -> bool {
    layer(dom, "frame").is_some()
}

fn layer<'a>(n: &'a DomNode, which: &str) -> Option<&'a DomNode> {
    if n.attrs.get("wb-layer").is_some_and(|w| w == which) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| layer(k, which))
}

/// A framed view: elements of its geometry whose points are outside the frame, and lifted elements placed outside it.
fn framed(name: &str, dom: &DomNode, rows: &mut Vec<Row>) {
    let Some(frame) = layer(dom, "frame") else { return };
    let Some(view) = frame
        .attrs
        .get("viewBox")
        .map(|v| {
            v.split_whitespace()
                .filter_map(|n| n.parse::<f64>().ok())
                .collect::<Vec<_>>()
        })
        .filter(|v| v.len() == 4)
    else {
        return;
    };
    let mut out = Vec::new();
    outside(frame, &view, false, name, &mut out);
    // lifted elements sit at a percent of the box
    for k in &dom.kids {
        if k.attrs.get("wb-layer").is_some_and(|w| w == "at") {
            let pct = |a: &str| k.attrs.get(a).and_then(|v| v.trim_end_matches('%').parse::<f64>().ok());
            let off = |v: Option<f64>| v.is_some_and(|v| !(0.0..=100.0).contains(&v));
            if off(pct("x")) || off(pct("y")) {
                out.push(format!(
                    "a lifted element at {}%, {}%",
                    pct("x").unwrap_or(0.0),
                    pct("y").unwrap_or(0.0)
                ));
            }
        }
    }
    if out.is_empty() {
        rows.push(Row::Layout(format!(
            "    {name}: framed view, every element inside its box"
        )));
        return;
    }
    let shown: Vec<&str> = out.iter().take(5).map(String::as_str).collect();
    let more = if out.len() > 5 {
        format!(" and {} more", out.len() - 5)
    } else {
        String::new()
    };
    rows.push(Row::Layout(format!(
        "    {name}: framed view, {} element(s) outside its box",
        out.len()
    )));
    rows.push(Row::Note(format!(
        "{name}: {} element(s) land outside the view's box: {}{more}",
        out.len(),
        shown.join("; ")
    )));
}

/// The geometry elements of `n` that lie outside `view` (`x y w h`; y mirrored under a flipped group).
fn outside(n: &DomNode, view: &[f64], flipped: bool, path: &str, out: &mut Vec<String>) {
    let (vx, vy, vw, vh) = (view[0], view[1], view[2], view[3]);
    let (lo_y, hi_y) = if flipped { (-(vy + vh), -vy) } else { (vy, vy + vh) };
    let num = |k: &str| {
        n.attrs
            .get(k)
            .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
    };
    let mut points: Vec<(f64, f64)> = Vec::new();
    if let (Some(x), Some(y)) = (num("cx"), num("cy")) {
        points.push((x, y));
    } else if let (Some(x), Some(y)) = (num("x"), num("y")) {
        points.push((x, y));
        if let (Some(w), Some(h)) = (num("width"), num("height")) {
            points.push((x + w, y + h));
        }
    }
    for (a, b) in [("x1", "y1"), ("x2", "y2")] {
        if let (Some(x), Some(y)) = (num(a), num(b)) {
            points.push((x, y));
        }
    }
    if let Some(&(x, y)) = points
        .iter()
        .find(|(x, y)| *x < vx - 0.01 || *x > vx + vw + 0.01 || *y < lo_y - 0.01 || *y > hi_y + 0.01)
    {
        let tag = n.tag().unwrap_or("element");
        let at = n
            .key
            .as_deref()
            .map_or_else(|| path.to_owned(), |k| format!("{path}/{k}"));
        out.push(format!("a {tag} at {at} lands at ({}, {})", round1(x), round1(y)));
    }
    let flips = flipped || n.attrs.get("transform").is_some_and(|t| t.contains("scale(1 -1)"));
    for k in &n.kids {
        outside(k, view, flips, path, out);
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests;
