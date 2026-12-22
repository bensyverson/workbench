//! The page's fixed nodes and the dock's panes: each pane has a host node made here and placed by the dock, and its contents
//! are a view over that host (`chrome::panes`; the Editor's text layer is `Patch::Editor`). The stylesheet is static
//! (`web/host.css`); everything else is decided in Rust.

use crate::chrome::dock::{Pane, Place};
use crate::chrome::dock_model::{Dir, Layout, Node, PaneId};
use crate::chrome::panes::diagnostics_title;
use crate::nodes::Nodes;
use wb_abi::schema::ROOT_NODE;
use wb_abi::{PageCell, Patch};

pub const APP: u32 = 1;
/// The status bar: the text's state (the editor core's) and the run's (the run worker's), two fixed sub-hosts.
pub const BAR: u32 = 2;
pub const STATUS: u32 = 6;
pub const STATUS_TEXT: u32 = 20;
/// The run worker draws its half of the status line here, in `VIEW_NODE_BASE + 4 * VIEW_NODE_SPAN`'s range.
pub const STATUS_RUN: u32 = 21;
pub const NOTICE: u32 = 7;
/// The node the dock's frame is made in.
pub const DOCK: u32 = 8;
/// The Editor pane's host: the bar's host and the editor mount, as siblings.
pub const EDITOR_HOST: u32 = 9;
pub const EDITOR: u32 = 10;
pub const EDITOR_BAR: u32 = 19;
/// The Run pane's host: two hosts side by side, the editor core's (the function picker and the result) and the run worker's.
pub const RUN_HOST: u32 = 11;
/// The editor core draws the function picker and the result here, inside `RUN_HOST`.
pub const RUN_BODY: u32 = 24;
/// The run worker draws the package half (Presets, Tests, Actions) here, inside `RUN_HOST`, after the body (`chrome::package_pane`).
pub const RUN_EXTRA: u32 = 25;
/// The Ask pane's host: the editor core draws the in-page agent's view in it (`session/agent_view.rs`).
pub const ASK_HOST: u32 = 26;
/// The Book pane's host: the editor core draws the workbench's book in it (`session/book.rs`).
pub const BOOK_HOST: u32 = 27;
/// The Diagnostics pane's host: the slots' one list.
pub const DIAG_HOST: u32 = 18;
/// The Timeline pane's host: the run worker draws the transport and the scrubber in it (`chrome::run_pane`).
pub const TIMELINE_HOST: u32 = 22;
/// The Debugger pane's host: the run worker draws the call picker, the steps and the lines in it (`debugger_view`).
pub const DEBUGGER_HOST: u32 = 23;
/// The run worker draws the dialog that holds a write here, at the page's top level, over every pane
/// (`chrome::held_dialog`); it is empty while nothing waits.
pub const HELD_HOST: u32 = 28;
/// A hidden node a closed pane's host waits in.
pub const STASH: u32 = 17;

pub const PANE_EDITOR: PaneId = 1;
pub const PANE_RUN: PaneId = 3;
pub const PANE_DIAGNOSTICS: PaneId = 4;
pub const PANE_TIMELINE: PaneId = 5;
/// The Ask pane (the in-page agent's): in the page's panes only while the page has `sample`.
pub const PANE_ASK: PaneId = 6;
/// The Book pane: in the page's panes only while the workbench carries a book.
pub const PANE_BOOK: PaneId = 7;
/// The Debugger pane: closed until a person opens it from the Views menu, so no default arrangement changes.
pub const PANE_DEBUGGER: PaneId = crate::debugger::PANE_ID;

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

/// The most view tiles side by side in the default arrangement; further views are tabs of the first tile.
pub const MAX_VIEW_TILES: usize = 3;

/// The most views a Program may show as panes; the rest are not drawn.
pub const MAX_VIEWS: usize = 64;

