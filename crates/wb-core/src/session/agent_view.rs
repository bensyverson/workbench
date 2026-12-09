//! The Ask view: a box for the person's words, Ask, Stop and Undo, and the request as it stands (each step the agent took, its
//! answer, what to tell the person). A function of `wb_agent::State` to a `DomNode` tree, shown through a view over the Ask
//! pane's host so a frame carries only what changed.

use crate::chrome::tree::Tree;
use crate::page;
use wb_abi::Patch;
use wb_abi::schema::{clear_mark, enter_mark, event, scroll_mark};
use wb_agent::{Phase, State};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The editor-core pane number whose id range this view takes (2 to 5 are `chrome::panes`').
const PANE: u32 = 6;
const RANGE: u32 = 1 << 20;
/// Steps a view lists (the newest), and the characters of a step it shows.
const MAX_STEPS: usize = 12;
const MAX_CHARS: usize = 800;

fn clipped(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MAX_CHARS).collect();
    cut.push_str(" ...");
    cut
}

fn button(t: &mut Tree, parent: usize, key: &str, label: &str, off: bool) {
    let b = t.el(parent, "button", &[("type", "button")]);
    if off {
        t.node(b).attrs.insert("disabled".into(), String::new());
    }
    t.text(b, label);
    let n = t.node(b);
    n.key = Some(key.to_owned());
    n.listens = vec![event::CLICK];
}

/// The view for `state`; `sent` counts the requests begun: the box is emptied each time it changes (`clear_mark`).
pub fn ask_tree(state: &State, sent: u32, fill: &str) -> DomNode {
    let mut t = Tree::new("div", &[("class", "wb-ask")]);
    if !state.shown {
        return t.finish();
    }
    // the transcript above, the box and its bar pinned under it; the page keeps the transcript's end in view as it grows
    let log = t.el(
        0,
        "div",
        &[("class", "wb-ask-log"), (scroll_mark::ATTR, scroll_mark::END)],
    );
    let area = t.el(
        0,
        "textarea",
        &[
            ("rows", "2"),
            ("placeholder", "Ask for a change"),
            ("aria-label", "Ask for a change"),
            (enter_mark::ATTR, enter_mark::SUBMIT),
        ],
    );
    {
        let n = t.node(area);
        n.key = Some("ask_words".into());
        n.listens = vec![event::INPUT];
        n.attrs.insert(clear_mark::ATTR.into(), sent.to_string());
        // words a book's `ask` link left for the person
        n.props.insert("value".into(), fill.to_owned());
        if !state.can_ask {
            n.attrs.insert("disabled".into(), String::new());
        }
    }
    let bar = t.el(0, "div", &[("class", "wb-ask-bar")]);
    button(&mut t, bar, "ask", "Ask", !state.can_ask);
    let running = state.request.as_ref().is_some_and(|r| r.phase == Phase::Running);
    if running {
        button(&mut t, bar, "ask_stop", "Stop", false);
    }
    if let Some(r) = &state.request {
        if r.can_undo || r.undoing || r.undone {
            let label = if r.undone {
                "Undone"
            } else if r.undoing {
                "Undoing"
            } else {
                "Undo this request"
            };
            button(&mut t, bar, "ask_undo", label, !r.can_undo);
        }
        t.el_text(log, "p", &[("class", "wb-ask-words")], &r.words);
        for s in r.steps.iter().rev().take(MAX_STEPS).rev() {
            let class = if s.error { "wb-ask-step error" } else { "wb-ask-step" };
            let step = t.el(log, "div", &[("class", class)]);
            t.el_text(step, "pre", &[("class", "wb-ask-code")], &clipped(&s.code));
            t.el_text(step, "pre", &[("class", "wb-ask-result")], &clipped(&s.result));
        }
        if !r.answer.is_empty() {
            let answer = t.el(log, "div", &[("class", "wb-ask-answer")]);
            crate::markdown::render_into(&mut t, answer, &r.answer);
        }
        if let Some(n) = &r.notice {
            t.el_text(log, "p", &[("class", "wb-ask-notice")], n);
        }
        if let Some(why) = &r.undo_why {
            t.el_text(log, "p", &[("class", "wb-ask-notice")], &format!("Not undone: {why}"));
        }
        if r.phase == Phase::Stopped {
            t.el_text(log, "p", &[("class", "wb-ask-notice")], "Stopped.");
        }
    }
    t.finish()
}

/// The Ask view over its host.
pub struct AskView {
    view: View,
    shown: Option<(State, u32, String)>,
}

impl Default for AskView {
    fn default() -> AskView {
        AskView {
            view: View::new(page::ASK_HOST, PANE * RANGE, RANGE),
            shown: None,
        }
    }
}

impl AskView {
    /// The patches that bring the page to `state`, none when it already shows it.
    pub fn show(&mut self, state: &State, sent: u32, fill: &str) -> Vec<Patch> {
        let now = (state.clone(), sent, fill.to_owned());
        if self.shown.as_ref() == Some(&now) {
            return Vec::new();
        }
        // a tree too big for the range is tried again at the next frame
        match self.view.show(ask_tree(state, sent, fill)) {
            Ok(patches) => {
                self.shown = Some(now);
                patches
            }
            Err(_) => Vec::new(),
        }
    }

    fn find(n: &DomNode, key: &str) -> Option<u32> {
        if n.key.as_deref() == Some(key) {
            return Some(n.id);
        }
        n.kids.iter().find_map(|k| Self::find(k, key))
    }

    /// The id of the node keyed `key`.
    pub fn id_of(&self, key: &str) -> Option<u32> {
        self.view.dom().and_then(|d| Self::find(d, key))
    }

    /// The key of the node `id` names.
    pub fn key_at(&self, id: u32) -> Option<String> {
        self.view.node(id).and_then(|n| n.key.clone())
    }
}
