//! Refusing up front, for a run the page or the headless page opens (`[host.refuse-up-front]`, bench/HOST.md): before a
//! new run starts, the checked file's capability set is compared with what the place offers (`wb_host`). A call the place
//! lacks refuses the run (N026). An input or effect it lacks holds the run, and the Timeline pane lists it with *Run
//! anyway*; once the person says so, the run starts and each capability behaves as `Def::without` says.

use super::note;
use crate::live::{HOST_HELD, OPEN_FAILED};
use wb_abi::schema::{job_kind, severity};
use wb_abi::{RunDiag, RunJob, RunReport};
use wb_base::{Value, canonical};
use wb_host::{Capability, Destination, Offers, Place};

/// What the gate decided for a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The text may run (or be taken by the run it is for).
    Go,
    /// A hold: the person has to say *Run anyway*; a run already going keeps its last accepted text.
    Held,
    /// Refused (N026, or a place or `?deny=` the gate could not read): no run.
    Refused,
}

/// The job a hold kept back, the capabilities it waits on and what the Program gets without each.
#[derive(Clone, Debug)]
struct Hold {
    job: RunJob,
    caps: Vec<Capability>,
    notes: Vec<String>,
    /// The text's destinations, when it names one the run may not call: approving makes them the run's list.
    destinations: Option<Vec<Value>>,
}

/// Where the session runs and what it was told to deny, and the hold a missing input or effect puts on a text.
#[derive(Clone, Debug)]
pub struct HostGate {
    place: Place,
    denied: Vec<Capability>,
    granted: Vec<Capability>,
    /// The words the host gave that name no place or capability: every text is refused until it gives good ones.
    setup_error: Option<String>,
    /// The person said *Run anyway* for these capabilities of the file named so; a text that uses another one is held.
    accepted: Option<(String, Vec<Capability>)>,
    /// The capabilities a headless run or an accepted one has already noted (`WB009`), so an edit notes only a new one.
    noted: Vec<Capability>,
    held: Option<Hold>,
    /// Whether the last text judged keeps values and the place was not told to deny the store.
    keeps: bool,
}

impl Default for HostGate {
    fn default() -> Self {
        HostGate {
            place: Place::Headless,
            denied: Vec::new(),
            granted: Vec::new(),
            setup_error: None,
            accepted: None,
            noted: Vec::new(),
            held: None,
            keeps: false,
        }
    }
}

impl HostGate {
    pub fn set(&mut self, place: Place, denied: Vec<Capability>) {
        self.place = place;
        self.denied = denied;
        self.setup_error = None;
    }

    /// The session has a performer for `cap`.
    pub fn grant(&mut self, cap: Capability) {
        self.granted.push(cap);
    }

    /// The host's words: a place (`page`, `artifact`) and a comma-separated `?deny=` list. A word that names nothing
    /// refuses every text, with a finding naming what is known (as `wb run --deny` refuses), never a quiet default.
    pub fn set_words(&mut self, place: &str, deny: &str) {
        let place = Place::parse(place);
        let denied = wb_host::parse_denied(deny);
        self.setup_error = match (&place, &denied) {
            (None, _) => Some(format!(
                "the host named a place that is none of {}",
                Place::ALL.map(Place::word).join(", ")
            )),
            (_, Err(e)) => Some(format!("`?deny=` is refused: {e}")),
            _ => None,
        };
        self.place = place.unwrap_or(Place::Page);
        self.denied = denied.unwrap_or_default();
    }

