//! The page's chrome as DOM patches: the bar with the function picker, and the dock, whose panes (the editor, the live
//! views, the run's result and the findings) each have a host node made here and placed by the dock. The stylesheet is
//! static (`web/host.css`); everything else is decided here.

use crate::chrome::dock::{Pane, Place};
use crate::chrome::dock_model::{Dir, Layout, Node, PaneId};
use crate::nodes::Nodes;
use wb_abi::Patch;
use wb_abi::schema::{ROOT_NODE, event};

pub const APP: u32 = 1;
pub const BAR: u32 = 2;
pub const PICKER: u32 = 4;
pub const DOWNLOAD: u32 = 5;
pub const STATUS: u32 = 6;
pub const NOTICE: u32 = 7;
/// The node the dock's frame is made in.
pub const DOCK: u32 = 8;
/// The Editor pane's host: the editor mounts in it.
pub const EDITOR_HOST: u32 = 9;
pub const EDITOR: u32 = 10;
/// The Run pane's host: the result of the run, under its heading.
pub const RUN_HOST: u32 = 11;
pub const RESULT: u32 = 12;
/// The Diagnostics pane's host: the findings, under their heading.
pub const DIAG_HOST: u32 = 18;
pub const FINDINGS: u32 = 14;
/// The Views pane's host, where the live views are made (the run worker fills it; empty while the file has none).
pub const VIEWS: u32 = 16;
/// A hidden node a closed pane's host waits in.
pub const STASH: u32 = 17;

pub const PANE_EDITOR: PaneId = 1;
pub const PANE_VIEWS: PaneId = 2;
pub const PANE_RUN: PaneId = 3;
pub const PANE_DIAGNOSTICS: PaneId = 4;

/// Where the dock works. Editor-core pane `k` takes ids `[k << 20, (k + 1) << 20)`; the dock's frame is pane 1's range.
pub const DOCK_PLACE: Place = Place {
    host: DOCK,
    stash: STASH,
    first: 1 << 20,
    span: 1 << 20,
};

/// What the dock keeps the arrangement under. One for the page; a later leaf names it for the workbench.
pub const DOCK_KEY: &str = "workbench-kit.page.core.dock.v1";

/// The panes, in the Views menu's order, each with its tab's title and its host.
pub fn panes() -> Vec<Pane> {
    [
        (PANE_EDITOR, "Editor", EDITOR_HOST),
        (PANE_VIEWS, "Views", VIEWS),
        (PANE_RUN, "Run", RUN_HOST),
        (PANE_DIAGNOSTICS, "Diagnostics", DIAG_HOST),
    ]
    .into_iter()
    .map(|(id, title, host)| Pane {
        id,
        title: title.to_owned(),
        host,
    })
    .collect()
}

/// The editor on the left and the rest in a column on the right, as the page had them before the dock.
pub fn default_layout() -> Layout {
    Layout::new(Node::split(
        5,
        Dir::Row,
        vec![
            Node::tile(1, &[PANE_EDITOR]),
            Node::split(
                6,
                Dir::Col,
                vec![
                    Node::tile(2, &[PANE_VIEWS]),
                    Node::tile(3, &[PANE_RUN]),
                    Node::tile(4, &[PANE_DIAGNOSTICS]),
                ],
                &[0.4, 0.3, 0.3],
            ),
        ],
        &[0.55, 0.45],
    ))
}

/// The page before any document: the bar, the dock's node, and the stash with each pane's host in it (the dock moves them).
pub fn chrome(n: &mut Nodes) {
    n.put(APP, ROOT_NODE, "div", &[("class", "wb-app")]);
    n.put(BAR, APP, "div", &[("class", "wb-bar")]);
    n.put(3, BAR, "label", &[("for", "wb-picker")]);
    n.text(3, "Function");
    n.put(
        PICKER,
        BAR,
        "select",
        &[("id", "wb-picker"), ("aria-label", "Function to run")],
    );
    n.listen(PICKER, event::CHANGE);
    n.put(
        DOWNLOAD,
        BAR,
        "button",
        &[("type", "button"), ("title", "Download this page as one file")],
    );
    n.text(DOWNLOAD, "Download page");
    n.listen(DOWNLOAD, event::CLICK);
    n.put(STATUS, BAR, "span", &[("class", "wb-status"), ("role", "status")]);
    n.put(NOTICE, APP, "div", &[("class", "wb-notice"), ("role", "alert")]);
    n.put(DOCK, APP, "div", &[("class", "wb-main")]);
    n.put(STASH, APP, "div", &[("class", "wb-stash"), ("hidden", "")]);
    n.put(EDITOR_HOST, STASH, "div", &[("class", "wb-pane wb-pane-editor")]);
    n.patches.push(Patch::Editor {
        id: EDITOR,
        parent: EDITOR_HOST,
    });
    n.put(VIEWS, STASH, "div", &[("class", "wb-pane wb-views")]);
    // The Run and Diagnostics hosts keep the headings the page had over the result and the findings (the panes leaf decides what each shows).
    n.put(RUN_HOST, STASH, "div", &[("class", "wb-pane")]);
    n.put(13, RUN_HOST, "h2", &[("class", "wb-section-title")]);
    n.text(13, "Result");
    n.put(RESULT, RUN_HOST, "div", &[("class", "wb-result")]);
    n.put(DIAG_HOST, STASH, "div", &[("class", "wb-pane")]);
    n.put(15, DIAG_HOST, "h2", &[("class", "wb-section-title")]);
    n.text(15, "Findings");
    n.put(FINDINGS, DIAG_HOST, "div", &[("class", "wb-findings")]);
}

/// The options of the function picker, the chosen one selected.
pub fn picker(n: &mut Nodes, functions: &[String], chosen: Option<&str>) {
    n.clear(PICKER);
    if functions.is_empty() {
        n.el_text(
            PICKER,
            "option",
            &[("disabled", ""), ("selected", "")],
            "no function without parameters",
        );
        return;
    }
    for (i, f) in functions.iter().enumerate() {
        let value = i.to_string();
        let mut attrs = vec![("value", value.as_str())];
        if Some(f.as_str()) == chosen {
            attrs.push(("selected", ""));
        }
        n.el_text(PICKER, "option", &attrs, f);
    }
}

/// One finding as a row: where, its code, the message and the tip.
pub fn finding_row(n: &mut Nodes, line: u32, col: u32, code: &str, message: &str, tip: &str) {
    let row = n.el(FINDINGS, "div", &[("class", "wb-diag")]);
    n.el_text(row, "span", &[("class", "where")], &format!("{line}:{col}"));
    n.el_text(row, "span", &[("class", "code")], code);
    let text = if tip.is_empty() {
        message.to_string()
    } else {
        format!("{message} {tip}")
    };
    n.el_text(row, "span", &[], &text);
}
