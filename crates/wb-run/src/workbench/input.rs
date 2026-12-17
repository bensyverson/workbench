//! The composed run's log: an outside input addressed `<part>.<input>` or `<slider>` (`[wb.log]`),
//! checked against the wires and then by the part's own run, and forwarded to it.

use super::WorkbenchRun;
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::run::{Note, Pacing, RunError, refuse};
use crate::seconds::Seconds;

impl<'a> WorkbenchRun<'a> {
    /// Logs an outside input: an event or value input addressed `<part>.<input>`
    /// (`<part>.<input>.<name>` for a port per declared name, `<part>.<case>` for a union's case), a
    /// slider by its `let`, or a frame (a display run's). Refused, nothing logged: a stamp at or
    /// before the last instant run (N021); no such part (N009); an input a wire feeds, a slider a
    /// wire feeds, no such slider, a frame in a headless run, a rebuild (it goes in through
    /// `rebuild_at`) (N011); and whatever the part's own run refuses it for (N011, N012, N008).
    pub fn input(&mut self, input: Input) -> Result<(), RunError> {
        self.refusal_of(&input)?;
        self.log_push(input.clone());
        self.forward(&input);
        Ok(())
    }

    /// Logs an input a replay takes from the record that may read only under a build a rebuild puts in force (see
    /// `finish` in replay.rs): refused now for what no rebuild in place changes ([`WorkbenchRun::standing_refusal`]),
    /// and judged against the build in force as it applies, in its part (a note, N011 for a port a wire feeds under
    /// that build, and the part's own run's codes).
    pub(super) fn log_unjudged(&mut self, input: Input) -> Result<(), RunError> {
        self.standing_refusal(&input)?;
        self.log_push(input.clone());
        self.forward(&input);
        Ok(())
    }

    /// Notes the picks the live page put back after the last rebuild that landed (`LiveBench::replay_picks`), on that
    /// rebuild's entry, so the record holds what the rebuild's fresh `init` forgot and a replay puts them back when the
    /// rebuild lands (leaf `7CcCLY`). An entry already holding the pick keeps it once. Nothing when the log holds no
    /// rebuild.
    pub fn note_replayed(&mut self, picks: &[(String, wb_base::Value)]) {
        if let Some(entry) = self
            .log
            .iter_mut()
            .rev()
            .find(|i| i.kind == crate::log::InputKind::Rebuild)
        {
            entry.replayed.retain(|held| !picks.contains(held));
            entry.replayed.extend(picks.iter().cloned());
        }
    }

    /// Puts an event addressed `<part>.<input>` back in the part's wait at T, as the state a rebuild derived anew should
    /// hold: nothing is logged and T does not move (see `Run::restore_event`). Refused when the address is no part's
    /// event input, or a wire feeds it.
    pub fn restore_event(&mut self, address: &str, value: wb_base::Value) -> Result<(), RunError> {
        let (p, port) = self.restorable(address, &value)?;
        self.parts[p].restore_event(&port, value)
    }

    /// Puts back what the rebuilds that landed at `t` noted (`note_replayed`): nothing in the live run, which notes
    /// them after the instant, and the live page's own put-backs in a replay. It runs after the whole instant, as the
    /// page does after its rebuild, so the steps it makes are no instant of the record.
    pub(super) fn put_back(&mut self, t: Seconds) {
        let picks: Vec<_> = self
            .log
            .iter()
            .filter(|i| i.kind == crate::log::InputKind::Rebuild && i.t == t)
            .flat_map(|i| i.replayed.iter().cloned())
            .collect();
        for (address, value) in picks {
            // a refusal here was a refusal in the run too
            if let Ok((p, port)) = self.restorable(&address, &value) {
                let _ = self.parts[p].restore_unrecorded(&port, value);
            }
        }
    }

    /// The part and port a put-back of `address` goes to.
    fn restorable(&self, address: &str, value: &wb_base::Value) -> Result<(usize, String), RunError> {
        let probe = Input::event(self.t, address, value.clone());
        let (p, port) = self.address(&probe)?;
        if self.plan.wires.iter().any(|w| w.to == p && w.address == port) {
            return Err(refuse(N011, format!("`{address}` is fed by a wire, not the log")));
        }
        Ok((p, port))
    }

    /// A slider move now: [`WorkbenchRun::input`] stamped at T, or a millisecond past the last instant run when one ran
    /// there (the stamp rule `rebuild_now` has, written out here, not shared). Returns the stamp; run to it to see the
    /// move.
    pub fn input_now(&mut self, slider: &str, value: wb_base::Value) -> Result<Seconds, RunError> {
        let stamp = match self.last_instant {
            Some(last) if last >= self.t => last.plus(Seconds::MILLI).unwrap_or(last),
            _ => self.t,
        };
        self.input(Input::param(stamp, slider, value))?;
        Ok(stamp)
    }

