//! The text form of an inspected panel: the tree, the errors and the problems, kept short. Siblings that differ only
//! in data print once with a count, and a fault repeated across them is one line.

use crate::node::NodeType;
use crate::solve::{Diagnostic, Inspected, SolvedBox};
use crate::tree::{DATA, Shapes, canonical, every, hidden, repeats};
use crate::values::{num, round, stringify};
use std::collections::{HashMap, HashSet};
use wb_base::Value;

fn brief(v: &Value) -> String {
    stringify(v)
}

fn more(count: usize) -> String {
    if count > 1 {
        format!(" and {} more like it", count - 1)
    } else {
        String::new()
    }
}

fn at(b: &SolvedBox) -> String {
    format!("{},{}", num(round(b.x)), num(round(b.y)))
}

/// One box's line.
fn describe(b: &SolvedBox) -> String {
    let mut parts = vec![format!(
        "{} {} {}x{}",
        b.kind.as_str(),
        at(b),
        num(round(b.w)),
        num(round(b.h))
    )];
    let first_line = || {
        b.lines
            .as_ref()
            .and_then(|l| l.first())
            .map_or(String::new(), |l| l.text.clone())
    };
    if b.kind == NodeType::Text {
        let shown = if b.props.flag("wrap") {
            b.text.clone().unwrap_or_default()
        } else {
            first_line()
        };
        parts.push(brief(&Value::string(shown)));
    }
    if b.kind == NodeType::Button {
        parts.push(brief(&Value::string(first_line())));
    }
    for (name, value) in b.props.iter() {
        if name == "width" || name == "height" {
            continue;
        }
        // A string from data, a key, must not break the line.
        let shown = match value {
            _ if name == "columns" => b
                .columns
                .iter()
                .flatten()
                .map(|c| num(*c))
                .collect::<Vec<_>>()
                .join(","),
            Value::String(s) if !s.contains(['\r', '\n']) => s.clone(),
            v => brief(v),
        };
        parts.push(if *value == Value::Bool(true) {
            name.to_string()
        } else {
            format!("{name}={shown}")
        });
    }
    if let Some(c) = b.content {
        parts.push(format!("(content {} high)", num(round(c))));
    }
    parts.join(" ")
}

fn drawn(
    b: &SolvedBox,
    indent: &str,
    gone: &HashSet<String>,
    parent: Option<&SolvedBox>,
    shapes: &mut Shapes,
) -> Vec<String> {
    let mark = if gone.contains(&b.path) && !parent.is_some_and(|p| gone.contains(&p.path)) {
        " (scrolled out of sight)"
    } else {
        ""
    };
    let mut out = vec![format!("{indent}{}{mark}", describe(b))];
    if b.kind == NodeType::Text && b.props.flag("wrap") {
        out.extend(b.lines.iter().flatten().map(|l| format!("{indent}  | {}", l.text)));
    }
    let same = repeats(b, shapes, crate::tree::COLLAPSE);
    let labels = b.props.labels();
    for (i, child) in b.children.iter().enumerate() {
        let members = &same[i];
        if members.as_ref().is_some_and(|m| m[0] != i) {
            continue;
        }
        if b.kind == NodeType::Tabs {
            out.push(format!(
                "{indent}  tab {}",
                brief(&Value::string(labels.get(i).cloned().unwrap_or_default()))
            ));
        }
        let inner = format!("{indent}{}", if b.kind == NodeType::Tabs { "    " } else { "  " });
        out.extend(drawn(child, &inner, gone, Some(b), shapes));
        if let Some(m) = members {
            let last = &b.children[m[m.len() - 1]];
            let unseen = m.iter().filter(|&&x| gone.contains(&b.children[x].path)).count();
            let tail = if unseen > 0 {
                format!("; {unseen} of {} scrolled out of sight", m.len())
            } else {
                String::new()
            };
            out.push(format!(
                "{indent}  … {} more like {}, the last at {}{tail}",
                m.len() - 1,
                child.path,
                at(last)
            ));
        }
    }
    out
}

/// A message as errors group it: what follows its first ": " and every number is data, not a different mistake.
fn pattern(message: &str) -> String {
    let head = message.split_once(": ").map_or(message, |(h, _)| h);
    let chars: Vec<char> = head.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        if chars[i] == '-' {
            i += 1;
        }
        if i < chars.len() && chars[i].is_ascii_digit() {
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.push('#');
        } else {
            i = start + 1;
            out.push(chars[start]);
        }
    }
    out
}

/// The errors, one that repeats across like boxes counted.
fn errors(root: &SolvedBox, diagnostics: &[Diagnostic]) -> Vec<String> {
    let paths = canonical(root, &DATA, crate::tree::COLLAPSE);
    let boxes: HashSet<String> = every(root).iter().map(|b| b.path.clone()).collect();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut found: Vec<Vec<&Diagnostic>> = Vec::new();
    for d in diagnostics {
        let place = if boxes.contains(&d.path) {
            paths.get(&d.path).cloned().unwrap_or_else(|| d.path.clone())
        } else {
            d.path.clone()
        };
        let key = format!("{} {place} {} {}", d.code, d.fix, pattern(&d.message));
        let n = *index.entry(key).or_insert(found.len());
        if n == found.len() {
            found.push(Vec::new());
        }
        found[n].push(d);
    }
    found
        .iter()
        .flat_map(|g| {
            [
                format!("  {} {}{}  {}", g[0].code, g[0].path, more(g.len()), g[0].message),
                format!("    fix: {}", g[0].fix),
            ]
        })
        .collect()
}

/// The lines of a preview, and whether there is nothing to fix. It prints no heading: a caller names the view, the
/// state and the size.
pub fn report(inspected: &Inspected) -> (Vec<String>, bool) {
    let root = &inspected.solved.root;
    let diagnostics = &inspected.solved.diagnostics;
    let mut shapes = Shapes::new(&DATA);
    let mut lines = drawn(root, "", &hidden(root), None, &mut shapes);
    if !diagnostics.is_empty() {
        lines.push("errors:".into());
        lines.extend(errors(root, diagnostics));
    }
    lines.push(
        if inspected.problems.is_empty() {
            "problems: none"
        } else {
            "problems:"
        }
        .into(),
    );
    for p in &inspected.problems {
        let unseen = if p.unseen { " (scrolled out of sight)" } else { "" };
        lines.push(format!(
            "  {} {}  {}{}  {}{unseen}",
            p.number,
            p.kind.as_str(),
            p.path,
            more(p.paths.len()),
            p.detail
        ));
        lines.push(format!("    fix: {}", p.fix));
    }
    (lines, diagnostics.is_empty() && inspected.problems.is_empty())
}
