//! The composed run's log: an outside input addressed `<part>.<input>` or `<slider>` (`[wb.log]`),
//! checked against the wires and then by the part's own run, and forwarded to it.

use super::WorkbenchRun;
use crate::codes::*;
use crate::log::{Input, InputKind};
use crate::ports::PortKind;
use crate::run::{Run, RunError, refuse};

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
    /// (`<part>.<input>.<name>` for a port per declared name, `<part>.<case>` for a union's case), or
    /// a slider by its `let`. Refused, nothing logged: a stamp at or before the last instant run
    /// (N021); no such part (N009); an input a wire feeds, a slider a wire feeds, no such slider, a
    /// frame or a rebuild (N011); and whatever the part's own run refuses it for (N011, N012, N008).
    pub fn input(&mut self, input: Input) -> Result<(), RunError> {
        self.refusal_of(&input)?;
        match input.kind {
            InputKind::Param => {
                for r in self.readers(&input.name) {
                    self.parts[r].input(input.clone())?;
                }
            }
            _ => {
                let (p, address) = self.address(&input)?;
                let mut forwarded = input.clone();
                forwarded.name = address;
                self.parts[p].input(forwarded)?;
            }
        }
        self.log.push(input);
        Ok(())
    }

    fn readers(&self, slider: &str) -> Vec<usize> {
        self.composed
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
            InputKind::Frame | InputKind::Rebuild => Err(refuse(
                N011,
                format!(
                    "a workbench run takes no {} input (not built: frames and rebuilds of a composition)",
                    input.kind.as_str()
                ),
            )),
            InputKind::Param => {
                if !self.composed.params.iter().any(|p| p.name == input.name) {
                    let sliders: Vec<&str> = self.composed.params.iter().map(|p| p.name.as_str()).collect();
                    return Err(refuse(
                        N011,
                        format!("no slider `{}` (the sliders: {})", input.name, sliders.join(", ")),
                    ));
                }
                if self.params.iter().any(|p| p.slider == input.name) {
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
                if let Some(w) = self.wires.iter().find(|w| {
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
