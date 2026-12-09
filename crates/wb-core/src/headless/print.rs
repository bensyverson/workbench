//! What the page shows, as rows (`print`, `diagnostics`, `names`), and a block or a batch as text or JSON (the wb run
//! design, section 5, with the rulings' `--json` and cascaded status): both forms are made from the same typed rows.

use super::codes::{DIAGNOSTIC_ERROR, NO_RUN, UNRESOLVED};
use super::host::Host;
use super::{Row, Status};
use crate::live_bench::PaneShows;
use crate::page;
use wb_base::Severity;
use wb_ui::dom::DomNode;

/// The panes the kit draws in every page, by the name `print pane=` and `show pane=` take, and their hosts.
pub(crate) const FIXED: &[(&str, u32)] = &[
    ("editor", page::EDITOR_HOST),
    ("run", page::RUN_HOST),
    ("diagnostics", page::DIAG_HOST),
    ("timeline", page::TIMELINE_HOST),
    ("debugger", page::DEBUGGER_HOST),
];

/// A workbench view's name as the book writes it, `<part>.<view>`, from the dock's key `<part>.view.<view>`. Either
/// spelling goes in; this one comes out, and the dock key stays inside the page.
pub(crate) fn book_spelling(name: &str) -> String {
    // a stack's pane is named by each of its views, `a.view.face + b.view.needle`
    name.replace(".view.", ".")
}

/// `el=<pane>/<path>` with its pane in the book's spelling.
pub(crate) fn book_path(path: &str) -> String {
    match path.split_once('/') {
        Some((pane, rest)) => format!("{}/{rest}", book_spelling(pane)),
        None => book_spelling(path),
    }
}

/// What one view pane of the run shows, for `print` and `names`.
pub(super) enum Shown<'a> {
    /// Rendered trees (a view, a panel, a stack's layers).
    Trees(Vec<&'a DomNode>),
    /// A pane that stacks panels: each panel's solved tree (read as the boxes' text), then any views' trees.
    Panels(Vec<&'a wb_panel::Node>, Vec<&'a DomNode>),
    /// A part's `text` hook (a workbench's text pane), or every part's (`.text`).
    Text(Option<&'a str>),
    /// What the kit drew as rows (the params form, `.controls`, `.state`): read from the mirror.
    Drawn,
}

/// The run's view panes, in the page's order: each one's name, its host and what it shows.
pub(super) fn panes(host: &Host) -> Vec<(String, u32, Shown<'_>)> {
    if let Some(live) = host.run.live() {
        return live
            .views()
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let shown = match (live.panel_node(i), live.view_dom(i)) {
                    (Some(p), d) => Shown::Panels(vec![p], d.into_iter().collect()),
                    (None, Some(d)) => Shown::Trees(vec![d]),
                    (None, None) => Shown::Drawn,
                };
                (v.name.clone(), page::view_host(i), shown)
            })
            .collect();
    }
    if let Some(bench) = host.run.bench() {
        return bench
            .views()
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let shown = match bench.pane_shows(i) {
                    Some(PaneShows::Layers(ls)) => {
                        let panels: Vec<_> = bench.pane_panels(i).into_iter().filter_map(|(_, _, n)| n).collect();
                        let trees = ls.into_iter().filter_map(|(_, _, d)| d).collect();
                        if panels.is_empty() {
                            Shown::Trees(trees)
                        } else {
                            Shown::Panels(panels, trees)
                        }
                    }
                    Some(PaneShows::Part(p)) => Shown::Text(Some(p)),
                    Some(PaneShows::Texts) => Shown::Text(None),
                    _ => Shown::Drawn,
                };
                (book_spelling(name), page::view_host(i), shown)
            })
            .collect();
    }
    Vec::new()
}

/// The run's view panes by name, and the host each is drawn in.
pub(crate) fn view_hosts(host: &Host) -> Vec<(String, u32)> {
    panes(host).into_iter().map(|(n, id, _)| (n, id)).collect()
}

/// The `text` rows of `part` (a single Program's part is its open `let`), or of every part when `None`.
pub(crate) fn text_rows(host: &mut Host, part: Option<&str>, rows: &mut Vec<Row>) -> Result<(), Status> {
    let parts: Vec<String> = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => vec![l.program().to_owned()],
        (None, Some(b)) => match part {
            Some(p) => vec![p.to_owned()],
            None => b.part_names().to_vec(),
        },
        (None, None) => Vec::new(),
    };
    for p in parts {
        let text = match host.run.live_mut() {
            Some(l) => l.text_hook(),
            None => host
                .run
                .bench_mut()
                .map_or_else(|| Err("no run".into()), |b| b.text_hook(&p)),
        };
        match text {
            Ok(t) => rows.extend(t.lines().map(|l| Row::Text {
                part: p.clone(),
                line: l.to_owned(),
            })),
            Err(why) => {
                return Err(Status::error(
                    NO_RUN,
                    format!("part `{p}`'s text hook could not be read: {why}"),
                    "run `diagnostics` to see the run's stop",
                ));
            }
        }
    }
    Ok(())
}

