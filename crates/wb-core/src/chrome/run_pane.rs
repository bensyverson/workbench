//! The Timeline pane (leaf fecTEO), the run worker's own: the transport (Pause, Step one instant, Resume), a scrubber
//! whose top is the later history's end, else T, and T in seconds. A run with no timeline (the demand clock, clock
//! none) shows none of it, and says why. The pane is a `wb_ui::view::View` over an id range of its own, drawn into the host
//! the editor core placed (`page::TIMELINE_HOST`); it holds no state of the run, only what it last drew.

use crate::page::TIMELINE_HOST;
use wb_abi::Event;
use wb_abi::Patch;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The run worker's range slot for this pane (the slots below `live::FIRST_VIEW_SLOT` are the page core's).
pub const SLOT: u32 = 2;

/// What a control of the pane asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneAct {
    Pause,
    Step,
    Resume,
    Seek,
    /// *Run anyway*: start the run the place held for a capability it lacks.
    RunAnyway,
}

impl PaneAct {
    fn name(self) -> &'static str {
        match self {
            PaneAct::Pause => "pause",
            PaneAct::Step => "step",
            PaneAct::Resume => "resume",
            PaneAct::Seek => "seek",
            PaneAct::RunAnyway => "run-anyway",
        }
    }
}

/// The attribute that says which control a node is.
const ACT: &str = "data-wb-act";

/// What the pane shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneState {
    /// No run: nothing is drawn.
    Idle,
    /// A run with no timeline: the demand clock, or clock none.
    NoTimeline,
    /// A run in time: T and the scrubber's top, in milliseconds.
    Timeline { t_ms: i64, top_ms: i64, paused: bool },
    /// A run held before it starts: the place lacks inputs or effects the Program uses (`[host.refuse-up-front]`), one
    /// line each, and *Run anyway*.
    Held(Vec<String>),
}

/// What an event on the pane asks of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Pause,
    Step,
    Resume,
    /// Seek to this T, in seconds.
    Seek(f64),
    RunAnyway,
}

pub struct RunPane {
    view: View,
    drawn: Option<PaneState>,
}

impl Default for RunPane {
    fn default() -> RunPane {
        RunPane::new()
    }
}

impl RunPane {
    pub fn new() -> RunPane {
        RunPane {
            view: View::new(TIMELINE_HOST, VIEW_NODE_BASE + SLOT * VIEW_NODE_SPAN, VIEW_NODE_SPAN),
            drawn: None,
        }
    }

    /// The patches that make the host show `state`; none when it already does.
    pub fn draw(&mut self, state: PaneState) -> Vec<Patch> {
        if self.drawn.as_ref() == Some(&state) {
            return Vec::new();
        }
        let dom = match &state {
            PaneState::Idle => None,
            PaneState::NoTimeline => Some(no_timeline()),
            PaneState::Timeline { t_ms, top_ms, paused } => Some(timeline(*t_ms, *top_ms, *paused)),
            PaneState::Held(notes) => Some(held(notes)),
        };
        let patches = match dom {
            Some(d) => self.view.show(d).unwrap_or_default(),
            None if self.drawn.is_some() => self.view.reset(),
            None => Vec::new(),
        };
        self.drawn = Some(state);
        patches
    }

    /// The pane forgot what it drew: the page's host was emptied.
    pub fn forget(&mut self) {
        self.drawn = None;
        self.view.reset();
    }

    /// What `ev` asks, if a control of the pane heard it: a click on a button, or a move of the scrubber.
    pub fn ask(&self, ev: &Event) -> Option<Ask> {
        let node = self.view.node(ev.node)?;
        match (node.attrs.get(ACT).map(String::as_str)?, ev.kind) {
            ("pause", event::ACTIVATE) => Some(Ask::Pause),
            ("step", event::ACTIVATE) => Some(Ask::Step),
            ("resume", event::ACTIVATE) => Some(Ask::Resume),
            ("run-anyway", event::ACTIVATE) => Some(Ask::RunAnyway),
            ("seek", event::INPUT | event::CHANGE_VALUE) => {
                let ms: f64 = ev.value.trim().parse().ok().filter(|m: &f64| m.is_finite())?;
                Some(Ask::Seek((ms / 1000.0).max(0.0)))
            }
            _ => None,
        }
    }

