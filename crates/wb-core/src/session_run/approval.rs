//! The host holds every write until the person says yes to that exact request (bench/HOST.md `[host.approval]`): the
//! writes that wait, what *Send all* and *Send none* cover, the presses, and what a lost worker's write is told. The
//! request performed on a yes is the one held here, which is the one the dialog drew. Headless there is no dialog:
//! `wb run`'s responses and its policy file stand for the person (`headless/policy.rs`).

use super::SessionRun;
use super::effects::wanted;
use super::tools::Judged;
use crate::chrome::held_dialog::{Asker, Card, HeldAct, HeldDialog};
use crate::chrome::held_text::{HeldFor, line, written};
use std::collections::{BTreeMap, VecDeque};
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_base::{Value, canonical};
use wb_host::Place;
use wb_run::{Asked, Outcome, Refusal};

/// How long a write is shown before a press answers it, in ms, so that a click meant for the page beneath does not.
const GUARD_MS: f64 = 500.0;

/// A write that waits for the person.
struct Held {
    serial: u32,
    asked: Asked,
    /// Why it is here, as judged before it came.
    judged: Judged,
    /// What the dialog last said of it: an equal write was already sent.
    again: bool,
}

/// A destination the person has answered for until the run ends, with the state's count of starts over: one that
/// starts over is another run's.
type Grant = (String, u32);

#[derive(Default)]
pub(super) struct Approvals {
    queue: VecDeque<Held>,
    /// *Send all* (true) or *Send none* (false).
    grants: BTreeMap<Grant, bool>,
    last_serial: u32,
    dialog: HeldDialog,
    /// When the write on the dialog was painted, on the page's clock.
    painted_at: Option<f64>,
}

/// What *Send all* and *Send none* are keyed by: the kind of request and its endpoint without its limit, or for a kind
/// that names none the whole request.
fn destination(kind: &str, request: &Value) -> String {
    let to = request.get("to").map(wb_host::without_limit);
    canonical(&Value::Array(vec![
        Value::string(kind),
        to.unwrap_or_else(|| request.clone()),
    ]))
}

fn grant_of(asked: &Asked) -> Grant {
    (destination(asked.effect.request, &asked.request), asked.restarts)
}

impl Approvals {
    /// The run is gone, and what waited and what was answered for it with it.
    pub(super) fn forget_run(&mut self) {
        self.queue.clear();
        self.grants.clear();
    }

    /// A new text ends *Send all* and *Send none*.
    pub(super) fn end_grants(&mut self) {
        self.grants.clear();
    }

    /// Whether the person has said *Send none* of the tool `asked` calls, which holds though the tool has since been
    /// vouched for. An endpoint's covers what was held, its writes, and not its reads.
    pub(super) fn said_none(&self, asked: &Asked) -> bool {
        asked.effect.request == "Invoke" && self.grants.get(&grant_of(asked)) == Some(&false)
    }

    fn next_serial(&mut self) -> u32 {
        self.last_serial += 1;
        self.last_serial
    }

    fn state(&self) -> Option<(u32, usize, bool)> {
        self.queue.front().map(|h| (h.serial, self.queue.len(), h.again))
    }
}

impl SessionRun {
    /// A write that nothing else stops, the kept values stored and its limit counted: the person's to send. Headless
    /// `wb run` stands for them.
    pub(super) fn put_to_person(&mut self, asked: Asked, judged: Judged) {
        if self.host.place() == Place::Headless {
            return self.hand(asked, judged);
        }
        match self.effects.approvals.grants.get(&grant_of(&asked)) {
            Some(false) => self.effects.answer(asked, Outcome::Refused(Refusal::Declined)),
            Some(true) if !self.sent_before(&asked) => self.hand(asked, judged),
            _ => {
                let serial = self.effects.approvals.next_serial();
                let again = false;
                self.effects.approvals.queue.push_back(Held {
                    serial,
                    asked,
                    judged,
                    again,
                });
            }
        }
    }

    /// Whether `asked` is to be said to be already sent, as of now.
    fn sent_before(&self, asked: &Asked) -> bool {
        self.effects.sent_before(asked, &self.name, self.run_id)
    }

    /// A branch left some of what waits behind, or an edit started its state over: nobody waits for it, so it leaves
    /// the dialog unperformed.
    pub(super) fn drop_gone_writes(&mut self) {
        let (live, bench) = (self.live.as_ref(), self.bench.as_ref());
        self.effects.approvals.queue.retain(|h| wanted(live, bench, &h.asked));
    }

