//! The editor core's panes as pure functions of their state to a `DomNode` tree, each shown through a `wb_ui::view::View` over
//! its host and its own id range, so a frame carries only what changed between two states (the design's question 6).
//! The Editor pane's text layer is not here: it is `Patch::Editor`, a sibling of the bar's host.
//!
//! A node a person acts on carries a key (`undo`, `redo`, `download`, `file`, `fn`, `d<i>`); an event names a node id and
//! [`Panes::key_at`] reads the key back.

use super::tree::Tree;
use crate::diagnostics::Entry;
use crate::page;
use crate::result::{Outcome, render};
use wb_abi::Patch;
use wb_abi::schema::event;
use wb_base::Severity;
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The editor-core pane numbers whose id ranges these views take (pane 1 is the dock's frame).
const BAR: u32 = 2;
const DIAGNOSTICS: u32 = 3;
const STATUS: u32 = 4;
const RUN: u32 = 5;
const RANGE: u32 = 1 << 20;

/// Findings a list shows; the tab's count is the whole list.
pub const MAX_ROWS: usize = 500;

/// What the Editor pane's bar shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarState {
    /// The texts of the open workbench, in the picker's order.
    pub files: Vec<FileRow>,
    pub shown: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Why the shown text cannot be edited, when it cannot.
    pub read_only: Option<String>,
    /// The shown file belongs to a package, so Download package has one to give.
    pub in_package: bool,
    /// How the last save came out, shown beside the Download buttons.
    pub download_line: String,
}

/// One text in the picker: the Program first, then each package's files under the package's heading.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileRow {
    pub path: String,
    /// The package's heading (its label, numbered when two packages share one); `None` for the Program.
    pub group: Option<String>,
    pub role: String,
    /// Why the file cannot be edited, when it cannot.
    pub read_only: Option<String>,
}

impl FileRow {
    fn caption(&self) -> String {
        match &self.read_only {
            Some(why) => format!("{} ({}, read only: {why})", self.path, self.role),
            None => format!("{} ({})", self.path, self.role),
        }
    }
}

/// What the Run pane shows: the function picker (the functions with no parameters) and the run's result.
#[derive(Clone, Debug, PartialEq)]
pub struct RunState {
    pub functions: Vec<String>,
    pub chosen: Option<String>,
    pub outcome: Option<Outcome>,
    /// The Programs of the file the page can open (its `pub let`s with views), and the one open now. The picker shows when
    /// the file has more than one.
    pub programs: Vec<String>,
    pub program: Option<String>,
}

fn button(t: &mut Tree, key: &str, label: &str, title: &str, off: bool) {
    let b = t.el(0, "button", &[("type", "button"), ("title", title)]);
    if off {
        t.node(b).attrs.insert("disabled".into(), String::new());
    }
    t.text(b, label);
    let n = t.node(b);
    n.key = Some(key.to_owned());
    n.listens = vec![event::CLICK];
}

pub fn editor_bar(s: &BarState) -> DomNode {
    let mut t = Tree::new("div", &[("class", "wb-editor-bar")]);
    let pick = t.el(0, "select", &[("aria-label", "File to show")]);
    {
        let n = t.node(pick);
        n.key = Some("file".into());
        n.listens = vec![event::CHANGE];
        n.props.insert("value".into(), s.shown.to_string());
    }
    let mut open: Option<(&str, usize)> = None;
    for (i, f) in s.files.iter().enumerate() {
        let parent = match (&f.group, open) {
            (Some(g), Some((name, at))) if name == g => at,
            (Some(g), _) => {
                let at = t.el(pick, "optgroup", &[("label", g.as_str())]);
                open = Some((g.as_str(), at));
                at
            }
            (None, _) => {
                open = None;
                pick
            }
        };
        let value = i.to_string();
        let mut attrs = vec![("value", value.as_str())];
        if i == s.shown {
            attrs.push(("selected", ""));
        }
        let o = t.el_text(parent, "option", &attrs, &f.caption());
        t.node(o).key = Some(format!("f{i}"));
    }
    button(&mut t, "undo", "Undo", "Undo (Cmd+Z)", !s.can_undo);
    button(&mut t, "redo", "Redo", "Redo (Cmd+Shift+Z)", !s.can_redo);
    button(
        &mut t,
        "download",
        "Download page",
        "Download this page as one file",
        false,
    );
    button(
        &mut t,
        "download_package",
        "Download package",
        "Download the shown file's package as one bundle",
        !s.in_package,
    );
    if !s.download_line.is_empty() {
        t.el_text(0, "span", &[("class", "wb-download-line")], &s.download_line);
    }
    if let Some(why) = &s.read_only {
        t.el_text(0, "span", &[("class", "wb-readonly")], &format!("read only: {why}"));
    }
    t.finish()
}