/// A default arrangement: the tree, with the Debugger closed (a person opens it from the Views menu).
fn arranged(root: Node) -> Layout {
    Layout {
        root: Some(root),
        closed: vec![PANE_DEBUGGER],
    }
}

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
pub fn panes(findings: usize) -> Vec<Pane> {
    [
        (PANE_EDITOR, "Editor".to_owned(), EDITOR_HOST),
        (PANE_RUN, "Run".to_owned(), RUN_HOST),
        (PANE_DIAGNOSTICS, diagnostics_title(findings), DIAG_HOST),
        (PANE_TIMELINE, "Timeline".to_owned(), TIMELINE_HOST),
        (PANE_DEBUGGER, "Debugger".to_owned(), DEBUGGER_HOST),
    ]
    .into_iter()
    .map(|(id, title, host)| Pane {
        id,
        title,
        tip: String::new(),
        host,
    })
    .collect()
}

/// `all` with the Ask pane after the Timeline's.
pub fn with_ask(mut all: Vec<Pane>) -> Vec<Pane> {
    let at = all
        .iter()
        .position(|p| p.id == PANE_TIMELINE)
        .map_or(all.len(), |i| i + 1);
    all.insert(
        at,
        Pane {
            id: PANE_ASK,
            title: "Ask".to_owned(),
            tip: String::new(),
            host: ASK_HOST,
        },
    );
    all
}

/// `all` with the Book pane after the Editor's.
pub fn with_book(mut all: Vec<Pane>) -> Vec<Pane> {
    let at = all
        .iter()
        .position(|p| p.id == PANE_EDITOR)
        .map_or(all.len(), |i| i + 1);
    all.insert(
        at,
        Pane {
            id: PANE_BOOK,
            title: "Book".to_owned(),
            tip: String::new(),
            host: BOOK_HOST,
        },
    );
    all
}

/// `layout` for a first visit to a workbench with a book: the Book pane is in the Editor's tile, in front, so the person
/// meets the Quick Start before the source (Ben's ruling, 2026-12-08). A layout that placed the Book pane in a tile of its
/// own (a `.book` cell) is left as written. Once a person arranges anything, their arrangement wins (the dock keeps it).
pub fn with_book_first(layout: Layout, known: &[PaneId]) -> Layout {
    let Some(tile) = layout.tile_of(PANE_EDITOR).map(|t| t.id) else {
        return layout;
    };
    let layout = if layout.tile_of(PANE_BOOK).is_none() {
        layout.move_view(PANE_BOOK, tile, Some(0), known)
    } else {
        layout
    };
    if layout.tile_of(PANE_BOOK).map(|t| t.id) == Some(tile) {
        layout.activate(tile, PANE_BOOK)
    } else {
        layout
    }
}

/// The panes of a page that shows the views named `views`, each with the pane id it was given: the fixed panes, then one
/// per view, titled by the title the run gave it in `titles` (by slot), else by its declared name; a title that is not the
/// name keeps the name as the tab's tooltip.
pub fn panes_with(findings: usize, views: &[(PaneId, String)], titles: &[String]) -> Vec<Pane> {
    let mut all = panes(findings);
    all.extend(views.iter().enumerate().map(|(slot, (id, name))| {
        let title = titles.get(slot).filter(|t| !t.is_empty());
        Pane {
            id: *id,
            title: title.unwrap_or(name).clone(),
            tip: title.map_or_else(String::new, |_| name.clone()),
            host: view_host(slot),
        }
    }));
    all
}