    /// Whether `node` is one the pane made (an event on it is the pane's).
    pub fn owns(&self, node: u32) -> bool {
        self.view.node(node).is_some()
    }

    /// The node id of a control, as drawn now.
    pub fn node_of(&self, act: PaneAct) -> Option<u32> {
        find(self.view.dom()?, act.name())
    }

    /// The tree as markup, for a test to read.
    pub fn markup(&self) -> String {
        self.view.dom().map(DomNode::markup).unwrap_or_default()
    }
}

fn find(n: &DomNode, act: &str) -> Option<u32> {
    if n.attrs.get(ACT).is_some_and(|a| a == act) {
        return Some(n.id);
    }
    n.kids.iter().find_map(|k| find(k, act))
}

fn button(act: PaneAct, label: &str, title: &str) -> DomNode {
    let mut b = DomNode::element("button", false)
        .with_attr("type", "button")
        .with_attr("title", title)
        .with_attr(ACT, act.name())
        .with_kids(vec![DomNode::text(label)]);
    b.listens = vec![event::ACTIVATE];
    b
}

fn seconds(ms: i64) -> String {
    format!("{}.{:03}", ms / 1000, ms % 1000)
}

fn timeline(t_ms: i64, top_ms: i64, paused: bool) -> DomNode {
    let top = top_ms.max(t_ms);
    let mut range = DomNode::element("input", false)
        .with_attr("type", "range")
        .with_attr("min", "0")
        .with_attr("max", &top.to_string())
        .with_attr("step", "1")
        .with_attr("aria-label", "Time in milliseconds")
        .with_attr("aria-valuemin", "0")
        .with_attr("aria-valuemax", &top.to_string())
        .with_attr("aria-valuenow", &t_ms.to_string())
        .with_attr("data-wb-keys", "slider")
        .with_attr(ACT, PaneAct::Seek.name());
    range.props.insert("value".into(), t_ms.to_string());
    range.listens = vec![event::INPUT, event::CHANGE_VALUE];
    let later = if top > t_ms {
        format!(" of {} s", seconds(top))
    } else {
        String::new()
    };
    let state = if paused { " (paused)" } else { "" };
    DomNode::element("div", false)
        .with_attr("class", "wb-timeline")
        .with_kids(vec![
            DomNode::element("div", false)
                .with_attr("class", "wb-transport")
                .with_attr("role", "toolbar")
                .with_attr("aria-label", "Transport")
                .with_kids(vec![
                    button(PaneAct::Pause, "Pause", "Stop the run where it is"),
                    button(PaneAct::Step, "Step", "Run one instant"),
                    button(PaneAct::Resume, "Resume", "Play from here"),
                ]),
            range,
            DomNode::element("span", false)
                .with_attr("class", "wb-readout")
                .with_kids(vec![DomNode::text(&format!("T {} s{later}{state}", seconds(t_ms)))]),
        ])
}

fn no_timeline() -> DomNode {
    DomNode::element("p", false)
        .with_attr("class", "wb-timeline-none")
        .with_kids(vec![DomNode::text(
            "This run has no timeline: it changes only when an input arrives or the text is edited.",
        )])
}

/// The card of a held run: what the place lacks, what the Program gets without it, and the button that runs it anyway.
fn held(notes: &[String]) -> DomNode {
    let items = notes
        .iter()
        .map(|n| DomNode::element("li", false).with_kids(vec![DomNode::text(n)]))
        .collect();
    DomNode::element("div", false)
        .with_attr("class", "wb-host-card")
        .with_attr("role", "group")
        .with_attr("aria-label", "This place lacks something the Program uses")
        .with_kids(vec![
            DomNode::element("p", false).with_kids(vec![DomNode::text(
                "This place does not offer everything the Program uses, so it has not started.",
            )]),
            DomNode::element("ul", false).with_kids(items),
            button(
                PaneAct::RunAnyway,
                "Run anyway",
                "Start the run; what this place lacks does its offline behavior",
            ),
        ])
}
