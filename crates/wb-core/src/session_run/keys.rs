//! The question for a key (bench/HOST.md `[host.page-fetch]`): a `Fetch` whose endpoint has an `auth` asks the page
//! whether it holds a value, ahead of the store, the limit and the approval. The value is the page's alone: the run
//! keeps no word that one is held, only that the person said *Not now*.

use super::SessionRun;
use super::tools::Judged;
use std::collections::BTreeSet;
use wb_abi::{Frame, Request};
use wb_run::{Asked, Outcome, Refusal};

/// An origin and a secret's name. The file is the run's.
type Key = (String, String);

/// A question asked of the page and not answered, with the requests that wait for it in push order.
struct Out {
    tag: u32,
    key: Key,
    requests: Vec<Asked>,
}

#[derive(Default)]
pub(super) struct Keys {
    /// One at most for a key.
    out: Vec<Out>,
    /// Never reset, so that an answer for a run that is gone names none.
    last_tag: u32,
    declined: BTreeSet<Key>,
}

impl Keys {
    pub(super) fn forget_run(&mut self) {
        self.out.clear();
        self.declined.clear();
    }
}

fn declined() -> Outcome {
    Outcome::Refused(Refusal::Declined)
}

impl SessionRun {
    /// Holds `asked` until the page says it holds the key for `origin` and `secret`.
    pub(super) fn with_key(&mut self, asked: Asked, origin: String, secret: String) {
        let key = (origin, secret);
        let keys = &mut self.effects.keys;
        if keys.declined.contains(&key) {
            // the run's own answer, so that a Program that asks again on it comes to rest (`answers.rs`)
            return self.effects.answer(asked, declined());
        }
        if let Some(out) = keys.out.iter_mut().find(|o| o.key == key) {
            out.requests.push(asked);
            return;
        }
        keys.last_tag += 1;
        let tag = keys.last_tag;
        let (origin, secret) = key.clone();
        keys.out.push(Out {
            tag,
            key,
            requests: vec![asked],
        });
        self.effects.out.push(Request::AskKey {
            tag,
            file: self.name.clone(),
            origin,
            secret,
        });
    }

    /// The page's answer to the question under `tag`: the requests that waited for it go on, or are declined. `None`
    /// when this run waits for no such answer.
    pub fn keyed_frame(&mut self, tag: u32, held: bool) -> Option<Frame> {
        let at = self.effects.keys.out.iter().position(|o| o.tag == tag)?;
        let out = self.effects.keys.out.remove(at);
        if !held {
            self.effects.keys.declined.insert(out.key);
        }
        for asked in out.requests {
            if !self.wanted(&asked) {
                continue;
            }
            if held {
                let (judged, t) = (Judged::of(&asked.request), self.run_t());
                self.once_stored(asked, judged, t);
            } else {
                self.effects.never_sent(asked, declined());
            }
        }
        Some(self.effects_frame())
    }
}
