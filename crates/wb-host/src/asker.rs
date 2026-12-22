//! Who answers asks in a place (bench/HOST.md `[host.ask]`): the one seam between the run and whatever carries an ask
//! out. An asker writes the call and reads what came of it; it does no I/O and holds nothing. The place's own side
//! carries the texts.

use crate::ask::Answer;
use crate::sample::Sample;
use crate::{Place, Stopped};
use wb_base::Value;

/// What came of a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Answered(Answer),
    Refused(Stopped),
    Failed(String),
}

/// One way of asking a model. `request` is an `Ask` as the log writes it, which the run judged.
pub trait ModelAsker: Sync {
    /// Why `request` is refused before anything is sent or counted.
    fn refused(&self, request: &Value) -> Option<Stopped>;

    /// The call as text. `stored` says an equal ask was made before by a run an edit has restarted, so an answer kept
    /// for it will do.
    fn call(&self, request: &Value, stored: bool) -> String;

    /// What the call's reply comes to.
    fn read(&self, request: &Value, reply: &str) -> Reply;
}

/// The asker of `place`; `None` where nothing outside the run's host answers for it.
pub fn model_asker(place: Place) -> Option<&'static dyn ModelAsker> {
    match place {
        Place::Artifact => Some(&Sample),
        Place::Page | Place::Headless => None,
    }
}
