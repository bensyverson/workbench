//! The live run's requests to the host and their outcomes (`wb_run::Run::take_requests`, `answer`).

use super::Live;
use wb_abi::Patch;
use wb_run::{Answered, Asked, Clock, Outcome};

impl Live {
    /// The event outputs that take requests.
    pub fn request_ports(&self) -> Vec<String> {
        self.inner.run.request_ports()
    }

    /// The requests the run's committed steps pushed since the last call.
    pub fn take_requests(&mut self) -> Vec<Asked> {
        self.inner.run.take_requests()
    }

    /// Nothing the run pushed so far is to be performed (a recovery's replay).
    pub fn skip_requests(&mut self) {
        self.inner.run.skip_requests();
    }

    /// Gives the run the outcome of `asked`. A demand Program has no clock to bring the outcome's instant, so it is run
    /// to it here; the view is drawn again.
    pub fn deliver_outcome(&mut self, asked: &Asked, outcome: &Outcome) -> (Answered, Vec<Patch>) {
        let i = &mut *self.inner;
        let answered = i.run.answer(asked, outcome);
        let Answered::Logged(at) = answered else {
            return (answered, Vec::new());
        };
        if i.run.clock() == Clock::Demand {
            while i.run.t() < at {
                // a trap is the run's stop, which the view says
                if !matches!(i.run.step(), Ok(Some(_))) {
                    break;
                }
            }
        }
        let keep = i.chosen;
        let mut patches = i.render_all(keep);
        patches.extend(i.mark_held());
        (answered, patches)
    }
}
