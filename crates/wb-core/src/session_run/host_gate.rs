//! Refusing up front, for a run the page or the headless page opens (`[host.refuse-up-front]`, bench/HOST.md): before a
//! new run starts, the checked file's capability set is compared with what the place offers (`wb_host`). A call the place
//! lacks refuses the run (N026). An input or effect it lacks holds the run, and the Timeline pane lists it with *Run
//! anyway*; once the person says so, the run starts and each capability behaves as `Def::without` says.

use super::{Taken, note};
use crate::live::HOST_HELD;
use wb_abi::schema::severity;
use wb_abi::{RunDiag, RunJob, RunReport};
use wb_host::{Capability, Offers, Place};

/// Where the session runs and what it was told to deny, and the hold a missing input or effect puts on a run.
#[derive(Clone, Debug)]
pub struct HostGate {
    place: Place,
    denied: Vec<Capability>,
    /// The person said *Run anyway* for the file named `anyway_for`.
    anyway_for: Option<String>,
    /// The job a hold kept back, and what the Program gets without each missing capability.
    held: Option<(RunJob, Vec<String>)>,
}

impl Default for HostGate {
    fn default() -> Self {
        HostGate {
            place: Place::Headless,
            denied: Vec::new(),
            anyway_for: None,
            held: None,
        }
    }
}

impl HostGate {
    pub fn set(&mut self, place: Place, denied: Vec<Capability>) {
        self.place = place;
        self.denied = denied;
    }

    /// What the Timeline pane lists while a run is held: one line per missing capability.
    pub fn notes(&self) -> Option<&[String]> {
        self.held.as_ref().map(|(_, n)| n.as_slice())
    }

    /// *Run anyway*: the held job, to take again with the hold lifted.
    pub fn accept(&mut self) -> Option<RunJob> {
        let (job, _) = self.held.take()?;
        self.anyway_for = Some(job.name.clone());
        Some(job)
    }

    /// The decision for the file `job` holds. `Some` when no run starts: refused (N026) or held. A text that does not
    /// check is not this gate's to judge (the run reports it).
    pub fn judge(&mut self, job: &RunJob, report: &mut RunReport) -> Option<Taken> {
        let sources = crate::sources::sources_of(&job.files);
        let ck = bench_check::check(&job.name, &job.text, &sources);
        if !ck.ok() {
            return None;
        }
        let mut offers = Offers::new(self.place);
        for c in &self.denied {
            offers.deny(*c);
        }
        let decision = offers.decide(&wb_host::uses_of_entry(&ck));
        if let Some(why) = decision.refusal {
            self.held = None;
            report.diags.push(RunDiag {
                severity: severity::ERROR,
                ..note(wb_run::N026, why)
            });
            return Some(Taken::NoRun);
        }
        if decision.anyway.is_empty() {
            self.held = None;
            self.anyway_for = None;
            return None;
        }
        let said = format!(
            "this place does not offer everything the Program uses: {}",
            decision.anyway_notes.join("; ")
        );
        // headless there is nobody to ask: it follows `--deny` and runs without (`[host.headless]`)
        if self.place == Place::Headless || self.anyway_for.as_deref() == Some(job.name.as_str()) {
            report.diags.push(note(HOST_HELD, said));
            return None;
        }
        report.diags.push(note(HOST_HELD, said));
        self.held = Some((job.clone(), decision.anyway_notes));
        Some(Taken::NoRun)
    }
}
