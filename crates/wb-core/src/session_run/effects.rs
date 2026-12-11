//! The requests of the run's Program as the run worker performs them (bench/HOST.md `[host.effect]`): each is read from
//! the run after its instant, given to the page (a `Save` is a download), and its answer goes back to the run as the
//! outcome. An answer waits here while the run is scrubbed back, and one for a run that was replaced is dropped. A
//! recovery's replay is performed by nobody.

use super::SessionRun;
use super::frames::patches_frame;
use crate::downloads::Downloads;
use std::collections::VecDeque;
use wb_abi::schema::save_outcome;
use wb_abi::{Frame, Patch, Request};
use wb_host::Capability;
use wb_run::{Answered, Asked, Outcome, Refusal};

/// The tags of the files a step saves start here, apart from the tags of an action's files.
const FIRST_TAG: u32 = 1 << 24;

/// A request or an answer, for a host that lists them (`wb run`'s `effect` and `input` rows).
#[derive(Clone, Debug)]
pub enum EffectEvent {
    Asked(Asked),
    Answered(Asked, Outcome),
}

pub(super) struct Effects {
    downloads: Downloads,
    /// The files offered to the page and not answered.
    pending: Vec<(u32, Asked)>,
    /// Answers the run has not taken yet, oldest first.
    due: VecDeque<(Asked, Outcome)>,
    /// What the next frame asks of the page.
    pub(super) out: Vec<Request>,
    journal: Vec<EffectEvent>,
}

impl Default for Effects {
    fn default() -> Self {
        Effects {
            downloads: Downloads::starting_after(FIRST_TAG),
            pending: Vec::new(),
            due: VecDeque::new(),
            out: Vec::new(),
            journal: Vec::new(),
        }
    }
}

impl Effects {
    /// The run is gone: nobody waits for its answers.
    pub(super) fn forget_run(&mut self) {
        self.pending.clear();
        self.due.clear();
        self.out.clear();
    }

    fn answer(&mut self, asked: Asked, outcome: Outcome) {
        self.due.push_back((asked, outcome));
    }
}

/// A name a file can have everywhere: no folder, no control character, and an extension (`[host.save]`).
fn name_problem(name: &str) -> Option<String> {
    let extension = name
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty());
    (name.contains(['/', '\\']) || name.chars().any(char::is_control) || !extension)
        .then(|| format!("the file name {name:?} needs an extension and no `/`, `\\` or control character"))
}

/// The page's refusal code as an outcome. The platform's own words for a person saying no and for a size limit are
/// those; anything else is the attempt going wrong.
fn outcome_of(outcome: u32, code: &str) -> Outcome {
    match outcome {
        save_outcome::SAVED | save_outcome::DOWNLOADED => Outcome::Done,
        _ => match code {
            "declined" => Outcome::Refused(Refusal::Declined),
            "too_large" => Outcome::Refused(Refusal::TooLarge),
            code => Outcome::Failed(code.to_string()),
        },
    }
}

impl SessionRun {
    /// Reads what the run's steps asked of the host since the last time and starts on it.
    pub(super) fn collect_effects(&mut self) {
        if self.replaying() {
            return;
        }
        let asked = match (self.live.as_mut(), self.bench.as_mut()) {
            (Some(l), _) => l.take_requests(),
            (None, Some(b)) => b.take_requests(),
            (None, None) => return,
        };
        for asked in asked {
            self.effects.journal.push(EffectEvent::Asked(asked.clone()));
            self.perform(asked);
        }
    }