/// The editor on the left; the views beside it, each in a tile of its own in a row; the run's result and the findings
/// under them. With no view the editor and a column of the other two, as the page had them before the dock.
///
/// A workbench file's own placement replaces this ([`workbench_layout`], chosen in `Session::set_views`).
pub fn default_layout(views: &[PaneId]) -> Layout {
    let below = Node::split(
        7,
        Dir::Row,
        vec![
            Node::tile(3, &[PANE_RUN, PANE_TIMELINE, PANE_ASK]),
            Node::tile(4, &[PANE_DIAGNOSTICS]),
        ],
        &[0.5, 0.5],
    );
    if views.is_empty() {
        return arranged(Node::split(
            5,
            Dir::Row,
            vec![
                Node::tile(1, &[PANE_EDITOR]),
                Node::split(
                    6,
                    Dir::Col,
                    vec![
                        Node::tile(3, &[PANE_RUN, PANE_TIMELINE, PANE_ASK]),
                        Node::tile(4, &[PANE_DIAGNOSTICS]),
                    ],
                    &[0.5, 0.5],
                ),
            ],
            &[0.55, 0.45],
        ));
    }
    // Past the cap a row's tiles are too narrow to read (a panel clips at 180 px), so the views that overflow are tabs
    // of the first tile.
    let tiles: Vec<Node> = views
        .iter()
        .take(MAX_VIEW_TILES)
        .enumerate()
        .map(|(i, v)| {
            let mut held = vec![*v];
            if i == 0 {
                held.extend(views.iter().skip(MAX_VIEW_TILES));
            }
            Node::tile(10 + i as u32, &held)
        })
        .collect();
    let shares = vec![1.0 / tiles.len() as f64; tiles.len()];
    let strip = if tiles.len() == 1 {
        tiles.into_iter().next().expect("one view")
    } else {
        Node::split(8, Dir::Row, tiles, &shares)
    };
    arranged(Node::split(
        5,
        Dir::Row,
        vec![
            Node::tile(1, &[PANE_EDITOR]),
            Node::split(6, Dir::Col, vec![strip, below], &[0.65, 0.35]),
        ],
        &[0.4, 0.6],
    ))
}

/// A workbench file's page tree (`[wb.page]`, as the run worker hands it on) as the default arrangement of its panes: a
/// row or a column is a split with the tree's shares, tabs one tile, and a pane the pane `views` names (`.editor` and
/// `.diagnostics` are the fixed ones). A cell naming no pane is left out; tabs holding a split take its panes. The fixed
/// panes the tree does not place join the editor's tile, and when it places no editor, they take a tile left of the
/// tree. The person's own arrangement, stored per workbench, still wins (the dock's `set_panes_placing`).
pub fn workbench_layout(tree: &PageCell, views: &[(PaneId, String)]) -> Layout {
    let pane_of = |name: &str| match name {
        EDITOR_CELL => Some(PANE_EDITOR),
        BOOK_CELL => Some(PANE_BOOK),
        DIAGNOSTICS_CELL => Some(PANE_DIAGNOSTICS),
        _ => views.iter().find(|(_, n)| n == name).map(|(id, _)| *id),
    };
    let placed = panes_in(tree, &pane_of);
    let rest: Vec<PaneId> = [PANE_EDITOR, PANE_RUN, PANE_TIMELINE, PANE_ASK, PANE_DIAGNOSTICS]
        .into_iter()
        .filter(|p| !placed.contains(p))
        .collect();
    let mut next = 100;
    // with the editor placed, the rest join its tile; without, they all take one of their own
    let joining = if placed.contains(&PANE_EDITOR) {
        rest.as_slice()
    } else {
        &[]
    };
    let root = match tree_node(tree, &pane_of, joining, &mut next) {
        Some(node) if placed.contains(&PANE_EDITOR) => node,
        Some(node) => Node::split(
            next + 1,
            Dir::Row,
            vec![Node::tile(next + 2, &rest), node],
            &[0.35, 0.65],
        ),
        None => Node::tile(next + 1, &rest),
    };
    arranged(root)
}

/// The cell that places the editor, and the one that places the findings.
const EDITOR_CELL: &str = ".editor";
const DIAGNOSTICS_CELL: &str = ".diagnostics";
/// The cell that places the workbench's book.
const BOOK_CELL: &str = ".book";