/// The bar's fixed nodes: the root and the picker, and each button's own and its label's.
const BAR_FIXED: usize = 2 + 4 * 2;
/// What one row of the picker costs: its `option` and the text in it.
const BAR_ROW: usize = 2;
/// What one of the bar's optional lines costs: its `span` and the text in it.
const BAR_LINE: usize = 2;

/// How many nodes the bar's tree makes for `s` (leaf Ty07Wu), so a pane can refuse a state whose tree would pass its
/// range before it builds it: the fixed nodes, one row's cost a row, one for each heading a row opens, and one line's
/// cost for each optional line. Held to what `editor_bar` really makes by `the_bar_node_count_is_what_the_builder_makes`.
pub fn bar_nodes(s: &BarState) -> usize {
    // a heading opens at a row whose group is not the one open (`editor_bar`'s own rule, from the Program's none)
    let mut open: Option<&str> = None;
    let mut headings = 0;
    for f in &s.files {
        match (&f.group, open) {
            (Some(g), Some(now)) if g == now => {}
            (Some(_), _) => {
                headings += 1;
                open = f.group.as_deref();
            }
            (None, _) => open = None,
        }
    }
    BAR_FIXED
        + s.files.len() * BAR_ROW
        + headings
        + usize::from(!s.download_line.is_empty()) * BAR_LINE
        + usize::from(s.read_only.is_some()) * BAR_LINE
}

/// The tab's title: the pane's name and the number of errors and warnings (a note is listed, not counted).
pub fn diagnostics_title(count: usize) -> String {
    if count == 0 {
        "Diagnostics".to_owned()
    } else {
        format!("Diagnostics ({count})")
    }
}

pub fn diagnostics(list: &[Entry]) -> DomNode {
    let mut t = Tree::new("div", &[("class", "wb-findings")]);
    if list.is_empty() {
        t.el_text(0, "p", &[("class", "wb-note")], "No findings.");
    }
    for (i, e) in list.iter().take(MAX_ROWS).enumerate() {
        let class = match e.severity {
            Severity::Error => "wb-diag error",
            Severity::Warning => "wb-diag",
            Severity::Note => "wb-diag note",
        };
        let row = t.el(0, "div", &[("class", class)]);
        {
            let n = t.node(row);
            n.key = Some(format!("d{i}"));
            n.listens = vec![event::CLICK];
        }
        t.el_text(row, "span", &[("class", "where")], &e.place());
        t.el_text(row, "span", &[("class", "code")], &e.code);
        t.el_text(row, "span", &[], &e.message_and_fix());
    }
    t.finish()
}

/// The status line's text half.
pub fn status_text(text: &str) -> DomNode {
    let mut t = Tree::new("span", &[("class", "wb-status-text")]);
    t.text(0, text);
    t.finish()
}

