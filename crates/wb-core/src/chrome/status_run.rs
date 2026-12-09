//! The run worker's half of the status line (leaves P3xT81, fecTEO): T in seconds for a run in time, or what a person did
//! up to the shown state for a run whose T is no time (a gesture's previews count none, `wb_run::Phase`), and whether it
//! is paused. A `wb_ui::view::View` over `page::STATUS_RUN`, in the run worker's range slot 4; it holds only what it last drew.

use crate::page::STATUS_RUN;
use wb_abi::Patch;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The run worker's range slot for this half (2 is the Timeline pane, 7 the Debugger).
pub const SLOT: u32 = 4;

/// What the run's half of the status line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    /// No run: the half is empty.
    Idle,
    /// A run in time: T in milliseconds.
    Seconds { ms: i64, paused: bool },
    /// A run an audio device paces: T in milliseconds and the underruns the page has counted (`[audio.underrun]`).
    Audio { ms: i64, paused: bool, underruns: u64 },
    /// A run whose T moves a millisecond per logged entry (the demand clock, clock none): what a person did up to the shown
    /// state, counted apart from T (`wb_run::committed_through`).
    Inputs { count: i64, paused: bool },
}

impl RunStatus {
    /// The words of the half.
    pub fn text(&self) -> String {
        let (said, paused) = match *self {
            RunStatus::Idle => return String::new(),
            RunStatus::Seconds { ms, paused } => (format!("T {:.2} s", ms as f64 / 1000.0), paused),
            RunStatus::Audio { ms, paused, underruns } => (
                format!(
                    "T {:.2} s, {underruns} underrun{}",
                    ms as f64 / 1000.0,
                    if underruns == 1 { "" } else { "s" }
                ),
                paused,
            ),
            RunStatus::Inputs { count, paused } => (
                format!("after {count} {}", if count == 1 { "input" } else { "inputs" }),
                paused,
            ),
        };
        if paused { format!("{said} (paused)") } else { said }
    }
}

pub struct StatusRun {
    view: View,
    drawn: Option<RunStatus>,
}

impl Default for StatusRun {
    fn default() -> StatusRun {
        StatusRun::new()
    }
}

impl StatusRun {
    pub fn new() -> StatusRun {
        StatusRun {
            view: View::new(STATUS_RUN, VIEW_NODE_BASE + SLOT * VIEW_NODE_SPAN, VIEW_NODE_SPAN),
            drawn: None,
        }
    }

    /// The patches that make the half say `status`; none when it already does.
    pub fn draw(&mut self, status: RunStatus) -> Vec<Patch> {
        if self.drawn == Some(status) {
            return Vec::new();
        }
        let patches = match status {
            RunStatus::Idle if self.drawn.is_some() => self.view.reset(),
            RunStatus::Idle => Vec::new(),
            _ => self.view.show(line(&status)).unwrap_or_default(),
        };
        self.drawn = Some(status);
        patches
    }

    /// The tree as markup, for a test to read.
    pub fn markup(&self) -> String {
        self.view.dom().map(DomNode::markup).unwrap_or_default()
    }
}

fn line(status: &RunStatus) -> DomNode {
    DomNode::element("span", false)
        .with_attr("class", "wb-status-run")
        .with_kids(vec![DomNode::text(&status.text())])
}

#[cfg(test)]
mod tests {
    use super::RunStatus;

    #[test]
    fn one_input_is_singular_and_a_paused_run_says_so() {
        assert_eq!(
            RunStatus::Inputs {
                count: 1,
                paused: false
            }
            .text(),
            "after 1 input"
        );
        assert_eq!(
            RunStatus::Inputs { count: 3, paused: true }.text(),
            "after 3 inputs (paused)"
        );
        assert_eq!(RunStatus::Idle.text(), "");
    }
}
