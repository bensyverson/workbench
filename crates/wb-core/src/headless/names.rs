//! `names`: everything a command can name, as a line ready to run.

use super::host::Host;
use super::print::{FIXED, number, panes, quoted};
use super::{NameKind, Row, Status};

/// `names`: everything a command can name, as a line ready to run.
pub(crate) fn names(host: &mut Host, rows: &mut Vec<Row>) -> Status {
    let mut name = |kind: NameKind, line: String, about: String| rows.push(Row::Name { kind, line, about });
    for (n, _, _) in panes(host) {
        name(NameKind::Pane, format!("show pane={}", quoted(&n)), String::new());
    }
    for (n, _) in FIXED {
        name(NameKind::Pane, format!("show pane={n}"), String::new());
    }
    if let Some(l) = host.run.live() {
        name(
            NameKind::Program,
            format!("open name={}", quoted(l.program())),
            "open now".into(),
        );
    }
    let (controls, sliders) = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => (l.controls().to_vec(), l.sliders()),
        (None, Some(b)) => (b.controls().to_vec(), b.sliders()),
        (None, None) => (Vec::new(), Vec::new()),
    };
    for c in &controls {
        name(
            NameKind::Control,
            format!("control name={}", quoted(&c.name)),
            control_about(c),
        );
    }
    for s in &sliders {
        name(
            NameKind::Param,
            // no value: the range's low end is not where the param stands, and a param may have no range
            format!("set param={} value=<number>", quoted(&s.name)),
            format!(
                "{}{}",
                s.range.map_or_else(
                    || "range unknown".to_owned(),
                    |(lo, hi)| format!("{}...{}", number(lo), number(hi))
                ),
                if s.int { " whole" } else { "" }
            ),
        );
    }
    let actions = match host.run.live_mut() {
        Some(l) => l.actions(),
        None => host.run.bench_mut().map(|b| b.actions()).unwrap_or_default(),
    };
    for a in actions {
        let n = if a.part.is_empty() {
            a.name
        } else {
            format!("{}.{}", a.part, a.name)
        };
        name(NameKind::Action, format!("action name={}", quoted(&n)), a.label);
    }
    for (line, about) in super::addressing::element_names(host) {
        rows.push(Row::Name {
            kind: NameKind::Element,
            line,
            about,
        });
    }
    Status::Ok
}

/// What a Control takes, so a line is written without guessing: its kind, a number's range and step, a choice's members, a
/// vector's component count.
fn control_about(c: &wb_ui::controls::Control) -> String {
    use wb_ui::controls::FieldTy;
    let mut s = c.kind.name().to_owned();
    match c.schema.field("value").map(|f| &f.ty) {
        Some(FieldTy::F64 { lo, hi }) | Some(FieldTy::Int { lo, hi }) if lo.is_finite() && hi.is_finite() => {
            s.push_str(&format!(" range {}...{}", number(*lo), number(*hi)));
        }
        Some(FieldTy::Member(members)) => s.push_str(&format!(" members {}", members.join(", "))),
        Some(FieldTy::Vec(n)) => s.push_str(&format!(" components {n}")),
        _ => {}
    }
    if matches!(c.schema.field("value").map(|f| &f.ty), Some(FieldTy::Int { .. })) {
        s.push_str(" whole");
    }
    if let Some(step) = c.step() {
        s.push_str(&format!(" step {}", number(step)));
    }
    // where a commit lands in the text, so a Control wired to the wrong field is seen before it is used
    let mut to: Vec<&str> = c.to.iter().map(String::as_str).collect();
    to.extend(c.instances.iter().flatten().filter_map(|i| i.to.as_deref()));
    if !to.is_empty() {
        s.push_str(&format!(", writes {}", to.join(", ")));
    }
    s
}
