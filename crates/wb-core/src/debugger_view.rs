//! The Debugger pane drawn: the call picker, Prev and Next, the slider, the step in force, the step table (a window
//! around it) and the steps grouped by line.
//!
//! [`Debugger::draw`] is what the run worker calls: a new call, trace or failure draws the pane whole; a move of the step
//! draws only its body (the count, the table and the lines) and the controls' state, so the slider a person is dragging,
//! and the picker they chose from, are never replaced under them. The ids a draw uses start at the base it is given and
//! a move starts again at the body's first, so the pane never walks out of its range however long it is stepped.

use crate::debugger::{Debugger, Draw, Reaction};
use crate::nodes::Nodes;
use std::collections::BTreeMap;
use wb_abi::Patch;
use wb_abi::schema::event;
use wb_commands::debugger::Step;

/// Rows of the step table drawn at most: the step in force and the ones after it.
pub const WINDOW: usize = 100;
/// Steps before the one in force the table starts with, so that in a short scrolling table the current row is in view.
const BEFORE: usize = 3;
/// Line groups drawn.
pub const MAX_GROUPS: usize = 200;
/// Characters of a step's source a row shows.
const SNIPPET: usize = 60;
/// Characters of a value (a row's, or the call's result) the pane shows: a list the size of a prescription would bury the
/// table. `wb bench trace` prints a value whole.
const VALUE_CHARS: usize = 120;
/// What the picker's first option says while no call is chosen; the options after it are the calls, in order.
const PLACEHOLDER: &str = "Pick a call";

/// The nodes the pane listens on, from its last draw.
#[derive(Default)]
pub struct Ids {
    picker: u32,
    prev: u32,
    next: u32,
    slider: u32,
    /// The node the body is drawn in, and the first id its nodes take.
    body: u32,
    body_base: u32,
    /// Each drawn table row: its node and the step it names.
    rows: Vec<(u32, usize)>,
    /// Each drawn line group: its node and its first step.
    groups: Vec<(u32, usize)>,
}

/// `text` cut to `max` characters, with `...` when it was cut.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() > max {
        let cut: String = text.chars().take(max).collect();
        format!("{cut}...")
    } else {
        text.to_owned()
    }
}

fn snippet(s: &Step) -> String {
    let one: String = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
    clip(&one, SNIPPET)
}

impl Debugger {
    /// What the page needs to show the pane now: the patches since its last draw (none when nothing changed). `base` is the
    /// first node id the pane may take, `host` the node it is drawn in.
    pub fn draw(&mut self, base: u32, host: u32) -> Vec<Patch> {
        let what = std::mem::replace(&mut self.pending, Draw::Nothing);
        match what {
            Draw::Nothing => Vec::new(),
            Draw::Whole => {
                let mut n = Nodes::new(base);
                self.render(&mut n, host);
                n.take()
            }
            Draw::Body => {
                let mut n = Nodes::new(self.ids.body_base);
                self.controls_state(&mut n);
                self.render_body(&mut n);
                n.take()
            }
        }
    }

    /// Draws the pane into `host`: clears it first, then listens on its controls.
    pub fn render(&mut self, n: &mut Nodes, host: u32) {
        self.ids = Ids::default();
        self.pending = Draw::Nothing;
        self.undrawn = false;
        n.clear(host);
        let root = n.el(
            host,
            "div",
            &[
                ("class", "debugger"),
                // the arrows are the pane's own while it has the focus: a Program's keys do not take them
                (wb_abi::schema::key_mark::ATTR, wb_abi::schema::key_mark::SLIDER),
            ],
        );
        let bar = n.el(root, "div", &[("class", "debugger-bar")]);
        let labels: Vec<String> = self.calls.iter().map(|c| c.label()).collect();
        let picker = n.el(
            bar,
            "select",
            &[("class", "debugger-picker"), ("aria-label", "Call to step")],
        );
        // `selected` is a live property the page sets by the attribute being there, whatever its value: only the chosen
        // option carries it
        let option = |n: &mut Nodes, value: &str, on: bool, text: &str| {
            let mut attrs = vec![("value", value)];
            if on {
                attrs.push(("selected", "true"));
            }
            n.el_text(picker, "option", &attrs, text);
        };
        option(n, "", self.chosen.is_none(), PLACEHOLDER);
        for (i, l) in labels.iter().enumerate() {
            option(n, &i.to_string(), self.chosen == Some(i), l);
        }
        n.listen(picker, event::CHANGE_VALUE);
        self.ids.picker = picker;
        let prev = n.el_text(bar, "button", &[("class", "debugger-prev"), ("type", "button")], "Prev");
        let next = n.el_text(bar, "button", &[("class", "debugger-next"), ("type", "button")], "Next");
        for id in [prev, next] {
            n.listen(id, event::ACTIVATE);
        }
        self.ids.prev = prev;
        self.ids.next = next;
        let slider = n.el(
            bar,
            "input",
            &[
                ("class", "debugger-slider"),
                ("type", "range"),
                ("min", "0"),
                ("step", "1"),
                ("aria-label", "Step"),
            ],
        );
        n.listen(slider, event::INPUT);
        self.ids.slider = slider;
        self.controls_state(n);
        self.ids.body = n.el(root, "div", &[("class", "debugger-body")]);
        self.ids.body_base = n.next_id();
        self.render_body(n);
    }

