//! A panel in the page: a `Box` read from Bench, solved for the element's size with the widths the browser
//! measured, drawn as nodes and patched by identity (`the retired JS view module`'s "The panel on the page"). A panel is a `View`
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
use crate::panel_track::Track;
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
    /// The Controls a box's `pick` names.
    files: Vec<crate::controls::Control>,
}

struct Shown {
    root: SolvedBox,
    /// What the solver found wrong with this solve (an overflow, a clipped text), at the cell it was solved in.
    problems: Vec<Problem>,
}

/// What a gesture in flight (a press, a slider's drag) began on.
#[derive(Clone, Debug)]
enum Began {
    /// Nothing that takes a press.
    Nothing,
    /// The element `el` (its node now), and its track while it is unkeyed (`panel_track`).
    On { el: u32, track: Option<Track> },
    /// The element `el` was, before a redraw lost it: the gesture sends nothing more.
    Lost { el: u32 },
}

pub struct Panel {
    view: View,
    tabs: HashMap<String, usize>,
    held: Option<Held>,
    gestures: Vec<PanelGesture>,
    /// The Controls a box's `pick` names.
    files: Vec<crate::controls::Control>,
    shown: Option<Shown>,
    metas: Vec<Meta>,
    rounds: usize,
    /// The solver path of each of `metas`' boxes.
    paths: Vec<String>,
    /// What the pointer's press in flight began on: `None` with no press seen.
    pressed: Option<Began>,
    /// What a slider's drag in flight began on, from its first input to its change: `None` with none.
    sliding: Option<Began>,
    /// A redraw lost the slider's drag in flight, which had previewed (`take_lost_drag`).
    lost_drag: bool,
}

impl Panel {
    /// A panel that fills the children of node `host` and makes ids from `first`, `span` of them.
    pub fn new(host: u32, first: u32, span: u32) -> Panel {
        Panel {
            view: View::new(host, first, span),
            tabs: HashMap::new(),
            held: None,
            gestures: Vec::new(),
            files: Vec::new(),
            shown: None,
            metas: Vec::new(),
            rounds: 0,
            paths: Vec::new(),
            pressed: None,
            sliding: None,
            lost_drag: false,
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
            files: read.files,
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
        self.files = held.files.clone();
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
        self.paths.clear();
        self.lose_all();
        let patches = self.view.reset();
        Outcome::Failed { diagnostics, patches }
    }

    /// Draws the last solved panel again, with the tabs as chosen now. A gesture in flight finds its element again
    /// first: it keeps its identities, or the gesture ends (`panel_track`).
    fn redraw(&mut self) -> Outcome {
        let Some(shown) = &self.shown else { return Outcome::Idle };
        let mut pins = HashMap::new();
        let mut found = [None, None];
        for (slot, began) in [&mut self.pressed, &mut self.sliding].into_iter().enumerate() {
            let Some(Began::On { el, track: Some(track) }) = began else {
                continue;
            };
            match track.refind(&shown.root, &self.gestures) {
                Some((path, keep)) => {
                    pins.extend(keep);
                    found[slot] = Some(path);
                }
                None => {
                    self.lost_drag |= slot == 1;
                    *began = Some(Began::Lost { el: *el });
                }
            }
        }
        let mut ctx = Ctx {
            gestures: &self.gestures,
            tabs: &self.tabs,
            metas: &mut self.metas,
            paths: &mut self.paths,
            pins: &pins,
        };
        let mut dom = draw_panel(&shown.root, &mut ctx);
        crate::file_gestures::mark_files(&mut dom, &self.files);
        let outcome = match self.view.show(dom) {
            Ok(patches) => Outcome::Drawn(patches),
            Err(e) => Outcome::TooBig(e),
        };
        // the element found again must keep its node: one drawn as another element (a slider sending elsewhere, a box
        // around it that could not keep its place) is no longer what the browser holds, and the gesture ends
        for (slot, path) in found.into_iter().enumerate() {
            let Some(path) = path else { continue };
            let node = self.node_of(&path);
            let began = if slot == 0 {
                &mut self.pressed
            } else {
                &mut self.sliding
            };
            if let Some(Began::On { el, .. }) = began
                && node != Some(*el)
            {
                self.lost_drag |= slot == 1;
                *began = Some(Began::Lost { el: *el });
            }
        }
        outcome
    }

    /// Every gesture in flight ends: what it began on is drawn no more.
    fn lose_all(&mut self) {
        for (slot, began) in [&mut self.pressed, &mut self.sliding].into_iter().enumerate() {
            if let Some(Began::On { el, .. }) = began {
                self.lost_drag |= slot == 1;
                *began = Some(Began::Lost { el: *el });
            }
        }
    }

    /// The node drawn for the box at solver path `path` that does something.
    fn node_of(&self, path: &str) -> Option<u32> {
        fn find(n: &DomNode, hit: &dyn Fn(&DomNode) -> bool) -> Option<u32> {
            if hit(n) {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, hit))
        }
        let hit = |n: &DomNode| {
            n.src > 0
                && self.paths.get(n.src as usize - 1).is_some_and(|p| p == path)
                && !matches!(self.metas.get(n.src as usize - 1), Some(Meta::Tab { .. }))
        };
        find(self.view.dom()?, &hit)
    }