    /// Tells every part that takes a `WallTime` what the host's clock reads at T (`Run::observe_wall`): each logs its own
    /// entry, addressed `<part>.host.date`, when its reading is the first or has drifted. True when any part logged.
    pub fn observe_wall(&mut self, reading: crate::WallReading) -> Result<bool, RunError> {
        self.observe_wall_behind(reading, 0)
    }

    /// [`observe_wall`](Self::observe_wall) with the time the run itself lost (`Run::observe_wall_behind`).
    pub fn observe_wall_behind(&mut self, reading: crate::WallReading, behind_ms: i64) -> Result<bool, RunError> {
        let entries: Vec<Input> = self
            .parts
            .iter()
            .zip(&self.names)
            .filter_map(|(part, name)| {
                let mut entry = part.wall_entry(reading, self.last_instant, behind_ms)?;
                entry.name = format!("{name}.{}", crate::WALL_INPUT);
                Some(entry)
            })
            .collect();
        let any = !entries.is_empty();
        for entry in entries {
            self.input(entry)?;
        }
        Ok(any)
    }

    /// Tells each part what the host's store holds for it (`Run::restore_kept`), before the first instant: the parts by
    /// name, each with an object by field name; a part not named has nothing stored. Each entry is addressed
    /// `<part>.host.store`. True when any part has a `persist` field.
    pub fn restore_kept(&mut self, stored: &[(String, wb_base::Value)]) -> Result<bool, RunError> {
        let mut entries = Vec::new();
        for (part, name) in self.parts.iter().zip(&self.names) {
            if part.kept_names().next().is_none() {
                continue;
            }
            let values = stored.iter().find(|(n, _)| n == name).map(|(_, v)| v);
            let picked: Vec<(&str, wb_base::Value)> = part
                .kept_names()
                .filter_map(|f| Some((f, values?.get(f)?.clone())))
                .collect();
            let address = format!("{name}.{}", crate::STORE_INPUT);
            let entry = crate::run::store_entry(part.kept_names(), picked);
            entries.push(Input::value(Seconds::ZERO, &address, entry));
        }
        let any = !entries.is_empty();
        for entry in entries {
            self.input(entry)?;
        }
        Ok(any)
    }

    /// What the host is to keep, part by part (`Run::take_kept`); nothing while a later history is held.
    pub fn take_kept(&mut self) -> Vec<(String, wb_base::Value)> {
        if self.holds_later_history() {
            return Vec::new();
        }
        self.parts
            .iter_mut()
            .zip(&self.names)
            .filter_map(|(part, name)| Some((name.clone(), part.take_kept()?)))
            .collect()
    }

    /// Appends a judged input to the log (a frame also to the frames' stamps).
    pub(super) fn log_push(&mut self, input: Input) {
        if input.kind == InputKind::Frame {
            let at = self.frames.partition_point(|f| *f <= input.t);
            self.frames.insert(at, input.t);
        }
        self.log.push(input);
    }

    /// Puts a judged input in the logs of the parts it goes to, with no check against the build in
    /// force: a slider in the parts that read it, a frame in every part, a rebuild in every part
    /// (and its plan waits for its stamp), the rest in the part and at the address it names.
    pub(super) fn forward(&mut self, input: &Input) {
        match input.kind {
            InputKind::Param => {
                for r in self.readers(&input.name) {
                    self.parts[r].log_forwarded(input.clone());
                }
            }
            InputKind::Frame => {
                for p in &mut self.parts {
                    p.log_forwarded(input.clone());
                }
            }
            InputKind::Rebuild => {
                for p in &mut self.parts {
                    p.log_forwarded(input.clone());
                }
                if let Some(plan) = input.text().and_then(|text| self.plan_of(&input.name, text)) {
                    let at = self.switches.partition_point(|(t, _)| *t <= input.t);
                    self.switches.insert(at, (input.t, plan));
                }
            }
            InputKind::Event | InputKind::Value | InputKind::Target => {
                if let Ok((p, address)) = self.address(input) {
                    let mut forwarded = input.clone();
                    forwarded.name = address;
                    let restored = forwarded.name == crate::STORE_INPUT;
                    let noted = self.parts[p].notes().len();
                    self.parts[p].log_forwarded(forwarded);
                    // a kept value the part dropped is the workbench's note too
                    if restored {
                        for n in &self.parts[p].notes()[noted..] {
                            self.notes.push(Note {
                                message: format!("part `{}`: {}", self.names[p], n.message),
                                ..n.clone()
                            });
                        }
                    }
                    // a kept value read by a wire's producer goes down its wires before any instant
                    if restored {
                        for w in 0..self.plan.wires.len() {
                            if !self.plan.wires[w].event {
                                self.send_value(w, Seconds::ZERO);
                            }
                        }
                    }
                }
            }
        }
    }