    /// The controls' state at the step in force: what Prev and Next can do, and the slider's span and place.
    fn controls_state(&mut self, n: &mut Nodes) {
        let len = self.trace.as_ref().map_or(0, |t| t.steps.len());
        for (id, off) in [(self.ids.prev, self.at == 0), (self.ids.next, self.at + 1 >= len)] {
            if off || len == 0 {
                n.attr(id, "disabled", "true");
            } else {
                n.patches.push(Patch::RemoveAttr {
                    id,
                    name: "disabled".into(),
                });
            }
        }
        n.attr(self.ids.slider, "max", &len.saturating_sub(1).to_string());
        n.attr(self.ids.slider, "value", &self.at.to_string());
    }

    /// The body: the count, how the call ended, the step table and the steps by line.
    fn render_body(&mut self, n: &mut Nodes) {
        self.ids.rows.clear();
        self.ids.groups.clear();
        let (root, len) = (self.ids.body, self.trace.as_ref().map_or(0, |t| t.steps.len()));
        n.clear(root);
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
            wb_commands::debugger::End::Value(v) => format!("result {}", clip(v, VALUE_CHARS)),
            wb_commands::debugger::End::Failed(v) => format!("failed {}", clip(v, VALUE_CHARS)),
            wb_commands::debugger::End::Trap(tr) => {
                use bench_rt::TrapKind;
                let b = t.budget;
                // A budget trap here is the Debugger's own small budget, not necessarily the run's: say so.
                let limit = match tr.kind {
                    TrapKind::Steps => format!(
                        " (the Debugger steps a call for at most {} steps; the run's own budget may be larger)",
                        b.steps
                    ),
                    TrapKind::Cells => format!(
                        " (the Debugger steps a call for at most {} cells; the run's own budget may be larger)",
                        b.cells
                    ),
                    TrapKind::Depth => format!(" (the Debugger steps a call at most {} deep)", b.depth),
                    _ => String::new(),
                };
                format!("trap {}: {}{limit}", tr.kind.code(), tr.kind.message())
            }
        };
        n.el_text(root, "p", &[("class", "debugger-end")], &end);
        let from = self.at.saturating_sub(BEFORE);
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
                (
                    "value",
                    s.value
                        .as_ref()
                        .map_or(String::new(), |v| format!("= {}", clip(v, VALUE_CHARS))),
                ),
            ];
            for (c, text) in cells {
                n.el_text(row, "span", &[("class", &format!("debugger-{c}"))], &text);
            }
            n.listen(row, event::ACTIVATE);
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
            n.listen(g, event::ACTIVATE);
            self.ids.groups.push((g, first));
        }
    }

    /// Whether `node` is one the last draw made.
    pub fn owns(&self, node: u32) -> bool {
        let i = &self.ids;
        node != 0
            && ([i.picker, i.prev, i.next, i.slider, i.body].contains(&node)
                || i.rows.iter().chain(i.groups.iter()).any(|(id, _)| *id == node))
    }

    /// An event on a node of the last draw, as the page sends it to the run worker: `ACTIVATE` for a button, a row or a
    /// group (no value), `INPUT` or `CHANGE_VALUE` for the slider (its text) and `CHANGE_VALUE` for the picker (the chosen
    /// option's value: a call's index, or empty for the placeholder).
    pub fn event(&mut self, node: u32, kind: u32, value: &str) -> Reaction {
        let (prev, next, slider, picker) = (self.ids.prev, self.ids.next, self.ids.slider, self.ids.picker);
        match kind {
            event::ACTIVATE if node == prev => self.back(),
            event::ACTIVATE if node == next => self.forward(),
            event::ACTIVATE => {
                let to = self
                    .ids
                    .rows
                    .iter()
                    .chain(self.ids.groups.iter())
                    .find(|(id, _)| *id == node)
                    .map(|(_, i)| *i);
                to.map_or(Reaction::None, |i| self.go(i))
            }
            event::INPUT | event::CHANGE_VALUE if node == slider => {
                value.parse::<usize>().map_or(Reaction::None, |i| self.go(i))
            }
            event::CHANGE_VALUE if node == picker => value.parse::<usize>().map_or(Reaction::None, |i| self.pick(i)),
            _ => Reaction::None,
        }
    }
}