    /// What a gesture beginning on the element at or around `target` began on.
    fn began(&self, target: u32) -> Began {
        let Some(el) = self.actor(target) else {
            return Began::Nothing;
        };
        let track = match (self.meta_of(el), &self.shown) {
            (Some(Meta::Press(_) | Meta::Bind(_)), Some(shown)) => {
                let path = self.view.node(el).map(|n| &self.paths[n.src as usize - 1]);
                let keys = self.ancestry(el).iter().rev().filter_map(|n| n.key.clone()).collect();
                path.and_then(|p| Track::of(&shown.root, &self.gestures, p, keys))
            }
            _ => None,
        };
        Began::On { el, track }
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
        // a new gesture: a drag a redraw lost, whose release never came (a browser fires no change when the slider is back
        // where the drag began), is over, and must not swallow the next drag on the element
        if matches!(self.sliding, Some(Began::Lost { .. })) {
            self.sliding = None;
        }
        self.pressed = Some(self.began(target));
    }

    /// A slider's input (`commit` false) or change (`commit` true) on `target`: whether it plays. The first input
    /// begins a drag and the change ends it. One the drag's element no longer is, because a redraw lost it in flight,
    /// plays nothing: the drag has ended (`take_lost_drag`). An event on another element is a new drag.
    pub fn slide(&mut self, target: u32, commit: bool) -> bool {
        let el = self.actor(target);
        let plays = match &self.sliding {
            Some(Began::On { el: began, .. }) if el == Some(*began) => true,
            Some(Began::Lost { el: began }) if el == Some(*began) => false,
            _ => {
                self.sliding = Some(self.began(target));
                el.is_some()
            }
        };
        if commit {
            self.sliding = None;
        }
        plays
    }

    /// Whether a redraw ended a slider's drag in flight since last asked: its preview is to be taken back, as a release
    /// with no commit takes it back.
    pub fn take_lost_drag(&mut self) -> bool {
        std::mem::take(&mut self.lost_drag)
    }

    /// A click on `target`: the nearest box around it that does something decides. A pointer's click counts only
    /// for what its press began on: the browser clicks the box around two elements when a press moves from one to
    /// the other, and a press whose element a redraw lost sends nothing. `from_pointer` is false for a click no
    /// pointer made (a key's).
    pub fn click(&mut self, target: u32, from_pointer: bool) -> Click {
        let began = self.pressed.take();
        let Some(el) = self.actor(target) else {
            return Click::Nothing;
        };
        let elsewhere = match began {
            None => false,
            Some(Began::On { el: b, .. }) => b != el,
            Some(Began::Nothing | Began::Lost { .. }) => true,
        };
        match self.meta_of(el).cloned() {
            // a slider sends by its own events
            Some(Meta::Bind(_)) | None => Click::Nothing,
            Some(_) if from_pointer && elsewhere => Click::Nothing,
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
