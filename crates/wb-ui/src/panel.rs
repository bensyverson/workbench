//! A panel in the page: a `Box` read from Bench, solved for the element's size with the widths the browser
//! measured, drawn as nodes and patched by identity (`kit/view`'s "The panel on the page"). A panel is a `View`
//! whose tree this module makes, so its sends are gestures on nodes, played as a render view's are, and its
//! patches are the same patches.
//!
//! **Waiting for widths.** A string the solver has no width for is answered with the monospace bound and noted
//! (`Measurer::want`); the solve is thrown away and nothing is patched until the page has answered, so the page
//! never shows a panel placed with a guess. The answer comes back through `Measurer::answer`, then `settle` solves
//! again; a wrap or a cut asks about longer or shorter strings as it goes, so a panel may need a few rounds, and
//! after [`MAX_ROUNDS`] the bound stands for what is still missing (it is never narrower than the face draws).
//!
//! **A tab's choice is the page's own**: kept here, across renders, never logged, lost with the panel.

use crate::dom::DomNode;
use crate::measure::{Measurer, PANEL_FACE};
use crate::node::Gesture;
use crate::panel_draw::{Ctx, Meta, draw_panel};
use crate::panel_read::{PanelGesture, Read};
use crate::view::{TooBig, View};
use std::collections::HashMap;
use wb_abi::Patch;
use wb_panel::{Diagnostic, Node, Problem, SolvedBox, inspect};

/// How many times a panel waits for widths before it draws with the bound for those still missing.
pub const MAX_ROUNDS: usize = 12;

/// What a render or a settle came to.
#[derive(Debug)]
pub enum Outcome {
    /// Nothing to show: nothing was rendered, or the element has no size yet (what is on the page stays).
    Idle,
    /// Widths are asked for and have not come: the patches are held, and the page still shows the last drawing.
    Waiting,
    /// The patches that make the page show the panel.
    Drawn(Vec<Patch>),
    /// The tree has a mistake (`G` codes, one for each): nothing is drawn, and what was is cleared. The host shows
    /// the view's text in its place (H015).
    Failed {
        diagnostics: Vec<Diagnostic>,
        patches: Vec<Patch>,
    },
    /// The panel does not fit the range of ids the view may make.
    TooBig(TooBig),
}

/// What a click on a panel is.
#[derive(Debug)]
pub enum Click {
    Nothing,
    /// A tab was chosen: the patches that show it. Not an input of the run, and not logged.
    Tab(Vec<Patch>),
    /// A box with a gesture was pressed: the gesture, to be sent as a render view's is.
    Press(Gesture),
}

struct Held {
    node: Node,
    /// The gestures of `node`: the page's `gestures` are those of what it shows, until this is drawn.
    gestures: Vec<PanelGesture>,
    cell: (f64, f64),
}

struct Shown {
    root: SolvedBox,
    /// What the solver found wrong with this solve (an overflow, a clipped text), at the cell it was solved in.
    problems: Vec<Problem>,
}

pub struct Panel {
    view: View,
    tabs: HashMap<String, usize>,
    held: Option<Held>,
    gestures: Vec<PanelGesture>,
    shown: Option<Shown>,
    metas: Vec<Meta>,
    rounds: usize,
    /// What the pointer's press in flight began on (`actor`): `None` with no press seen.
    pressed: Option<Option<u32>>,
}

impl Panel {
    /// A panel that fills the children of node `host` and makes ids from `first`, `span` of them.
    pub fn new(host: u32, first: u32, span: u32) -> Panel {
        Panel {
            view: View::new(host, first, span),
            tabs: HashMap::new(),
            held: None,
            gestures: Vec::new(),
            shown: None,
            metas: Vec::new(),
            rounds: 0,
            pressed: None,
        }
    }

    /// The problems of the panel as last solved at its element's real size; none when it is not drawn.
    pub fn problems(&self) -> &[Problem] {
        self.shown.as_ref().map_or(&[], |s| &s.problems)
    }

    /// The declared fault `problem` (of the last solve) is, when the author said the box must fit: a `.fit` box that
    /// overflows or clips, a `.px(n)` box squeezed. Every other problem is information (Ben, 2026-12-08).
    pub fn fault_of(&self, problem: &Problem) -> Option<wb_panel::declared::Fault> {
        wb_panel::declared::fault(&self.shown.as_ref()?.root, problem)
    }

    /// The tree the panel holds, to be solved again at another size (the layouts command); `None` until a state is
    /// rendered.
    pub fn node(&self) -> Option<&Node> {
        self.held.as_ref().map(|h| &h.node)
    }

    /// The cell the panel was last solved in.
    pub fn cell(&self) -> Option<(f64, f64)> {
        self.held.as_ref().map(|h| h.cell)
    }

    /// The tree the page holds.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// The child each tabs box shows, by id (the page's own choice).
    pub fn tabs(&self) -> &HashMap<String, usize> {
        &self.tabs
    }

    /// A new state of the panel, solved in a cell of `width` by `height` px (the element's size).
    pub fn render(&mut self, read: Read, cell: (f64, f64), m: &mut Measurer) -> Outcome {
        self.held = Some(Held {
            node: read.node,
            gestures: read.gestures,
            cell,
        });
        self.rounds = 0;
        self.settle(m)
    }

