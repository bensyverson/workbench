//! `wb preview` of a render view: its nodes as markup, the gestures they carry and what the render check says of them.

use bench_check::{Checked, DeclInfo, DeclRef};
use bench_rt::Val;
use std::collections::BTreeMap;
use wb_abi::schema::{VIEW_NODE_BASE, hold_mark};
use wb_ui::dom::{DomNode, Kind};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::view::View;

/// The most characters of a node written on one line before its children get lines of their own.
const LINE: usize = 100;
/// The most characters of a gesture's value that is shown.
const VALUE: usize = 120;

/// A view laid out: its markup and gestures as rows, and whether the render check found anything.
pub(crate) struct Rendered {
    pub(crate) lines: Vec<String>,
    pub(crate) clean: bool,
}

/// The tree as one line a node where it is short, else its tag, its children and its closing tag.
fn markup(n: &DomNode, depth: usize, out: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    let whole = n.markup();
    let Kind::Element { tag, svg } = &n.kind else {
        out.push(format!("{indent}{whole}"));
        return;
    };
    if n.kids.is_empty() || whole.chars().count() <= LINE {
        out.push(format!("{indent}{whole}"));
        return;
    }
    // The tag's own text, which `markup` writes with nothing inside.
    let mut shell = DomNode::element(tag, *svg);
    shell.attrs = n.attrs.clone();
    let close = format!("</{tag}>");
    let shell = shell.markup();
    out.push(format!("{indent}{}", shell.strip_suffix(&close).unwrap_or(&shell)));
    for k in &n.kids {
        markup(k, depth + 1, out);
    }
    out.push(format!("{indent}{close}"));
}

fn shorten(s: String) -> String {
    if s.chars().count() <= VALUE {
        s
    } else {
        format!("{}…", s.chars().take(VALUE).collect::<String>())
    }
}

/// A gesture value as an author writes it: `send(pick, {7})`, not the kit's `Gesture` case or tuple. A record a
/// gesture carries is already text (`{7}`), so its field names are not at hand.
fn spelled(c: &Checked, kind: &str, val: &Val) -> String {
    let arg = |v: &Val| match v {
        Val::Str(s) => s.to_string(),
        other => other.show_in(c),
    };
    let call =
        |name: &str, fields: &[Val]| format!("{name}({})", fields.iter().map(arg).collect::<Vec<_>>().join(", "));
    match val {
        Val::Case(r) => {
            let name = match c.decl(r.decl) {
                Some(DeclInfo::Union { cases }) => cases.get(r.index as usize).map(|k| k.name.to_string()),
                _ => None,
            };
            call(&name.unwrap_or_else(|| kind.to_string()), &r.fields)
        }
        Val::Record(r) => call(kind, &r.fields),
        // what the page's own marks make for a hold (`controls_view::gesture`): the Control, then `hold:<index>`
        Val::Tuple(t) => match t.as_slice() {
            [_, control, Val::Str(role), ..] => match role.strip_prefix("hold:") {
                Some(index) => call("hold", &[control.clone(), Val::str(index)]),
                None => call(kind, &[control.clone(), Val::str(role)]),
            },
            _ => val.show_in(c),
        },
        other => other.show_in(c),
    }
}

/// Each node that holds a gesture: where it is, and the gesture as the author writes it.
fn gestures(c: &Checked, n: &DomNode, path: &str, out: &mut Vec<String>) {
    if n.holds.is_none()
        && let Some(g) = &n.gestures
    {
        if let Some(on) = &g.on {
            let kind = format!("{:?}", on.kind).to_lowercase();
            out.push(format!("  {path}  on: {}", shorten(spelled(c, &kind, &on.val))));
        }
        for (what, v) in [("drag", &g.drag), ("over", &g.over)] {
            if let Some(v) = v {
                out.push(format!("  {path}  {what}: {}", shorten(spelled(c, what, v))));
            }
        }
    }
    for (i, k) in n.kids.iter().enumerate() {
        if let Some(tag) = k.tag() {
            gestures(c, k, &format!("{path}/{tag}[{i}]"), out);
        }
    }
}

