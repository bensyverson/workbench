//! The Run pane's package half (leaf GUsoRN), the run worker's own: Presets (each package's examples, a button that opens one
//! alone as the Program) and Tests (each example and refusal, pass, fail or running, and why a case failed). It is a
//! `wb_ui::view::View` over an id range of its own, drawn into the host the editor core placed (`page::RUN_EXTRA`); it holds
//! only what it last drew. The Actions section of leaf XbeuRt joins it.

use crate::page::RUN_EXTRA;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_abi::{Event, Patch};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The run worker's range slot for this pane (2 is the Timeline, 4 the status line, 7 the Debugger).
pub const SLOT: u32 = 5;

/// The attributes that say what a button opens.
const OPEN_LABEL: &str = "data-wb-open-package";
const OPEN_PKG: &str = "data-wb-open-package-number";
const OPEN_PATH: &str = "data-wb-open-path";
const RUN_ACTION: &str = "data-wb-run-action";
const CANCEL_ACTION: &str = "data-wb-cancel-action";

/// One case of the Tests row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestLine {
    pub label: String,
    pub path: String,
    pub refusal: bool,
    /// `None` while it has not run.
    pub pass: Option<bool>,
    pub detail: String,
}

/// What the pane shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageView {
    pub presets: Vec<Preset>,
    pub tests: Vec<TestLine>,
    /// The actions of the Program's `ui` blocks.
    pub actions: Vec<ActionLine>,
}

/// An example a person can open alone as the Program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preset {
    pub label: String,
    /// The package's number in the open workbench: two packages may share a label.
    pub pkg: u32,
    pub path: String,
}

/// One button of the Actions section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActionLine {
    pub label: String,
    /// How far along it is in percent, while it runs.
    pub running: Option<u32>,
    /// How the last run came out, or why it did not.
    pub line: String,
}

/// What an event on the pane asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Open file `path` of package number `pkg` (named `label`) alone as the Program.
    Open { label: String, pkg: u32, path: String },
    /// Run action number `0` of the list.
    Run(usize),
    /// Stop the running action number `0`.
    Cancel(usize),
}

pub struct PackagePane {
    view: View,
    drawn: Option<PackageView>,
}

impl Default for PackagePane {
    fn default() -> PackagePane {
        PackagePane::new()
    }
}

impl PackagePane {
    pub fn new() -> PackagePane {
        PackagePane {
            view: View::new(RUN_EXTRA, VIEW_NODE_BASE + SLOT * VIEW_NODE_SPAN, VIEW_NODE_SPAN),
            drawn: None,
        }
    }

    /// The patches that make the host show `state`; none when it already does. A state with no package shows nothing.
    pub fn draw(&mut self, state: PackageView) -> Vec<Patch> {
        if self.drawn.as_ref() == Some(&state) || (self.drawn.is_none() && state == PackageView::default()) {
            return Vec::new();
        }
        let patches = if state == PackageView::default() {
            self.view.reset()
        } else {
            self.view.show(section(&state)).unwrap_or_default()
        };
        self.drawn = Some(state);
        patches
    }

    /// Whether `node` is one the pane made.
    pub fn owns(&self, node: u32) -> bool {
        self.view.node(node).is_some()
    }

    /// What `ev` asks: a press on a Preset's button.
    pub fn ask(&self, ev: &Event) -> Option<Ask> {
        if ev.kind != event::ACTIVATE {
            return None;
        }
        let n = self.view.node(ev.node)?;
        if let Some(i) = n.attrs.get(RUN_ACTION) {
            return i.parse().ok().map(Ask::Run);
        }
        if let Some(i) = n.attrs.get(CANCEL_ACTION) {
            return i.parse().ok().map(Ask::Cancel);
        }
        Some(Ask::Open {
            label: n.attrs.get(OPEN_LABEL)?.clone(),
            pkg: n.attrs.get(OPEN_PKG)?.parse().ok()?,
            path: n.attrs.get(OPEN_PATH)?.clone(),
        })
    }