    /// The element's size changed: solved again.
    pub fn resize(&mut self, cell: (f64, f64), m: &mut Measurer) -> Outcome {
        let Some(h) = &mut self.held else { return Outcome::Idle };
        if h.cell == cell {
            return Outcome::Idle;
        }
        h.cell = cell;
        self.rounds = 0;
        self.settle(m)
    }

    /// Solves what is held with the widths there are. Call it after `Measurer::answer` says the page answered.
    pub fn settle(&mut self, m: &mut Measurer) -> Outcome {
        let Some(held) = &self.held else { return Outcome::Idle };
        let (width, height) = held.cell;
        // not shown (a hidden tab): what is on the page stays, with its scroll positions, until it has a size
        if width == 0.0 && height == 0.0 {
            return Outcome::Idle;
        }
        let probe = m.probe(PANEL_FACE);
        let inspected = inspect(&held.node, width, height, &probe);
        let missed = probe.missed();
        let inspected = match inspected {
            Ok(i) => i,
            Err(e) => {
                return self.failed(vec![Diagnostic {
                    code: "G003".into(),
                    message: e.to_string(),
                    fix: "give the panel a cell of 0 to 1000000 px on each side".into(),
                    path: String::new(),
                }]);
            }
        };
        if !missed.is_empty() && self.rounds < MAX_ROUNDS {
            self.rounds += 1;
            m.want(PANEL_FACE, missed);
            return Outcome::Waiting;
        }
        if !inspected.solved.diagnostics.is_empty() {
            return self.failed(inspected.solved.diagnostics);
        }
        self.gestures = held.gestures.clone();
        self.shown = Some(Shown {
            root: inspected.solved.root,
            problems: inspected.problems,
        });
        self.redraw()
    }

    fn failed(&mut self, diagnostics: Vec<Diagnostic>) -> Outcome {
        self.held = None;
        self.shown = None;
        self.metas.clear();
        let patches = self.view.reset();
        Outcome::Failed { diagnostics, patches }
    }

    /// Draws the last solved panel again, with the tabs as chosen now.
    fn redraw(&mut self) -> Outcome {
        let Some(shown) = &self.shown else { return Outcome::Idle };
        let mut ctx = Ctx {
            gestures: &self.gestures,
            tabs: &self.tabs,
            metas: &mut self.metas,
        };
        let dom = draw_panel(&shown.root, &mut ctx);
        match self.view.show(dom) {
            Ok(patches) => Outcome::Drawn(patches),
            Err(e) => Outcome::TooBig(e),
        }
    }

    /// What the node `id` does, if it does anything.
    pub fn meta_of(&self, id: u32) -> Option<&Meta> {
        let n = self.view.node(id)?;
        self.metas.get((n.src as usize).checked_sub(1)?)
    }

    /// The nodes from `target` up to the panel's root, nearest first.
    fn ancestry(&self, target: u32) -> Vec<&DomNode> {
        fn find<'a>(n: &'a DomNode, target: u32, path: &mut Vec<&'a DomNode>) -> bool {
            path.push(n);
            if n.id == target || n.kids.iter().any(|k| find(k, target, path)) {
                return true;
            }
            path.pop();
            false
        }
        let mut path = Vec::new();
        if let Some(root) = self.view.dom() {
            find(root, target, &mut path);
        }
        path.reverse();
        path
    }

    /// The nearest node at or around `target` that takes a press: a slider (whose press is nobody else's), a tab's
    /// label, a box with a gesture, or a disabled one.
    pub fn actor(&self, target: u32) -> Option<u32> {
        self.ancestry(target)
            .into_iter()
            .find(|n| n.src > 0 && self.metas.get(n.src as usize - 1).is_some())
            .map(|n| n.id)
    }

    /// The primary pointer went down on `target`.
    pub fn down(&mut self, target: u32) {
        self.pressed = Some(self.actor(target));
    }

    /// A click on `target`: the nearest box around it that does something decides. A pointer's click counts only
    /// for what its press began on: the browser clicks the box around two elements when a press moves from one to
    /// the other. `from_pointer` is false for a click no pointer made (a key's).
    pub fn click(&mut self, target: u32, from_pointer: bool) -> Click {
        let began = self.pressed.take();
        let Some(el) = self.actor(target) else {
            return Click::Nothing;
        };
        match self.meta_of(el).cloned() {
            // a slider sends by its own events
            Some(Meta::Bind(_)) | None => Click::Nothing,
            Some(_) if from_pointer && began.is_some_and(|b| b != Some(el)) => Click::Nothing,
            Some(Meta::Tab { id, index }) => {
                self.tabs.insert(id, index);
                match self.redraw() {
                    Outcome::Drawn(patches) => Click::Tab(patches),
                    _ => Click::Nothing,
                }
            }
            Some(Meta::Press(i)) => self
                .gestures
                .get(i)
                .map_or(Click::Nothing, |g| Click::Press(g.gesture.clone())),
            Some(Meta::Off) => Click::Nothing,
        }
    }
}
