//! The dialog that holds a write until the person answers (bench/HOST.md `[host.approval]`), the run worker's own: a
//! `wb_ui::view::View` over `page::HELD_HOST`, outside every pane, in the run worker's range slot 6. It holds only what
//! it last drew; `session_run/approval.rs` holds the writes and judges the presses. The page shows the `dialog` modal
//! and reports when it was painted (`schema::held_mark`).

use super::held_text::Written;
use crate::page::HELD_HOST;
use wb_abi::Patch;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, event, held_mark, key_mark};
use wb_ui::dom::DomNode;
use wb_ui::view::View;

/// The run worker's range slot for the dialog (`run_pane::SLOT` 2, `status_run::SLOT` 4).
pub const SLOT: u32 = 6;

/// What a button of the dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldAct {
    Send,
    Decline,
    SendAll,
    SendNone,
}

impl HeldAct {
    const ALL: [HeldAct; 4] = [HeldAct::Decline, HeldAct::Send, HeldAct::SendAll, HeldAct::SendNone];

    fn name(self) -> &'static str {
        match self {
            HeldAct::Send => "send",
            HeldAct::Decline => "decline",
            HeldAct::SendAll => "send-all",
            HeldAct::SendNone => "send-none",
        }
    }
}

/// The attribute that says which button a node is.
const ACT: &str = "data-wb-act";

/// Whose request it is: a workbench file has no one Program to name.
pub enum Asker {
    Program(String),
    File(String),
}

/// The write on the dialog.
pub struct Card {
    /// Tells this write from every other the dialog has shown.
    pub serial: u32,
    /// How many writes wait, this one too.
    pub waiting: usize,
    /// An equal write was already sent, by an earlier run of the file.
    pub again: bool,
    /// Who asks, and the port the request left by.
    pub from: Asker,
    pub port: String,
    pub what: Written,
}

pub struct HeldDialog {
    view: View,
    /// The write drawn and how many waited.
    drawn: Option<(u32, usize, bool)>,
}

impl Default for HeldDialog {
    fn default() -> HeldDialog {
        HeldDialog {
            view: View::new(HELD_HOST, VIEW_NODE_BASE + SLOT * VIEW_NODE_SPAN, VIEW_NODE_SPAN),
            drawn: None,
        }
    }
}

impl HeldDialog {
    /// The patches that make the page show the write `state` names (its number, how many wait, whether it was sent
    /// before), made by `card` when the dialog shows another; `None`: no dialog.
    pub fn draw(&mut self, state: Option<(u32, usize, bool)>, card: impl FnOnce() -> Option<Card>) -> Vec<Patch> {
        if self.drawn == state {
            return Vec::new();
        }
        let mut out = Vec::new();
        // another write is another dialog: its scroll and its focus start afresh, and no node of the last is left
        if self
            .drawn
            .is_some_and(|(serial, ..)| state.is_none_or(|(s, ..)| s != serial))
        {
            out.extend(self.view.reset());
        }
        self.drawn = state;
        if let Some(card) = card() {
            out.extend(self.view.show(dialog(&card)).unwrap_or_default());
        }
        out
    }

    /// The number of the write drawn.
    pub fn serial(&self) -> Option<u32> {
        self.drawn.map(|(serial, ..)| serial)
    }

    /// The dialog's own node, as drawn now.
    pub fn root(&self) -> Option<u32> {
        self.view.dom().map(|d| d.id)
    }

    pub fn owns(&self, node: u32) -> bool {
        self.view.node(node).is_some()
    }

    /// The button `node` is.
    pub fn act_of(&self, node: u32) -> Option<HeldAct> {
        let name = self.view.node(node)?.attrs.get(ACT)?;
        HeldAct::ALL.into_iter().find(|a| a.name() == name)
    }

    /// The node of a button, as drawn now.
    pub fn node_of(&self, act: HeldAct) -> Option<u32> {
        find(self.view.dom()?, act.name())
    }