    /// Whether the last text judged has `persist` fields and the place keeps them.
    pub fn keeps(&self) -> bool {
        self.keeps
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// Whether the place was told to take `cap` away (`--deny`, `?deny=`).
    pub fn denies(&self, cap: Capability) -> bool {
        self.denied.contains(&cap)
    }

    /// What the Timeline pane lists while a text is held: one line per missing capability.
    pub fn notes(&self) -> Option<&[String]> {
        self.held.as_ref().map(|h| h.notes.as_slice())
    }

    /// A text that does not check holds nothing back: its card goes, and the next text that checks is judged afresh.
    pub fn drop_hold(&mut self) {
        self.held = None;
    }

    /// What has been noted so far; [`HostGate::set_noted`] puts it back when a judged text's report is not sent (it
    /// waits for the store), so the report that is sent notes it.
    pub(super) fn noted(&self) -> Vec<Capability> {
        self.noted.clone()
    }

    pub(super) fn set_noted(&mut self, noted: Vec<Capability>) {
        self.noted = noted;
    }

    /// *Run anyway*: the held job, to take again with the hold lifted for what it waits on, the destinations it
    /// makes the run's list, if the person was asked about one, and whether it was held after a loss.
    pub fn accept(&mut self) -> Option<(RunJob, Option<Vec<Value>>, bool)> {
        let mut h = self.held.take()?;
        // the person has said so: the run it starts is theirs
        let lost = h.job.kind == job_kind::TEXT_AFTER_LOSS;
        if lost {
            h.job.kind = job_kind::TEXT;
        }
        self.accepted = Some((h.job.name.clone(), h.caps));
        Some((h.job, h.destinations, lost))
    }

    /// The decision for the file `job` holds, whose run may call `allowed` (`None`: there was none, and the text's own
    /// destinations are the first list). A text that does not check is not this gate's to judge (the run reports it).
    pub fn judge(&mut self, job: &RunJob, allowed: Option<&[Value]>, report: &mut RunReport) -> Verdict {
        self.keeps = false;
        if let Some(why) = &self.setup_error {
            self.held = None;
            report.diags.push(RunDiag {
                severity: severity::ERROR,
                ..note(OPEN_FAILED, format!("the run did not start: {why}"))
            });
            return Verdict::Refused;
        }
        let sources = crate::sources::sources_of(&job.files);
        let ck = bench_check::check(&job.name, &job.text, &sources);
        if !ck.ok() {
            return Verdict::Go;
        }
        let mut offers = Offers::new(self.place);
        for c in &self.denied {
            offers.deny(*c);
        }
        for c in &self.granted {
            offers.grant(*c);
        }
        let uses = wb_host::uses_of_entry(&ck);
        self.keeps = uses.contains(Capability::Store) && !self.denied.contains(&Capability::Store);
        let decision = offers.decide(&uses);
        if let Some(why) = decision.refusal {
            self.held = None;
            report.diags.push(RunDiag {
                severity: severity::ERROR,
                ..note(wb_run::N026, why)
            });
            return Verdict::Refused;
        }
        // headless there is nobody to ask: the list stays as it is, and a request outside it is refused
        let calls = uses.contains(Capability::NetCall);
        let asks = self.place != Place::Headless
            && (calls || uses.contains(Capability::Model) || uses.contains(Capability::Tool));
        let added = allowed
            .filter(|_| asks)
            .and_then(|allowed| added_destinations(&ck, allowed));
        // a run that was lost and not recovered may have asked things already: a new one waits for the person
        let fetches =
            calls && self.granted.contains(&Capability::NetCall) && !self.denied.contains(&Capability::NetCall);
        let tools = uses.contains(Capability::Tool) && offers.offers(Capability::Tool);
        let lost = job.kind == job_kind::TEXT_AFTER_LOSS && asks && (fetches || tools);
        if decision.anyway.is_empty() && added.is_none() && !lost {
            self.held = None;
            self.accepted = None;
            self.noted.clear();
            return Verdict::Go;
        }
        let mut notes = decision.anyway_notes;
        let destinations = added.map(|(destinations, new)| {
            let allowed = allowed.unwrap_or_default();
            notes.extend(new.iter().flat_map(|dest| destination_notes(dest, allowed)));
            destinations
        });
        if lost {
            let all = added_destinations(&ck, &[]).map(|(_, new)| wb_host::scope_texts(&new));
            let repeatable = |cap| (fetches && cap == Capability::NetCall) || (tools && cap == Capability::Tool);
            let all = all.into_iter().flatten().filter(|(cap, _)| repeatable(*cap));
            let all: Vec<String> = all.map(|(_, scope)| scope).collect();
            notes.push(format!(
                "the run was lost and is not recovered, and a new one may repeat what it had asked of {}",
                all.join(", ")
            ));
        }
        let said = format!("this place asks before it runs this: {}", notes.join("; "));
        let said = match destinations {
            None if lost => said,
            None => format!(
                "this place does not offer everything the Program uses: {}",
                notes.join("; ")
            ),
            Some(_) => said,
        };
        let accepted = self
            .accepted
            .as_ref()
            .is_some_and(|(name, caps)| *name == job.name && decision.anyway.iter().all(|c| caps.contains(c)));
        // headless there is nobody to ask: it follows `--deny` and runs without (`[host.headless]`)
        if destinations.is_none() && !lost && (self.place == Place::Headless || accepted) {
            self.held = None;
            if decision.anyway.iter().any(|c| !self.noted.contains(c)) {
                report.diags.push(note(HOST_HELD, said));
            }
            self.noted = decision.anyway;
            return Verdict::Go;
        }
        report.diags.push(note(HOST_HELD, said));
        // what was approved before stays approved beside what is asked now
        let mut caps = decision.anyway;
        if let Some((name, before)) = &self.accepted
            && *name == job.name
        {
            caps.extend(before.iter().filter(|c| !caps.contains(c)).copied().collect::<Vec<_>>());
        }
        self.held = Some(Hold {
            job: job.clone(),
            caps,
            notes,
            destinations,
        });
        Verdict::Held
    }
}

/// The card's lines for a destination the run's list does not cover: an origin by itself, a model by its capability
/// too. One the list holds under a tighter limit says the limit it had and the one it asks for.
fn destination_notes(dest: &Value, allowed: &[Value]) -> Vec<String> {
    let named = |dest: &Value| {
        wb_host::scope_texts(std::slice::from_ref(dest))
            .into_iter()
            .map(|(cap, scope)| match cap {
                Capability::NetCall => scope,
                _ => format!("{} {scope}", cap.id()),
            })
            .collect::<Vec<_>>()
    };
    let bare = canonical(&wb_host::without_limit(dest));
    let held = allowed.iter().filter(|e| canonical(&wb_host::without_limit(e)) == bare);
    // none of them covers it: each is said, since any may be the one the person had in mind
    let held: Vec<String> = held.map(|e| wb_host::Limit::of(e).to_string()).collect();
    let was = (!held.is_empty()).then(|| held.join(" or "));
    let unlimited = wb_host::Limit::of(dest).is_none();
    named(dest)
        .into_iter()
        .map(|named| match &was {
            Some(was) => {
                let none = if unlimited { ", with no limit" } else { "" };
                format!("the edit loosens a limit this run holds ({was}): {named}{none}")
            }
            None => format!("the edit adds a destination this run may not call: {named}"),
        })
        .collect()
}

/// The destinations of the build of `ck`, and those among them a place would call that `allowed` lacks; `None` when it
/// lacks none. A text that does not build adds none: its run does not open either.
fn added_destinations(ck: &bench_check::Checked, allowed: &[Value]) -> Option<(Vec<Value>, Vec<Value>)> {
    let program = bench_eval::Program::build(ck, Default::default()).ok()?.program;
    let all = wb_run::destinations(ck, &program);
    let new: Vec<Value> = all
        .iter()
        .filter(|e| !wb_host::holds_destination(allowed, e))
        .filter(|e| match Destination::of(e) {
            Some(Destination::Model) => true,
            Some(Destination::Endpoint) | None => wb_host::endpoint_problem(e).is_none(),
            Some(Destination::Tool) => wb_host::tool::tool_problem(e).is_none(),
        })
        .cloned()
        .collect();
    (!new.is_empty()).then_some((all, new))
}
