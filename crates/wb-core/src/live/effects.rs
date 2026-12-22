//! The live run's requests to the host and their outcomes (`wb_run::Run::take_requests`, `answer`).

use super::Live;
use wb_abi::Patch;
use wb_run::{Answered, Asked, Clock, Outcome};

impl Live {
    /// The endpoints the run may call (`Run::endpoints`).
    pub fn endpoints(&self) -> Vec<wb_base::Value> {
        self.inner.run.endpoints().to_vec()
    }

    pub fn lock_endpoints(&mut self, endpoints: &[wb_base::Value]) {
        self.inner.run.lock_endpoints(endpoints);
    }

    /// What a Program that calls out uses, as `wb check` says it of a workbench.
    pub fn uses_note(&self) -> Option<String> {
        // every Program of the file, since `program open` can change which one runs
        let set = wb_host::uses_of_entry(self.inner.run.checked());
        let scopes = wb_host::scopes(self.inner.run.endpoints());
        let scopes: Vec<String> = scopes.iter().map(ToString::to_string).collect();
        set.contains(wb_host::Capability::NetCall)
            .then(|| set.uses_line_with(&scopes))
    }

    /// The event outputs that take requests.
    pub fn request_ports(&self) -> Vec<(String, &'static str)> {
        self.inner.run.request_ports()
    }

    /// The requests the run's committed steps pushed since the last call.
    pub fn take_requests(&mut self) -> Vec<Asked> {
        self.inner.run.take_requests()
    }

    /// Nothing the run pushed so far is to be performed (a recovery's replay).
    pub fn skip_requests(&mut self) -> Vec<wb_run::Asked> {
        self.inner.run.skip_requests()
    }

    /// Whether nothing but `run_start` brings this Program its `Started`: a demand Program that takes one.
    pub fn starts_on_demand(&self) -> bool {
        self.inner.run.clock() == Clock::Demand && self.inner.run.takes_start()
    }

    /// Runs the instant at 0 of a demand Program that takes `Started`; a clock brings every other one. True when it
    /// ran.
    pub fn run_start(&mut self) -> bool {
        let ran = self.starts_on_demand();
        let i = &mut *self.inner;
        if ran {
            // a trap is the run's stop, which the view says
            let _ = i.run.run_until(wb_run::Seconds::ZERO);
        }
        ran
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