/// The panes a cell places, in reading order.
fn panes_in(c: &PageCell, pane_of: &dyn Fn(&str) -> Option<PaneId>) -> Vec<PaneId> {
    match c {
        PageCell::Pane(name) => pane_of(name).into_iter().collect(),
        PageCell::Tabs(items) => items.iter().flat_map(|i| panes_in(i, pane_of)).collect(),
        PageCell::Row(items) | PageCell::Column(items) => {
            items.iter().flat_map(|(_, i)| panes_in(i, pane_of)).collect()
        }
    }
}

/// The node of a cell; the editor's tile also holds `joining`.
fn tree_node(
    c: &PageCell,
    pane_of: &dyn Fn(&str) -> Option<PaneId>,
    joining: &[PaneId],
    next: &mut u32,
) -> Option<Node> {
    *next += 1;
    let id = *next;
    let tile = |mut panes: Vec<PaneId>| {
        if panes.contains(&PANE_EDITOR) {
            panes.extend(joining);
        }
        (!panes.is_empty()).then(|| Node::tile(id, &panes))
    };
    match c {
        PageCell::Pane(_) | PageCell::Tabs(_) => tile(panes_in(c, pane_of)),
        PageCell::Row(items) | PageCell::Column(items) => {
            let dir = if matches!(c, PageCell::Row(_)) {
                Dir::Row
            } else {
                Dir::Col
            };
            let (mut kids, mut shares) = (Vec::new(), Vec::new());
            for (share, cell) in items {
                if let Some(n) = tree_node(cell, pane_of, joining, next) {
                    kids.push(n);
                    shares.push(f64::from(*share));
                }
            }
            let total: f64 = shares.iter().sum();
            match kids.len() {
                0 => None,
                1 => kids.pop(),
                _ => {
                    let sizes: Vec<f64> = shares.iter().map(|s| s / total).collect();
                    Some(Node::split(id, dir, kids, &sizes))
                }
            }
        }
    }
}

/// The page before any document: the status bar with its two halves, the dock's node, and the stash with each pane's host in
/// it (the dock moves them). The panes' contents are views over these hosts (`chrome::panes`).
pub fn chrome(n: &mut Nodes) {
    n.put(APP, ROOT_NODE, "div", &[("class", "wb-app")]);
    n.put(BAR, APP, "div", &[("class", "wb-bar")]);
    n.put(STATUS, BAR, "span", &[("class", "wb-status"), ("role", "status")]);
    n.put(STATUS_TEXT, STATUS, "span", &[("class", "wb-status-half")]);
    n.put(STATUS_RUN, STATUS, "span", &[("class", "wb-status-half")]);
    n.put(NOTICE, APP, "div", &[("class", "wb-notice"), ("role", "alert")]);
    n.put(DOCK, APP, "div", &[("class", "wb-main")]);
    n.put(STASH, APP, "div", &[("class", "wb-stash"), ("hidden", "")]);
    n.put(HELD_HOST, APP, "div", &[("class", wb_abi::schema::held_mark::HOST)]);
    n.put(EDITOR_HOST, STASH, "div", &[("class", "wb-pane wb-pane-editor")]);
    n.put(EDITOR_BAR, EDITOR_HOST, "div", &[("class", "wb-editor-bar-host")]);
    n.patches.push(Patch::Editor {
        id: EDITOR,
        parent: EDITOR_HOST,
    });
    n.put(RUN_HOST, STASH, "div", &[("class", "wb-pane")]);
    n.put(RUN_BODY, RUN_HOST, "div", &[("class", "wb-run-body")]);
    n.put(RUN_EXTRA, RUN_HOST, "div", &[("class", "wb-run-extra")]);
    n.put(TIMELINE_HOST, STASH, "div", &[("class", "wb-pane wb-timeline-pane")]);
    n.put(ASK_HOST, STASH, "div", &[("class", "wb-pane wb-ask-pane")]);
    n.put(BOOK_HOST, STASH, "div", &[("class", "wb-pane wb-book-pane")]);
    n.put(DIAG_HOST, STASH, "div", &[("class", "wb-pane")]);
    n.put(DEBUGGER_HOST, STASH, "div", &[("class", "wb-pane wb-debugger-pane")]);
}