/// The tree without the page's own mark on a hold element (`data-hold`): it says "this element is a hold", which the
/// gestures list says better, and read in markup it looks like a pad that is down, which a sample (no run) never has.
fn without_marks(n: &DomNode) -> DomNode {
    let mut m = n.clone();
    m.attrs.remove(hold_mark::ATTR);
    m.kids = n.kids.iter().map(without_marks).collect();
    m
}

/// A rendered tree as `wb preview --markup` writes it: a line a node where it is short, else its tag, its children and its
/// closing tag, without the page's hold marks. `wb run`'s `print` uses it for a view drawn on the run's state.
pub fn view_rows(dom: &DomNode) -> Vec<String> {
    let mut out = Vec::new();
    markup(&without_marks(dom), 0, &mut out);
    out
}

/// What the tree holds, as one row: its elements by tag, its text nodes and the size of its markup.
fn summary(dom: &DomNode) -> String {
    fn walk(n: &DomNode, tags: &mut BTreeMap<String, usize>, text: &mut usize) {
        match &n.kind {
            Kind::Text(_) => *text += 1,
            Kind::Element { tag, .. } => *tags.entry(tag.clone()).or_default() += 1,
        }
        for k in &n.kids {
            walk(k, tags, text);
        }
    }
    let (mut tags, mut text) = (BTreeMap::new(), 0);
    walk(dom, &mut tags, &mut text);
    let mut by_count: Vec<(&String, &usize)> = tags.iter().collect();
    by_count.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let census: Vec<String> = by_count.iter().take(6).map(|(t, n)| format!("{t} {n}")).collect();
    let more = by_count.len().saturating_sub(6);
    format!(
        "markup: {} elements ({}{}), {text} text nodes, {} characters; `--markup` prints it",
        tags.values().sum::<usize>(),
        census.join(", "),
        if more > 0 {
            format!(", {more} more kinds")
        } else {
            String::new()
        },
        dom.markup().chars().count()
    )
}

/// A view's result drawn as the page draws it (read, landed in its frame, lowered), then written as rows.
pub(crate) fn render(
    c: &Checked,
    val: &Val,
    extent: Option<&Val>,
    root: DeclRef,
    frame: Option<&str>,
    markup_rows: bool,
) -> Result<Rendered, String> {
    let reader = Reader::new(c);
    let node = reader
        .node(val)
        .map_err(|e| format!("the view's result is no node: {e:?}"))?;
    let extent = match extent.zip(frame) {
        Some((v, frame)) => Some(
            reader
                .extent_of(v, root, frame)
                .map_err(|e| format!("the frame's extent is no extent: {e:?}"))?,
        ),
        None => None,
    };
    let mut view = View::new(1, VIEW_NODE_BASE, 1_000_000);
    let rendered = view.render(&node, extent.as_ref(), &Options::default()).map_err(|t| {
        format!(
            "the view made {} nodes, more than a view can hold ({})",
            t.nodes, t.span
        )
    })?;
    let mut lines = Vec::new();
    for f in &rendered.findings {
        lines.push(format!("{} {}", f.code, f.message));
        lines.push(format!("  fix: {}", f.fix));
    }
    match view.dom() {
        Some(dom) => {
            if markup_rows {
                markup(&without_marks(dom), 0, &mut lines);
            } else {
                lines.push(summary(dom));
            }
            let mut held = Vec::new();
            let root = dom.tag().map_or(String::new(), str::to_string);
            gestures(c, dom, &root, &mut held);
            if held.is_empty() {
                lines.push("gestures: none".to_string());
            } else {
                lines.push("gestures:".to_string());
                lines.extend(held);
            }
        }
        None => lines.push("the view drew nothing".to_string()),
    }
    Ok(Rendered {
        lines,
        clean: rendered.findings.is_empty(),
    })
}
