//! The composed run's log: an outside input addressed `<part>.<input>` or `<slider>` (`[wb.log]`),
//! checked against the wires and then by the part's own run, and forwarded to it.

use super::WorkbenchRun;
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::ports::PortKind;
use crate::run::{Pacing, Run, RunError, refuse};
use crate::seconds::Seconds;

/// The input of `run` an address names, as its port's name.
fn port_of(run: &Run, address: &str) -> Option<String> {
    if let Some((port, _)) = address.split_once('.') {
        return Some(port.to_string());
    }
    run.ports().iter().find_map(|p| {
        let is = p.name == address
            || matches!(&p.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.iter().any(|c| c == address));
        is.then(|| p.name.clone())
    })
}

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

    /// Logs an input a replay takes from the record, judged when it was first logged: no check against the build in
    /// force, which may not be the one it read under (see `finish` in replay.rs).
    pub(super) fn log_judged(&mut self, input: Input) {
        self.log_push(input.clone());
        self.forward(&input);
    }

    /// Puts an event addressed `<part>.<input>` back in the part's wait at T, as the state a rebuild derived anew should
    /// hold: nothing is logged and T does not move (see `Run::restore_event`). Refused when the address is no part's
    /// event input, or a wire feeds it.
    pub fn restore_event(&mut self, address: &str, value: wb_base::Value) -> Result<(), RunError> {
        let probe = Input::event(self.t, address, value.clone());
        let (p, port) = self.address(&probe)?;
        if self.plan.wires.iter().any(|w| w.to == p && w.address == port) {
            return Err(refuse(N011, format!("`{address}` is fed by a wire, not the log")));
        }
        self.parts[p].restore_event(&port, value)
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
                if let Some(plan) = input.value.as_str().and_then(|text| self.plan_of(&input.name, text)) {
                    let at = self.switches.partition_point(|(t, _)| *t <= input.t);
                    self.switches.insert(at, (input.t, plan));
                }
            }
            InputKind::Event | InputKind::Value => {
                if let Ok((p, address)) = self.address(input) {
                    let mut forwarded = input.clone();
                    forwarded.name = address;
                    self.parts[p].log_forwarded(forwarded);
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
        match input.kind {
            InputKind::Frame if self.pacing == Pacing::Display => Ok(()),
            InputKind::Frame => Err(refuse(
                N011,
                format!(
                    "frames are a display run's inputs; this run's pacing is `{}`",
                    self.pacing.as_str()
                ),
            )),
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
                for r in self.readers(&input.name) {
                    if let Some(e) = self.parts[r].refusal(input) {
                        return Err(e);
                    }
                }
                Ok(())
            }
            InputKind::Event | InputKind::Value => {
                let (p, address) = self.address(input)?;
                // A port per declared name (`<port>.<name>`) has a queue per name: only the wired
                // address is refused. A union port's cases share one queue, so any case is.
                let per_name = address.contains('.');
                let port = port_of(&self.parts[p], &address);
                if let Some(w) = self.plan.wires.iter().find(|w| {
                    w.to == p
                        && (w.address == address
                            || !per_name && port.is_some() && port_of(&self.parts[p], &w.address) == port)
                }) {
                    return Err(refuse(
                        N011,
                        format!("`{}` is fed by the wire `{}`, not the log", input.name, w.text),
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
}
