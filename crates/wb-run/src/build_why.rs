//! The why text (the retired JS build module's `why`, format version 2): a pure formatter from build events to text an
//! agent reads cold. It says what rebuilt and into which revision, at which boundary, what input
//! changed, what the key and the declarations did, and who sees the new revision. A function of the
//! events alone, so a replay gives the same text.

use crate::build_event::{BuildEvent, Cause, Change, Diff};
use crate::seconds::Seconds;

/// A time with seconds beside it when it is not whole: `T=1/3 (0.333 s)`, `T=1 s`.
pub fn time_text(t: Seconds) -> String {
    let text = t.text();
    if !text.contains('/') {
        return format!("T={text} s");
    }
    let secs = format!("{:.3}", t.as_f64());
    let secs = secs.trim_end_matches('0').trim_end_matches('.');
    format!("T={text} ({secs} s)")
}

fn list(items: &[String]) -> String {
    items.join(", ")
}

fn cause_text(c: &Cause) -> String {
    match c {
        Cause::Kit { from, to } => format!("the kit version changed, {from} to {to}"),
        Cause::Program { from, to } => format!("the Program changed, {from} to {to}"),
        Cause::Budget { from, to } => format!(
            "the build budget changed, steps {} depth {} cells {} to steps {} depth {} cells {}",
            from.steps, from.depth, from.cells, to.steps, to.depth, to.cells
        ),
        Cause::Package { name, from, to } => {
            let k = |k: &Option<String>| k.as_deref().map_or("none".to_string(), short);
            format!("package {name}: key {} to {}", k(from), k(to))
        }
        Cause::Param { name } => format!("the param {name} was set to a value build-time code reads"),
        Cause::Read { label, change } => {
            let how = match change {
                Change::Added => "was read for the first time",
                Change::Removed => "was no longer read",
                Change::Changed => "changed",
            };
            format!("{label} {how}")
        }
    }
}

fn short(k: &str) -> String {
    match k.strip_prefix("sha256-") {
        Some(b) if b.chars().count() > 6 => format!("sha256-{}…", b.chars().take(6).collect::<String>()),
        _ => k.to_string(),
    }
}

fn diff_line(name: &str, d: &Diff) -> String {
    let mut parts = Vec::new();
    for (word, items) in [("changed", &d.changed), ("added", &d.added), ("removed", &d.removed)] {
        if !items.is_empty() {
            parts.push(format!("{word} {}", list(items)));
        }
    }
    parts.push(format!("{} unchanged", d.unchanged.len()));
    format!("{name}: {}", parts.join("; "))
}

fn at(e: &BuildEvent) -> String {
    let before = time_text(e.boundary.before);
    match e.boundary.after {
        Some(a) if a == e.boundary.before => format!("right after instant {}", time_text(a)),
        Some(a) => format!("after instant {}, before instant {before}", time_text(a)),
        None => format!("before the first instant, {before}"),
    }
}

/// One build as a block of lines.
pub fn format_build(e: &BuildEvent) -> String {
    let mut out = Vec::new();
    let rev = e.revision;
    if !e.ok {
        out.push(format!(
            "build {} FAILED {}; {}@{} keeps running",
            e.part,
            at(e),
            e.part,
            rev.before
        ));
        for d in &e.diagnostics {
            out.push(format!("  diagnostic: {d}"));
        }
    } else if !e.changed {
        out.push(format!(
            "build {}@{} {}: rebuilt, nothing changed; revision kept",
            e.part,
            rev.after,
            at(e)
        ));
    } else {
        out.push(format!("build {}@{} {}", e.part, rev.after, at(e)));
    }
    if !e.causes.is_empty() {
        out.push(format!(
            "  because: {}",
            e.causes.iter().map(cause_text).collect::<Vec<_>>().join("; ")
        ));
    }
    let after = e.key.after.as_ref().map_or("none".to_string(), |k| k.short());
    out.push(format!("  key: {} to {after}", e.key.before.short()));
    if e.changed || !e.ok {
        out.push(format!("  {}", diff_line("reads", &e.reads)));
        out.push(format!("  {}", diff_line("decls", &e.decls)));
    }
    if !e.consumers.is_empty() {
        out.push(format!(
            "  consumers: {} read {}@{} before the boundary and {}@{} from it",
            list(&e.consumers),
            e.part,
            rev.before,
            e.part,
            rev.after
        ));
    }
    out.join("\n")
}

/// The builds of `part` (all when `None`) from `since` on (their boundary at or after it), each as a
/// block, under a head with their count and the revision now.
pub fn why(events: &[BuildEvent], part: Option<&str>, since: Option<Seconds>) -> String {
    let mine: Vec<&BuildEvent> = events
        .iter()
        .filter(|e| part.is_none_or(|p| e.part == p))
        .filter(|e| since.is_none_or(|s| e.boundary.before >= s))
        .collect();
    let name = part.unwrap_or("the run");
    let head = if mine.is_empty() {
        format!("why {name}: no rebuilds")
    } else {
        let n = mine.len();
        let s = if n == 1 { "" } else { "s" };
        let from = since.map_or(String::from(" in the run log"), |t| format!(" since {}", time_text(t)));
        let now = part
            .and_then(|_| mine.last())
            .map_or(String::new(), |e| format!("; {}@{} now", e.part, e.revision.after));
        format!("why {name}: {n} rebuild{s}{from}{now}")
    };
    std::iter::once(head)
        .chain(mine.iter().map(|e| format_build(e)))
        .collect::<Vec<_>>()
        .join("\n")
}
