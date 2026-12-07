//! The page's chrome as DOM patches: the bar with the function picker, and the dock, whose panes (the editor, the run's
//! result, the findings, and one for each view the Program declares) each have a host node made here and placed by the
//! dock. The stylesheet is static (`web/host.css`); everything else is decided here.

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
/// The Timeline pane's host: the run worker draws the transport and the scrubber in it (`chrome::run_pane`).
pub const TIMELINE_HOST: u32 = 19;
/// A hidden node a closed pane's host waits in.
pub const STASH: u32 = 17;

pub const PANE_EDITOR: PaneId = 1;
pub const PANE_RUN: PaneId = 3;
pub const PANE_DIAGNOSTICS: PaneId = 4;
pub const PANE_TIMELINE: PaneId = 5;

/// Where the dock works. Editor-core pane `k` takes ids `[k << 20, (k + 1) << 20)`; the dock's frame is pane 1's range.
pub const DOCK_PLACE: Place = Place {
    host: DOCK,
    stash: STASH,
    first: 1 << 20,
    span: 1 << 20,
};

/// What the dock keeps the arrangement under until a Program is open: the key of one page. Once a text is open the key is
/// [`dock_key`] of the Program's file, so each workbench keeps its own arrangement.
pub const DOCK_KEY: &str = "workbench-kit.page.core.dock.v1";

/// The key the arrangement of the workbench whose Program is `program` (its file's name) is kept under. A package's own
/// file, when packages open as workbenches (leaf GUsoRN), names itself here.
pub fn dock_key(program: &str) -> String {
    format!("{DOCK_KEY}.{program}")
}

/// A view pane's host: a node the view's pane keeps for as long as the pane exists; `slot` is the view's place in the list
/// the run worker declared. The ids sit above the chrome's fixed ones and below the dock's own range.
pub const VIEW_HOST_BASE: u32 = 1 << 19;

pub const fn view_host(slot: usize) -> u32 {
    VIEW_HOST_BASE + slot as u32
}

/// The most views a Program may show as panes; the rest are not drawn.
pub const MAX_VIEWS: usize = 64;

/// The pane id of the view called `name`: its own, from a range no fixed pane uses, the same on every visit so a saved
/// arrangement finds the view again. A name that renames is another pane.
pub fn view_pane_id(name: &str) -> PaneId {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    VIEW_PANE_BASE | (h & (VIEW_PANE_BASE - 1))
}

/// View pane ids start here (the high bit of a 31-bit number): the fixed panes' ids are small.
const VIEW_PANE_BASE: PaneId = 1 << 30;

/// The fixed panes, in the Views menu's order, each with its tab's title and its host.
pub fn panes() -> Vec<Pane> {
    [
        (PANE_EDITOR, "Editor", EDITOR_HOST),
        (PANE_RUN, "Run", RUN_HOST),
        (PANE_DIAGNOSTICS, "Diagnostics", DIAG_HOST),
        (PANE_TIMELINE, "Timeline", TIMELINE_HOST),
    ]
    .into_iter()
    .map(|(id, title, host)| Pane {
        id,
        title: title.to_owned(),
        host,
    })
    .collect()
}

/// The panes of a page that shows the views named `views`, each with the pane id it was given: the fixed panes, then one
/// per view, titled by its declared name.
pub fn panes_with(views: &[(PaneId, String)]) -> Vec<Pane> {
    let mut all = panes();
    all.extend(views.iter().enumerate().map(|(slot, (id, name))| Pane {
        id: *id,
        title: name.clone(),
        host: view_host(slot),
    }));
    all
}

/// The editor on the left; the views beside it, each in a tile of its own in a row; the run's result and the findings
/// under them. With no view the editor and a column of the other two, as the page had them before the dock.
///
/// The workbench file's own placement (leaf 4jWnye) replaces this where it gives one: it is this function's one caller's
/// seam (`Session::set_views`).
pub fn default_layout(views: &[PaneId]) -> Layout {
    let below = Node::split(
        7,
        Dir::Row,
        vec![
            Node::tile(3, &[PANE_RUN, PANE_TIMELINE]),
            Node::tile(4, &[PANE_DIAGNOSTICS]),
        ],
        &[0.5, 0.5],
    );
    if views.is_empty() {
        return Layout::new(Node::split(
            5,
            Dir::Row,
            vec![
                Node::tile(1, &[PANE_EDITOR]),
                Node::split(
                    6,
                    Dir::Col,
                    vec![
                        Node::tile(3, &[PANE_RUN, PANE_TIMELINE]),
                        Node::tile(4, &[PANE_DIAGNOSTICS]),
                    ],
                    &[0.5, 0.5],
                ),
            ],
            &[0.55, 0.45],
        ));
    }
    let tiles: Vec<Node> = views
        .iter()
        .enumerate()
        .map(|(i, v)| Node::tile(10 + i as u32, &[*v]))
        .collect();
    let shares = vec![1.0 / views.len() as f64; views.len()];
    let strip = if views.len() == 1 {
        tiles.into_iter().next().expect("one view")
    } else {
        Node::split(8, Dir::Row, tiles, &shares)
    };
    Layout::new(Node::split(
        5,
        Dir::Row,
        vec![
            Node::tile(1, &[PANE_EDITOR]),
            Node::split(6, Dir::Col, vec![strip, below], &[0.65, 0.35]),
        ],
        &[0.4, 0.6],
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
    // The Run and Diagnostics hosts keep the headings the page had over the result and the findings (the panes leaf decides what each shows).
    n.put(RUN_HOST, STASH, "div", &[("class", "wb-pane")]);
    n.put(13, RUN_HOST, "h2", &[("class", "wb-section-title")]);
    n.text(13, "Result");
    n.put(RESULT, RUN_HOST, "div", &[("class", "wb-result")]);
    n.put(TIMELINE_HOST, STASH, "div", &[("class", "wb-pane wb-timeline-pane")]);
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
