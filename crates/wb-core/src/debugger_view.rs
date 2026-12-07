//! The Debugger pane drawn: the call picker, Prev and Next, the slider, the step in force, the step table (a window
//! around it) and the steps grouped by line. [`Debugger::render`] clears the pane's host and draws it whole; the pane is
//! small beside the editor and a person moves a step at a time, so a diff would only add a second code path.

use crate::debugger::{Debugger, Reaction};
use crate::nodes::Nodes;
use std::collections::BTreeMap;
use wb_abi::schema::event;
use wb_commands::debugger::Step;

/// Rows of the step table drawn: the step in force and the ones around it.
pub const WINDOW: usize = 100;
/// Line groups drawn.
pub const MAX_GROUPS: usize = 200;
/// Characters of a step's source a row shows.
const SNIPPET: usize = 60;

/// The nodes the pane listens on, from its last draw.
#[derive(Default)]
pub struct Ids {
    picker: u32,
    prev: u32,
    next: u32,
    slider: u32,
    /// Each drawn table row: its node and the step it names.
    rows: Vec<(u32, usize)>,
    /// Each drawn line group: its node and its first step.
    groups: Vec<(u32, usize)>,
}

fn snippet(s: &Step) -> String {
    let one: String = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > SNIPPET {
        let cut: String = one.chars().take(SNIPPET).collect();
        format!("{cut}...")
    } else {
        one
    }
}

impl Debugger {
    /// Draws the pane into `host`: clears it first, then listens on its controls.
    pub fn render(&mut self, n: &mut Nodes, host: u32) {
        self.ids = Ids::default();
        n.clear(host);
        let root = n.el(host, "div", &[("class", "debugger")]);
        let bar = n.el(root, "div", &[("class", "debugger-bar")]);
        let labels: Vec<String> = self.calls.iter().map(|c| c.label()).collect();
        let picker = n.el(
            bar,
            "select",
            &[("class", "debugger-picker"), ("aria-label", "Call to step")],
        );
        for (i, l) in labels.iter().enumerate() {
            let selected = if self.chosen == Some(i) { "true" } else { "false" };
            n.el_text(
                picker,
                "option",
                &[("value", &i.to_string()), ("data-selected", selected)],
                l,
            );
        }
        n.listen(picker, event::CHANGE);
        self.ids.picker = picker;
        let len = self.trace.as_ref().map_or(0, |t| t.steps.len());
        let prev = n.el_text(bar, "button", &[("class", "debugger-prev"), ("type", "button")], "Prev");
        let next = n.el_text(bar, "button", &[("class", "debugger-next"), ("type", "button")], "Next");
        for (id, off) in [(prev, self.at == 0), (next, self.at + 1 >= len)] {
            if off || len == 0 {
                n.attr(id, "disabled", "true");
            }
            n.listen(id, event::CLICK);
        }
        self.ids.prev = prev;
        self.ids.next = next;
        let max = len.saturating_sub(1).to_string();
        let slider = n.el(
            bar,
            "input",
            &[
                ("class", "debugger-slider"),
                ("type", "range"),
                ("min", "0"),
                ("max", &max),
                ("step", "1"),
                ("value", &self.at.to_string()),
                ("aria-label", "Step"),
            ],
        );
        n.listen(slider, event::INPUT);
        self.ids.slider = slider;
        let Some(t) = &self.trace else {
            let msg = self.failure.as_deref().unwrap_or("Pick a call to step it.");
            n.el_text(root, "p", &[("class", "debugger-note")], msg);
            return;
        };
        let cut = if t.truncated() {
            format!(", cut: {} ran in all", t.total)
        } else {
            String::new()
        };
        let head = format!("step {} of {} (cap {}{cut})", self.at + 1, len, t.cap);
        n.el_text(root, "p", &[("class", "debugger-count")], &head);
        let end = match &t.end {
            wb_commands::debugger::End::Value(v) => format!("result {v}"),
            wb_commands::debugger::End::Failed(v) => format!("failed {v}"),
            wb_commands::debugger::End::Trap(tr) => format!("trap {}: {}", tr.kind.code(), tr.kind.message()),
        };
        n.el_text(root, "p", &[("class", "debugger-end")], &end);
        let from = self.at.saturating_sub(WINDOW / 2).min(len.saturating_sub(WINDOW));
        let table = n.el(root, "div", &[("class", "debugger-steps"), ("role", "list")]);
        for (i, s) in t.steps.iter().enumerate().skip(from).take(WINDOW) {
            let class = if i == self.at {
                "debugger-row current"
            } else {
                "debugger-row"
            };
            let row = n.el(
                table,
                "div",
                &[
                    ("class", class),
                    ("role", "listitem"),
                    ("data-depth", &s.depth.to_string()),
                    ("aria-current", if i == self.at { "step" } else { "false" }),
                ],
            );
            let place = format!("{}:{}", s.line, s.column);
            let cells = [
                ("n", (i + 1).to_string()),
                ("kind", s.kind.word().to_string()),
                ("func", s.func.clone()),
                ("place", place),
                ("src", snippet(s)),
                ("value", s.value.as_ref().map_or(String::new(), |v| format!("= {v}"))),
            ];
            for (c, text) in cells {
                n.el_text(row, "span", &[("class", &format!("debugger-{c}"))], &text);
            }
            n.listen(row, event::CLICK);
            self.ids.rows.push((row, i));
        }
        // steps grouped by line: the first step of each (file, line) and how many ran there
        let mut groups: BTreeMap<(u32, usize), (usize, usize)> = BTreeMap::new();
        for (i, s) in t.steps.iter().enumerate() {
            groups.entry((s.file, s.line)).or_insert((i, 0)).1 += 1;
        }
        let mut order: Vec<_> = groups.into_iter().collect();
        order.sort_by_key(|(_, (first, _))| *first);
        n.el_text(root, "h3", &[("class", "debugger-by-line")], "By line");
        let list = n.el(root, "div", &[("class", "debugger-lines"), ("role", "list")]);
        for ((_, line), (first, count)) in order.into_iter().take(MAX_GROUPS) {
            let g = n.el(list, "div", &[("class", "debugger-line"), ("role", "listitem")]);
            n.el_text(g, "span", &[("class", "debugger-lineno")], &format!("line {line}"));
            n.el_text(g, "span", &[("class", "debugger-src")], &snippet(&t.steps[first]));
            n.el_text(
                g,
                "span",
                &[("class", "debugger-count")],
                &format!("{count} step{}", if count == 1 { "" } else { "s" }),
            );
            n.listen(g, event::CLICK);
            self.ids.groups.push((g, first));
        }
    }

    /// An event on a node of the last draw. `value` is the control's text (`INPUT`) or the chosen option's index
    /// (`CHANGE`); a click has none.
    pub fn event(&mut self, node: u32, kind: u32, value: &str) -> Reaction {
        let (prev, next, slider, picker) = (self.ids.prev, self.ids.next, self.ids.slider, self.ids.picker);
        match kind {
            event::CLICK if node == prev => self.back(),
            event::CLICK if node == next => self.forward(),
            event::CLICK => {
                let to = self
                    .ids
                    .rows
                    .iter()
                    .chain(self.ids.groups.iter())
                    .find(|(id, _)| *id == node)
                    .map(|(_, i)| *i);
                to.map_or(Reaction::None, |i| self.go(i))
            }
            event::INPUT if node == slider => value.parse::<usize>().map_or(Reaction::None, |i| self.go(i)),
            event::CHANGE if node == picker => value.parse::<usize>().map_or(Reaction::None, |i| self.pick(i)),
            _ => Reaction::None,
        }
    }
}