    /// Performs one request. A `Save` is the one there is: a second is another arm here and a row of
    /// `bench_check::EFFECTS`.
    fn perform(&mut self, asked: Asked) {
        if self.host.denies(Capability::FileSave) {
            return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
        }
        let field = |name: &str| asked.request.get(name).and_then(wb_base::Value::as_str).unwrap_or("");
        let name = field("name").to_owned();
        if let Some(why) = name_problem(&name) {
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        let kind = super::action_run::media_class(field("media"));
        let Some(bytes) = asked.bytes() else {
            return self
                .effects
                .answer(asked, Outcome::Failed("the bytes are not held".to_string()));
        };
        let ask = self.effects.downloads.offer(&name, kind, bytes.to_vec());
        if let Request::Download { tag, .. } = &ask {
            self.effects.pending.push((*tag, asked));
        }
        self.effects.out.push(ask);
    }

    /// The page's answer to a file a step saved; false when the tag is no such file's.
    pub(super) fn effect_saved(&mut self, tag: u32, outcome: u32, code: &str) -> bool {
        let Some(at) = self.effects.pending.iter().position(|(t, _)| *t == tag) else {
            return false;
        };
        let (_, asked) = self.effects.pending.remove(at);
        match self.effects.downloads.answer(tag, outcome, code).again {
            // the platform refused the extension: the same file goes zipped, and its answer is the request's
            Some(again) => {
                if let Request::Download { tag, .. } = &again {
                    self.effects.pending.push((*tag, asked));
                }
                self.effects.out.push(again);
            }
            None => self.effects.answer(asked, outcome_of(outcome, code)),
        }
        true
    }

    /// The request the file offered under `tag` is for (`wb run`, which performs it itself).
    pub fn effect_of(&self, tag: u32) -> Option<&Asked> {
        self.effects.pending.iter().find(|(t, _)| *t == tag).map(|(_, a)| a)
    }

    /// What came of the file offered under `tag`, as a host that performs it itself says (`respond`).
    pub fn effect_answered(&mut self, tag: u32, outcome: Outcome) -> Frame {
        if let Some(at) = self.effects.pending.iter().position(|(t, _)| *t == tag) {
            let (_, asked) = self.effects.pending.remove(at);
            self.effects.downloads.answer(tag, save_outcome::SAVED, "");
            self.effects.answer(asked, outcome);
        }
        self.effects_frame()
    }

    /// The requests and answers since the last call.
    pub fn take_effect_events(&mut self) -> Vec<EffectEvent> {
        std::mem::take(&mut self.effects.journal)
    }

    fn holds_history(&self) -> bool {
        match (&self.live, &self.bench) {
            (Some(l), _) => l.holds_later(),
            (None, Some(b)) => b.holds_later(),
            (None, None) => false,
        }
    }

    /// Whether answers wait that the run can take now.
    pub(super) fn has_answers(&self) -> bool {
        !self.effects.due.is_empty() && !self.replaying() && !self.holds_history()
    }

    /// Gives the run the answers that wait, and draws what came of them.
    pub(super) fn deliver_answers(&mut self) -> Vec<Patch> {
        let mut out = Vec::new();
        while self.has_answers() {
            let Some((asked, outcome)) = self.effects.due.pop_front() else {
                break;
            };
            let (answered, patches) = match (self.live.as_mut(), self.bench.as_mut()) {
                (Some(l), _) => l.deliver_outcome(&asked, &outcome),
                (None, Some(b)) => b.deliver_outcome(&asked, &outcome),
                (None, None) => (Answered::Gone, Vec::new()),
            };
            out.extend(patches);
            match answered {
                Answered::Logged(_) => self.effects.journal.push(EffectEvent::Answered(asked, outcome)),
                Answered::Later => {
                    self.effects.due.push_front((asked, outcome));
                    break;
                }
                Answered::Gone => {}
            }
        }
        out
    }

    /// The frame after an answer: the views it changed, and what it asks of the page.
    pub(super) fn effects_frame(&mut self) -> Frame {
        let mut patches = self.take_pending();
        patches.extend(self.deliver_answers());
        patches.extend(self.pane_patches());
        let mut f = patches_frame(patches);
        // the views' requests only: an answer waits while a seek replays, it is not this frame's to replay
        if let Some(l) = self.live.as_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        f.requests.extend(self.bench_request());
        f.requests.extend(self.requests());
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_abi::RunJob;

    /// `effects_frame` only collects the views' requests; it must not finish a seek it finds owed, which would
    /// replay the whole rest in that one call (as `tests/it/sliced_seek.rs` holds for the page's public calls).
    #[test]
    fn effects_frame_does_not_finish_an_owed_seek() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/headless_counter.bench"))
            .expect("the counter fixture");
        let mut s = SessionRun::new();
        let job = RunJob {
            job: 1,
            name: "counter.bench".into(),
            text,
            step: 1,
            base_step: 0,
            ..RunJob::default()
        };
        s.take(&job, None);
        for ms in (0..=2000).step_by(100) {
            s.display_frame(f64::from(ms));
            while s.has_more() {
                s.continue_frame();
            }
        }
        s.seek(0.75);
        assert!(s.has_more(), "the replay is owed before the call");
        s.effects_frame();
        let live = s.live().expect("a run");
        assert!(
            live.seeking(),
            "effects_frame books requests, it does not replay the rest"
        );
        assert!(live.t_exact() < wb_run::Seconds::from_f64(0.75).unwrap());
        let target = wb_run::Seconds::from_f64(0.75).unwrap();
        while s.has_more() {
            s.continue_frame();
        }
        assert_eq!(s.live().unwrap().t_exact(), target);
    }
}