    /// The dialog as markup, for a test to read.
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

fn element(tag: &str, class: &str, kids: Vec<DomNode>) -> DomNode {
    DomNode::element(tag, false).with_attr("class", class).with_kids(kids)
}

fn said(tag: &str, class: &str, text: &str) -> DomNode {
    element(tag, class, vec![DomNode::text(text)])
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn parts(fields: &[(&'static str, String)]) -> DomNode {
    let rows = fields
        .iter()
        .flat_map(|(label, value)| [said("dt", "wb-held-label", label), said("dd", "wb-held-value", value)]);
    element("dl", "wb-held-parts", rows.collect())
}

fn button(act: HeldAct, label: &str) -> DomNode {
    let mut b = DomNode::element("button", false)
        .with_attr("type", "button")
        .with_attr(ACT, act.name())
        .with_attr(held_mark::TIMED, "")
        .with_kids(vec![DomNode::text(label)]);
    if act == HeldAct::Decline {
        b = b.with_attr(held_mark::ESCAPE, "");
    }
    b.listens = vec![event::ACTIVATE];
    b
}

fn dialog(card: &Card) -> DomNode {
    let waiting = match card.waiting {
        1 => String::new(),
        n => format!(" {n} wait; this is the oldest."),
    };
    let (kind, name) = match &card.from {
        Asker::Program(name) => ("Program", name),
        Asker::File(name) => ("file", name),
    };
    let who = format!(
        "From the {kind} \u{201c}{name}\u{201d}, port \u{201c}{}\u{201d}.{waiting}",
        card.port
    );
    let mut kids = vec![
        said("h2", "wb-held-title", "Send this request?"),
        said("p", "wb-held-who", &who),
    ];
    if card.again {
        kids.push(said(
            "p",
            "wb-held-again",
            "An equal request was already sent. Sending it again may do the same thing twice.",
        ));
    }
    let what = &card.what;
    if let Some(warning) = what.warning {
        kids.push(said("p", "wb-held-warning", warning));
    }
    // outside the box that scrolls, so that it is always in sight; the page shows the second part while there is more
    kids.push(element(
        "p",
        "wb-held-size",
        vec![
            DomNode::text(&capitalized(&what.size)),
            DomNode::element("span", false)
                .with_attr("class", "wb-held-more")
                .with_attr(held_mark::MORE, "")
                .with_kids(vec![DomNode::text(". There is more below: scroll to read all of it")]),
        ],
    ));
    let mut request = vec![parts(&what.fields)];
    for body in &what.bodies {
        request.push(said("p", "wb-held-note", &body.note));
        if let Some(text) = &body.text {
            request.push(said("pre", "wb-held-body", text));
            if body.reorders {
                let note = "Part of the body runs right to left. In the order it is sent:";
                request.push(said("p", "wb-held-note", note));
                request.push(said("pre", "wb-held-body wb-held-sent-order", text));
            }
        }
    }
    if !what.after.is_empty() {
        request.push(parts(&what.after));
    }
    let mut request = element("div", "wb-held-request", request);
    // reachable by Tab, so that the keyboard scrolls it
    request = request.with_attr("tabindex", "0").with_attr(held_mark::BOX, "");
    kids.push(request);
    let mut buttons = vec![
        button(HeldAct::Decline, "Don\u{2019}t send"),
        button(HeldAct::Send, "Send"),
    ];
    if !card.again {
        let label = format!("Send all to {} until the run ends", what.destination);
        buttons.push(button(HeldAct::SendAll, &label));
    }
    buttons.push(button(HeldAct::SendNone, "Send none until the run ends"));
    kids.push(element("div", "wb-held-buttons", buttons));
    element("dialog", "wb-held-dialog", kids)
        .with_attr("aria-label", "Send this request?")
        .with_attr("tabindex", "-1")
        .with_attr(held_mark::SHOWN, &card.serial.to_string())
        // no key a Program or the dock takes is heard from inside it
        .with_attr(key_mark::ATTR, key_mark::OWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warning_is_drawn_ahead_of_the_box_that_scrolls() {
        let card = |warning| Card {
            serial: 1,
            waiting: 1,
            again: false,
            from: Asker::Program("p".to_owned()),
            port: "out".to_owned(),
            what: Written {
                warning,
                destination: "d".to_owned(),
                size: "s".to_owned(),
                fields: Vec::new(),
                bodies: Vec::new(),
                after: Vec::new(),
            },
        };
        let drawn = |warning| {
            let mut dialog_ = HeldDialog::default();
            dialog_.draw(Some((1, 1, false)), || Some(card(warning)));
            dialog_.markup()
        };
        let markup = drawn(Some("nobody says so"));
        let at = markup.find("nobody says so").expect("drawn");
        assert!(at < markup.find("wb-held-request").expect("the box"), "{markup}");
        assert!(!drawn(None).contains("wb-held-warning"));
    }
}
