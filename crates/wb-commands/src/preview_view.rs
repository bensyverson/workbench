//! `wb preview` of a render view: its nodes as markup, the gestures they carry and what the render check says of them.

use bench_check::Checked;
use bench_rt::Val;
use wb_abi::schema::VIEW_NODE_BASE;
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

/// Each node that holds a gesture: where it is, and the gesture as the run made it.
fn gestures(n: &DomNode, path: &str, out: &mut Vec<String>) {
    if n.holds.is_none()
        && let Some(g) = &n.gestures
    {
        if let Some(on) = &g.on {
            out.push(format!(
                "  {path}  on {} {}",
                format!("{:?}", on.kind).to_lowercase(),
                shorten(on.val.show())
            ));
        }
        for (what, v) in [("drag", &g.drag), ("over", &g.over)] {
            if let Some(v) = v {
                out.push(format!("  {path}  {what} {}", shorten(v.show())));
            }
        }
    }
    for (i, k) in n.kids.iter().enumerate() {
        if let Some(tag) = k.tag() {
            gestures(k, &format!("{path}/{tag}[{i}]"), out);
        }
    }
}

/// A view's result drawn as the page draws it (read, landed in its frame, lowered), then written as rows.
pub(crate) fn render(c: &Checked, val: &Val, extent: Option<&Val>) -> Result<Rendered, String> {
    let reader = Reader::new(c);
    let node = reader
        .node(val)
        .map_err(|e| format!("the view's result is no node: {e:?}"))?;
    let extent = match extent {
        Some(v) => Some(
            reader
                .extent(v)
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
            markup(dom, 0, &mut lines);
            let mut held = Vec::new();
            let root = dom.tag().map_or(String::new(), str::to_string);
            gestures(dom, &root, &mut held);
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