    fn readers(&self, slider: &str) -> Vec<usize> {
        self.plan
            .composed
            .params
            .iter()
            .find(|p| p.name == slider)
            .map(|p| {
                p.read_by
                    .iter()
                    .filter_map(|n| self.names.iter().position(|x| x == n))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn address(&self, input: &Input) -> Result<(usize, String), RunError> {
        let parts = || self.names.join(", ");
        let Some((part, address)) = input.name.split_once('.') else {
            return Err(refuse(
                N009,
                format!(
                    "`{}` names no part: a workbench's log addresses `<part>.<input>` (its parts: {})",
                    input.name,
                    parts()
                ),
            ));
        };
        let p = self
            .names
            .iter()
            .position(|n| n == part)
            .ok_or_else(|| refuse(N009, format!("no part `{part}` (the parts: {})", parts())))?;
        Ok((p, address.to_string()))
    }

    fn refusal_of(&self, input: &Input) -> Result<(), RunError> {
        if let Some(last) = self.last_instant
            && input.t <= last
        {
            return Err(refuse(
                N021,
                format!(
                    "the input `{}` is stamped {}, at or before the last instant run, {}",
                    input.name,
                    input.t.text(),
                    last.text()
                ),
            ));
        }
        if let Some(e) = crate::run::frame_behind(input, self.t, self.pacing) {
            return Err(e);
        }
        self.standing_refusal(input)?;
        match input.kind {
            InputKind::Frame | InputKind::Rebuild => Ok(()),
            InputKind::Target => {
                let (p, address) = self.address(input)?;
                let mut forwarded = input.clone();
                forwarded.name = address;
                match self.parts[p].refusal(&forwarded) {
                    Some(e) => Err(RunError {
                        message: format!("part `{}`: {}", self.names[p], e.message),
                        ..e
                    }),
                    None => Ok(()),
                }
            }
            InputKind::Param => {
                for r in self.readers(&input.name) {
                    if let Some(e) = self.parts[r].refusal(input) {
                        return Err(e);
                    }
                }
                Ok(())
            }
            InputKind::Event | InputKind::Value => {
                let (p, address) = self.address(input)?;
                if let Some(w) = self.parts[p].wire_feeding(&address) {
                    return Err(refuse(
                        N011,
                        format!("`{}` is fed by the wire `{w}`, not the log", input.name),
                    ));
                }
                let mut forwarded = input.clone();
                forwarded.name = address;
                match self.parts[p].refusal(&forwarded) {
                    Some(e) => Err(RunError {
                        message: format!("part `{}`: {}", self.names[p], e.message),
                        ..e
                    }),
                    None => Ok(()),
                }
            }
        }
    }

    /// What refuses an input under any build a rebuild in place can put in force, which keeps the parts, the wires'
    /// ends, the param wires, the sliders and the pacing (`Plan::changed_by`): a frame in a run not paced by the
    /// display, a rebuild (N011); no such part (N009); an address a wire names, no such slider, a slider a param
    /// wire feeds (N011).
    fn standing_refusal(&self, input: &Input) -> Result<(), RunError> {
        match input.kind {
            InputKind::Frame if self.pacing == Pacing::Display => Ok(()),
            InputKind::Frame => Err(refuse(
                N011,
                format!(
                    "frames are a display run's inputs; this run's pacing is `{}`",
                    self.pacing.as_str()
                ),
            )),
            InputKind::Target => Ok(()),
            InputKind::Rebuild => Err(refuse(
                N011,
                "a rebuild goes in with its composed record: `rebuild_at` or `rebuild_now`",
            )),
            InputKind::Param => {
                if !self.plan.composed.params.iter().any(|p| p.name == input.name) {
                    let sliders: Vec<&str> = self.plan.composed.params.iter().map(|p| p.name.as_str()).collect();
                    return Err(refuse(
                        N011,
                        format!("no slider `{}` (the sliders: {})", input.name, sliders.join(", ")),
                    ));
                }
                if self.plan.params.iter().any(|p| p.slider == input.name) {
                    return Err(refuse(
                        N011,
                        format!("the slider `{}` is fed by a param wire, not the log", input.name),
                    ));
                }
                Ok(())
            }
            InputKind::Event | InputKind::Value => {
                let (p, address) = self.address(input)?;
                // The wire's own address; whether a wire feeds the address's port (a union's other case) depends on
                // the part's build, so it is judged against the build in force (`Run::wire_feeding`).
                match self.plan.wires.iter().find(|w| w.to == p && w.address == address) {
                    Some(w) => Err(refuse(
                        N011,
                        format!("`{}` is fed by the wire `{}`, not the log", input.name, w.text),
                    )),
                    None => Ok(()),
                }
            }
        }
    }
}