pub fn run_pane(s: &RunState) -> DomNode {
    let mut t = Tree::new("div", &[("class", "wb-run")]);
    let row = t.el(0, "div", &[("class", "wb-run-bar")]);
    let pick = t.el(row, "select", &[("aria-label", "Function to run")]);
    {
        let n = t.node(pick);
        n.key = Some("fn".into());
        n.listens = vec![event::CHANGE];
        if let Some(i) = s.chosen.as_ref().and_then(|c| s.functions.iter().position(|f| f == c)) {
            n.props.insert("value".into(), i.to_string());
        }
    }
    if s.functions.is_empty() {
        t.el_text(
            pick,
            "option",
            &[("disabled", ""), ("selected", "")],
            "no function without parameters",
        );
    }
    for (i, f) in s.functions.iter().enumerate() {
        let value = i.to_string();
        let mut attrs = vec![("value", value.as_str())];
        if Some(f) == s.chosen.as_ref() {
            attrs.push(("selected", ""));
        }
        let o = t.el_text(pick, "option", &attrs, f);
        t.node(o).key = Some(format!("o{i}"));
    }
    if s.programs.len() > 1 {
        let which = t.el(row, "select", &[("aria-label", "Program to open")]);
        let n = t.node(which);
        n.key = Some("program".into());
        n.listens = vec![event::CHANGE];
        if let Some(i) = s.program.as_ref().and_then(|c| s.programs.iter().position(|p| p == c)) {
            n.props.insert("value".into(), i.to_string());
        }
        for (i, p) in s.programs.iter().enumerate() {
            let value = i.to_string();
            let mut attrs = vec![("value", value.as_str())];
            if Some(p) == s.program.as_ref() {
                attrs.push(("selected", ""));
            }
            let o = t.el_text(which, "option", &attrs, p);
            t.node(o).key = Some(format!("p{i}"));
        }
    }
    let result = t.el(0, "div", &[("class", "wb-result")]);
    if let Some(o) = &s.outcome {
        render(&mut t, result, o);
    }
    t.finish()
}

/// The views of the four panes, each over its host.
pub struct Panes {
    bar: View,
    diagnostics: View,
    status: View,
    run: View,
    /// The last `show_*` was refused: its tree did not fit the view's range, so the page still shows the pane's old state.
    refused: bool,
}

impl Default for Panes {
    fn default() -> Panes {
        let over = |host: u32, k: u32| View::new(host, k * RANGE, RANGE);
        Panes {
            bar: over(page::EDITOR_BAR, BAR),
            diagnostics: over(page::DIAG_HOST, DIAGNOSTICS),
            status: over(page::STATUS_TEXT, STATUS),
            run: over(page::RUN_BODY, RUN),
            refused: false,
        }
    }
}

/// A tree too big for the range shows nothing new, and says so in `refused`, so the caller does not take the state as shown.
fn shown(v: &mut View, dom: DomNode, refused: &mut bool) -> Vec<Patch> {
    let made = v.show(dom);
    *refused = made.is_err();
    made.unwrap_or_default()
}

impl Panes {
    /// Whether the last `show_*` was refused as too big (read once): its state must be tried again, not recorded.
    pub fn take_refused(&mut self) -> bool {
        std::mem::take(&mut self.refused)
    }

    pub fn show_bar(&mut self, s: &BarState) -> Vec<Patch> {
        // the refusal comes before the tree is built: a state past the range would cost seconds to build (leaf Ty07Wu).
        // `RANGE` is the bar view's span (its `View` keeps it private), which is what `View::show` refuses against.
        if bar_nodes(s) > RANGE as usize {
            self.refused = true;
            return Vec::new();
        }
        shown(&mut self.bar, editor_bar(s), &mut self.refused)
    }

    pub fn show_diagnostics(&mut self, list: &[Entry]) -> Vec<Patch> {
        shown(&mut self.diagnostics, diagnostics(list), &mut self.refused)
    }

    pub fn show_status(&mut self, text: &str) -> Vec<Patch> {
        shown(&mut self.status, status_text(text), &mut self.refused)
    }

    pub fn show_run(&mut self, s: &RunState) -> Vec<Patch> {
        shown(&mut self.run, run_pane(s), &mut self.refused)
    }

    /// The Editor bar as markup, for a test to read.
    pub fn bar_markup(&self) -> String {
        self.bar.dom().map(DomNode::markup).unwrap_or_default()
    }

    /// The id of the node keyed `key` the page holds, in whichever pane has one (a test's, or a caller's, handle on a button).
    pub fn id_of(&self, key: &str) -> Option<u32> {
        fn find(n: &DomNode, key: &str) -> Option<u32> {
            if n.key.as_deref() == Some(key) {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, key))
        }
        [&self.bar, &self.diagnostics, &self.run]
            .into_iter()
            .find_map(|v| v.dom().and_then(|d| find(d, key)))
    }

    /// The key of the node `id` names, in whichever pane holds it.
    pub fn key_at(&self, id: u32) -> Option<String> {
        [&self.bar, &self.diagnostics, &self.run]
            .into_iter()
            .find_map(|v| v.node(id).and_then(|n| n.key.clone()))
    }
}