/// A `tab=` that names no tab of any panel in scope (the pane named, else every pane), with the tabs there are.
fn unknown_tab(host: &Host, pane: Option<&str>, tab: &str) -> Option<Status> {
    let mut labels = Vec::new();
    for (n, _, shown) in panes(host) {
        if let Shown::Panels(panels, _) = shown
            && pane.is_none_or(|p| p == n)
        {
            labels.extend(panels.iter().flat_map(|p| super::panel_text::labels(p)));
        }
    }
    if labels.iter().any(|l| l == tab) {
        return None;
    }
    let tip = if labels.is_empty() {
        "no panel in scope has a tabs box".to_owned()
    } else {
        format!(
            "the tabs are {}",
            labels.iter().map(|l| quote_always(l)).collect::<Vec<_>>().join(", ")
        )
    };
    Some(Status::error(UNRESOLVED, format!("no tab \"{tab}\""), tip))
}

/// `print [pane=<p>] [tab=<label>]`: the text hooks and every view pane, or the one pane named; `tab` shows another tab
/// of each tabs box that has it.
pub(crate) fn print(host: &mut Host, pane: Option<&str>, tab: Option<&str>, rows: &mut Vec<Row>) -> Status {
    let has_run = host.run.live().is_some() || host.run.bench().is_some();
    let pane = pane.map(book_spelling);
    let pane = pane.as_deref();
    if let Some(t) = tab
        && let Some(e) = unknown_tab(host, pane, t)
    {
        return e;
    }
    let Some(name) = pane else {
        if has_run && let Err(e) = text_rows(host, None, rows) {
            return e;
        }
        let mut out = Vec::new();
        for (name, id, shown) in panes(host) {
            match shown {
                Shown::Trees(trees) => view_rows(&name, &trees, &mut out),
                Shown::Panels(panels, trees) => panel_rows(&name, &panels, &trees, tab, &mut out),
                // the text panes said their parts' text above
                Shown::Text(_) => {}
                Shown::Drawn => out.extend(mirror_rows(host, &name, id)),
            }
        }
        rows.extend(out);
        return Status::Ok;
    };
    let program = host.run.live().map(|l| l.program().to_owned());
    if program.as_deref() == Some(name)
        || host
            .run
            .bench()
            .is_some_and(|b| b.part_names().iter().any(|p| p == name))
    {
        return match text_rows(host, Some(name), rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
    }
    let mut out = Vec::new();
    let mut found = false;
    let mut text_of: Option<Option<String>> = None;
    for (n, id, shown) in panes(host) {
        if n != name {
            continue;
        }
        found = true;
        match shown {
            Shown::Trees(trees) => view_rows(&n, &trees, &mut out),
            Shown::Panels(panels, trees) => panel_rows(&n, &panels, &trees, tab, &mut out),
            Shown::Text(p) => text_of = Some(p.map(str::to_owned)),
            Shown::Drawn => out.extend(mirror_rows(host, &n, id)),
        }
    }
    if let Some(part) = text_of {
        return match text_rows(host, part.as_deref(), rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
    }
    if !found && let Some((n, id)) = FIXED.iter().find(|(n, _)| *n == name) {
        out.extend(mirror_rows(host, n, *id));
        found = true;
    }
    if !found {
        let mut known: Vec<String> = panes(host).into_iter().map(|(n, _, _)| n).collect();
        known.extend(FIXED.iter().map(|(n, _)| (*n).to_owned()));
        return Status::error(
            UNRESOLVED,
            format!("no pane `{name}`"),
            format!("the panes are {}; `names` lists them", known.join(", ")),
        );
    }
    rows.extend(out);
    Status::Ok
}

/// A panel is read, not outlined: its boxes' text in reading order (`panel_text`), then any view the pane also stacks.
fn panel_rows(pane: &str, panels: &[&wb_panel::Node], trees: &[&DomNode], tab: Option<&str>, out: &mut Vec<Row>) {
    for p in panels {
        out.extend(super::panel_text::lines(p, tab).into_iter().map(|line| Row::View {
            pane: pane.to_owned(),
            line,
        }));
    }
    view_rows(pane, trees, out);
}

fn view_rows(pane: &str, trees: &[&DomNode], out: &mut Vec<Row>) {
    for t in trees {
        out.extend(wb_commands::view_rows(t).into_iter().map(|line| Row::View {
            pane: pane.to_owned(),
            line,
        }));
    }
}

fn mirror_rows(host: &Host, pane: &str, id: u32) -> Vec<Row> {
    host.mirror
        .lines(id)
        .into_iter()
        .map(|line| Row::Pane {
            pane: pane.to_owned(),
            line,
        })
        .collect()
}

/// `diagnostics`: the page's Diagnostics rows exactly, as it prints them to the console; an error row fails the command.
pub(crate) fn diagnostics(host: &mut Host, rows: &mut Vec<Row>) -> Status {
    let list = host.editor.diagnostics();
    rows.extend(list.iter().map(|e| Row::Diag(e.console_line())));
    let errors = list.iter().filter(|e| e.severity == Severity::Error).count();
    if errors == 0 {
        return Status::Ok;
    }
    Status::error(
        DIAGNOSTIC_ERROR,
        format!(
            "the Diagnostics list has {errors} error{}",
            if errors == 1 { "" } else { "s" }
        ),
        "fix each error row above; `wb help <code>` explains a code",
    )
}

/// A value as a line writes it: bare, or quoted when it holds a space, `=`, a quote or a backslash.
pub(super) fn quoted(v: &str) -> String {
    if !v.is_empty() && !v.contains([' ', '=', '"', '\\', '#']) {
        return v.to_owned();
    }
    quote_always(v)
}

pub(super) fn quote_always(v: &str) -> String {
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A number as a person writes it: no trailing zeros.
pub(super) fn number(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