    /// The node id of action `i`'s button (or its Cancel while it runs), as drawn now.
    pub fn action_node(&self, i: usize, cancel: bool) -> Option<u32> {
        fn find(n: &DomNode, key: &str, i: &str) -> Option<u32> {
            if n.attrs.get(key).is_some_and(|v| v == i) {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, key, i))
        }
        let key = if cancel { CANCEL_ACTION } else { RUN_ACTION };
        find(self.view.dom()?, key, &i.to_string())
    }

    /// The node id of the button that opens `path` of package number `pkg` (named `label`), as drawn now.
    pub fn preset_node(&self, label: &str, pkg: u32, path: &str) -> Option<u32> {
        fn find(n: &DomNode, label: &str, pkg: &str, path: &str) -> Option<u32> {
            if n.attrs.get(OPEN_LABEL).is_some_and(|l| l == label)
                && n.attrs.get(OPEN_PKG).is_some_and(|k| k == pkg)
                && n.attrs.get(OPEN_PATH).is_some_and(|p| p == path)
            {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, label, pkg, path))
        }
        find(self.view.dom()?, label, &pkg.to_string(), path)
    }

    /// The tree as markup, for a test to read.
    pub fn markup(&self) -> String {
        self.view.dom().map(DomNode::markup).unwrap_or_default()
    }
}

fn el(tag: &str, class: &str, kids: Vec<DomNode>) -> DomNode {
    let mut n = DomNode::element(tag, false);
    if !class.is_empty() {
        n = n.with_attr("class", class);
    }
    n.with_kids(kids)
}

fn text(s: &str) -> DomNode {
    DomNode::text(s)
}

fn section(s: &PackageView) -> DomNode {
    let mut kids = Vec::new();
    if !s.presets.is_empty() {
        let buttons = s
            .presets
            .iter()
            .map(|Preset { label, pkg, path }| {
                let mut b = DomNode::element("button", false)
                    .with_attr("type", "button")
                    .with_attr("title", &format!("Open {path} of {label} alone as the Program"))
                    .with_attr(OPEN_LABEL, label)
                    .with_attr(OPEN_PKG, &pkg.to_string())
                    .with_attr(OPEN_PATH, path)
                    .with_kids(vec![text(path)]);
                b.listens = vec![event::ACTIVATE];
                b
            })
            .collect();
        kids.push(el(
            "div",
            "wb-presets",
            vec![
                el("h3", "", vec![text("Presets")]),
                el("div", "wb-preset-list", buttons),
            ],
        ));
    }
    if !s.tests.is_empty() {
        let rows = s
            .tests
            .iter()
            .map(|t| {
                let (state, class) = match t.pass {
                    None => ("running", "wb-test"),
                    Some(true) => ("pass", "wb-test pass"),
                    Some(false) => ("fail", "wb-test fail"),
                };
                let what = if t.refusal { "refusal" } else { "example" };
                let mut line = vec![
                    el("span", "state", vec![text(state)]),
                    el("span", "what", vec![text(&format!("{} {what} {}", t.label, t.path))]),
                ];
                if !t.detail.is_empty() {
                    line.push(el("span", "why", vec![text(&t.detail)]));
                }
                el("div", class, line)
            })
            .collect();
        kids.push(el(
            "div",
            "wb-tests",
            vec![el("h3", "", vec![text("Tests")]), el("div", "wb-test-list", rows)],
        ));
    }
    if !s.actions.is_empty() {
        let rows = s
            .actions
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut b = DomNode::element("button", false)
                    .with_attr("type", "button")
                    .with_attr(RUN_ACTION, &i.to_string())
                    .with_kids(vec![text(&a.label)]);
                b.listens = vec![event::ACTIVATE];
                if a.running.is_some() {
                    b = b.with_attr("disabled", "");
                }
                let mut row = vec![b];
                if let Some(p) = a.running {
                    row.push(el("span", "wb-progress", vec![text(&format!("{p}%"))]));
                    let mut c = DomNode::element("button", false)
                        .with_attr("type", "button")
                        .with_attr(CANCEL_ACTION, &i.to_string())
                        .with_kids(vec![text("Cancel")]);
                    c.listens = vec![event::ACTIVATE];
                    row.push(c);
                }
                if !a.line.is_empty() {
                    row.push(el("span", "wb-action-line", vec![text(&a.line)]));
                }
                el("div", "wb-action", row)
            })
            .collect();
        kids.push(el(
            "div",
            "wb-actions",
            vec![el("h3", "", vec![text("Actions")]), el("div", "wb-action-list", rows)],
        ));
    }
    el("div", "wb-package-pane", kids)
}