    /// An event on a node of the dialog's: the page's word that the write was painted, or a press. False when the node
    /// is not the dialog's.
    pub(super) fn held_event(&mut self, ev: &Event) -> bool {
        let approvals = &mut self.effects.approvals;
        if !approvals.dialog.owns(ev.node) {
            return false;
        }
        let time = |s: &str| s.parse::<f64>().ok().filter(|t| t.is_finite());
        let front = approvals.queue.front().map(|h| h.serial);
        let shown = approvals.dialog.serial().filter(|s| Some(*s) == front);
        match ev.kind {
            event::CHANGE_VALUE if Some(ev.node) == approvals.dialog.root() => {
                let said = ev
                    .value
                    .split_once(' ')
                    .and_then(|(s, t)| Some((s.parse::<u32>().ok()?, time(t)?)));
                if let Some((serial, at)) = said
                    && Some(serial) == shown
                {
                    approvals.painted_at.get_or_insert(at);
                }
            }
            event::ACTIVATE if shown.is_some() => {
                let late = time(&ev.value)
                    .zip(approvals.painted_at)
                    .is_some_and(|(at, painted)| at - painted >= GUARD_MS);
                if let Some(act) = approvals.dialog.act_of(ev.node).filter(|_| late) {
                    self.answer_held(act);
                }
            }
            _ => {}
        }
        true
    }

    fn answer_held(&mut self, act: HeldAct) {
        let shown = self.effects.approvals.dialog.serial();
        // a branch not yet heard of may have left the write behind: `hand` would hear of it too late for this one
        self.note_branch();
        self.drop_gone_writes();
        if self.effects.approvals.queue.front().map(|h| h.serial) != shown {
            return;
        }
        let Some(held) = self.effects.approvals.queue.pop_front() else {
            return;
        };
        let grant = grant_of(&held.asked);
        match act {
            HeldAct::Send => self.hand(held.asked, held.judged),
            HeldAct::Decline => self.effects.never_sent(held.asked, Outcome::Refused(Refusal::Declined)),
            HeldAct::SendAll | HeldAct::SendNone => {
                let all = act == HeldAct::SendAll;
                self.effects.approvals.grants.insert(grant.clone(), all);
                let queue = std::mem::take(&mut self.effects.approvals.queue);
                for h in std::iter::once(held).chain(queue) {
                    if grant_of(&h.asked) != grant {
                        self.effects.approvals.queue.push_back(h);
                    } else if !all {
                        self.effects.never_sent(h.asked, Outcome::Refused(Refusal::Declined));
                    } else if self.sent_before(&h.asked) {
                        // not covered by *Send all*: judged here, after what was just sent
                        self.effects.approvals.queue.push_back(h);
                    } else {
                        self.hand(h.asked, h.judged);
                    }
                }
            }
        }
    }

    /// Says of the write about to be shown whether an equal one was already sent. A write whose word changes is shown
    /// as another, so that what was read is read again.
    fn judge_front(&mut self) {
        let Some(front) = self.effects.approvals.queue.front() else {
            return;
        };
        let again = self.sent_before(&front.asked);
        if again == front.again {
            return;
        }
        let serial = self.effects.approvals.next_serial();
        if let Some(front) = self.effects.approvals.queue.front_mut() {
            (front.serial, front.again) = (serial, again);
        }
    }

    /// The patches that bring the dialog up to date.
    pub(super) fn held_patches(&mut self) -> Vec<Patch> {
        let from = match &self.live {
            Some(l) => Asker::Program(line(l.program())),
            None => Asker::File(line(&self.name)),
        };
        self.drop_gone_writes();
        self.judge_front();
        let approvals = &mut self.effects.approvals;
        let state = approvals.state();
        if approvals.dialog.serial() != state.map(|s| s.0) {
            approvals.painted_at = None;
        }
        let front = approvals.queue.front();
        approvals.dialog.draw(state, || {
            let held = front?;
            Some(Card {
                serial: held.serial,
                waiting: state?.1,
                again: held.again,
                from,
                port: line(&held.asked.port),
                what: written(
                    held.asked.effect.request,
                    &held.asked.request,
                    held.judged.held_for().unwrap_or(HeldFor::Write),
                    &bench_rt::blob::get,
                ),
            })
        })
    }

    /// The node of a button of the dialog, as drawn now (for tests).
    pub fn held_node(&self, act: HeldAct) -> Option<u32> {
        self.effects.approvals.dialog.node_of(act)
    }

    /// The dialog's node and the number of the write it shows (for tests).
    pub fn held_shown(&self) -> Option<(u32, u32)> {
        let dialog = &self.effects.approvals.dialog;
        dialog.root().zip(dialog.serial())
    }

    /// The dialog as markup (for tests).
    pub fn held_markup(&self) -> String {
        self.effects.approvals.dialog.markup()
    }
}

#[cfg(test)]
mod tests {
    use super::destination;

    #[test]
    fn a_grant_is_for_one_kind_of_request_and_one_endpoint_whatever_its_limit() {
        let r = |limit: u32| {
            wb_base::parse(&format!(
                r#"{{"to": {{"origin": "https://a.example", "limit": {{"perHour": {limit}}}}}}}"#
            ))
            .expect("JSON")
        };
        assert_eq!(destination("Fetch", &r(1)), destination("Fetch", &r(2)));
        assert_ne!(destination("Fetch", &r(1)), destination("Call", &r(1)));
    }
}
