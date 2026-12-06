//! An instant of the composed run and what crosses the wires: deliveries held for their consumer,
//! handed over when it runs (an overflow policy keeps what one step takes), and each part's new
//! records and changed outputs sent after it steps.

use super::record::InstantHash;
use super::{Delivery, Overflow, WorkbenchRun, carry};
use crate::codes::N012;
use crate::log::{Input, InputKind};
use crate::run::{Clock, Note};
use crate::seconds::Seconds;
use wb_base::Value;

impl<'a> WorkbenchRun<'a> {
    pub(super) fn instant(&mut self, t: Seconds) {
        let mut stepped = Vec::new();
        let mut after: Vec<(usize, Delivery)> = Vec::new();
        for k in 0..self.order.len() {
            let i = self.order[k];
            self.flush(i, t);
            let before = self.parts[i].hashes().len();
            if let Err(e) = self.parts[i].run_until(t)
                && self.stops[i].is_none()
            {
                self.stops[i] = Some(e);
            }
            if let Some(h) = self.parts[i].hashes().get(before) {
                stepped.push((self.names[i].clone(), h.hash));
                self.send(i, t, &mut after);
            }
            if self.parts[i].stopped().is_some() {
                // Records sent to a stopped part are dropped (kit/run).
                self.pending[i].clear();
            }
        }
        // What crosses after the instant: a millisecond later, or a clocked part's next instant.
        let mut later = t.plus(Seconds::MILLI).unwrap_or(t);
        for run in &self.parts {
            if run.clock() != Clock::Demand
                && let Some(n) = run.next_instant()
                && n > t
            {
                later = later.min(n);
            }
        }
        for (to, mut d) in after {
            d.input.t = later;
            self.deliver(to, d);
        }
        if !stepped.is_empty() {
            self.hashes.push(InstantHash { t, parts: stepped });
        }
        self.last_instant = Some(t);
        self.t = self.t.max(t);
    }

    /// Queues `d` for part `to`; a value wire's newer value at the same stamp replaces its older one.
    fn deliver(&mut self, to: usize, d: Delivery) {
        let q = &mut self.pending[to];
        if let Some(w) = d.wire
            && !self.wires[w].event
            && let Some(old) = q.iter_mut().find(|x| x.wire == Some(w) && x.input.t == d.input.t)
        {
            *old = d;
            return;
        }
        if d.wire.is_none()
            && d.input.kind == InputKind::Param
            && let Some(old) = q
                .iter_mut()
                .find(|x| x.wire.is_none() && x.input.name == d.input.name && x.input.t == d.input.t)
        {
            *old = d;
            return;
        }
        q.push(d);
    }

    /// Hands part `i` what waits for it at `t`, when it runs now: a demand part always, a clocked
    /// part when it is due. A wire's overflow policy keeps what one step takes.
    fn flush(&mut self, i: usize, t: Seconds) {
        let run = &self.parts[i];
        let due = run.clock() == Clock::Demand || run.next_instant().is_some_and(|n| n <= t);
        if !due || self.pending[i].is_empty() {
            return;
        }
        let (now, keep): (Vec<Delivery>, Vec<Delivery>) = std::mem::take(&mut self.pending[i])
            .into_iter()
            .partition(|d| d.input.t <= t);
        self.pending[i] = keep;
        let mut drop = vec![false; now.len()];
        for (w, wire) in self.wires.iter().enumerate() {
            let Some(policy) = wire.overflow.filter(|_| wire.to == i) else {
                continue;
            };
            let mine: Vec<usize> = (0..now.len()).filter(|&k| now[k].wire == Some(w)).collect();
            let queued = self.parts[i].queued(&wire.address);
            let over = (queued + mine.len()).saturating_sub(wire.cap);
            if over == 0 {
                continue;
            }
            match policy {
                Overflow::KeepFirst => {
                    for &k in mine.iter().rev().take(over) {
                        drop[k] = true;
                    }
                }
                Overflow::KeepLast => {
                    let from_queue = over.min(queued);
                    self.parts[i].drop_queued(&wire.address, from_queue);
                    for &k in mine.iter().take(over - from_queue) {
                        drop[k] = true;
                    }
                }
            }
            self.overflowed[w] += over as u64;
        }
        for (d, dropped) in now.into_iter().zip(drop) {
            if dropped {
                continue;
            }
            let t_in = d.input.t;
            if let Err(e) = self.parts[i].input(d.input) {
                let wire = d
                    .wire
                    .map_or_else(|| "a param wire".to_string(), |w| format!("`{}`", self.wires[w].text));
                self.notes.push(Note {
                    code: e.code,
                    t: t_in,
                    message: format!(
                        "{wire}: part `{}` refused what it carried: {}",
                        self.names[i], e.message
                    ),
                    param: None,
                });
            }
        }
    }

    /// After part `i` stepped at `t`: its new event records and changed value outputs onto its wires,
    /// and its changed outputs into the sliders its param wires feed.
    fn send(&mut self, i: usize, t: Seconds, after: &mut Vec<(usize, Delivery)>) {
        let seen = self.emitted_seen[i];
        let fresh: Vec<(String, bench_rt::Val)> = self.parts[i].emitted()[seen..]
            .iter()
            .map(|e| (e.port.clone(), e.record.clone()))
            .collect();
        self.emitted_seen[i] = self.parts[i].emitted().len();
        for w in 0..self.wires.len() {
            if self.wires[w].from != i {
                continue;
            }
            if self.wires[w].event {
                let wire = &self.wires[w];
                let mine: Vec<&bench_rt::Val> = fresh.iter().filter(|(p, _)| *p == wire.port).map(|(_, r)| r).collect();
                let Some(item) = wire.item else {
                    // The check proved the wire's ends, so this is a plan that does not match the run.
                    if !mine.is_empty() {
                        self.notes.push(Note {
                            code: N012,
                            t,
                            message: format!(
                                "`{}`: the producer's output `{}` has no event record type, so {} sent record(s) were not carried",
                                wire.text,
                                wire.port,
                                mine.len()
                            ),
                            param: None,
                        });
                    }
                    continue;
                };
                for record in mine {
                    let j = match bench_eval::json::val_to_json(self.ck, item, record) {
                        Ok(j) => j,
                        Err(why) => {
                            self.notes.push(Note {
                                code: N012,
                                t,
                                message: format!(
                                    "`{}`: a record the producer sent has no JSON form, so it was not carried: {why}",
                                    wire.text
                                ),
                                param: None,
                            });
                            continue;
                        }
                    };
                    let value = carry::carry(&j, &wire.renames, &wire.conversions, &wire.sets);
                    let d = Delivery {
                        input: Input::event(t, &wire.address, value),
                        wire: Some(w),
                    };
                    if wire.delay {
                        after.push((wire.to, d));
                    } else {
                        self.pending[wire.to].push(d);
                    }
                }
            } else if self.wires[w].delay {
                if let Some(d) = self.changed_value(w, t) {
                    after.push((self.wires[w].to, d));
                }
            } else {
                self.send_value(w, t);
            }
        }
        for k in 0..self.params.len() {
            if self.params[k].from != i {
                continue;
            }
            let Some(x) = self.parts[i].output_json(&self.params[k].port).and_then(|v| v.as_f64()) else {
                continue;
            };
            if self.param_sent[k] == Some(x) {
                continue;
            }
            self.param_sent[k] = Some(x);
            for &r in &self.params[k].readers {
                after.push((
                    r,
                    Delivery {
                        input: Input::param(t, &self.params[k].slider, Value::Number(x)),
                        wire: None,
                    },
                ));
            }
        }
    }

    /// The value wire `w`'s producer output, carried, when it differs from what the wire last sent.
    fn changed_value(&mut self, w: usize, t: Seconds) -> Option<Delivery> {
        let wire = &self.wires[w];
        let v = self.parts[wire.from].output_json(&wire.port)?;
        let value = carry::carry(&v, &wire.renames, &wire.conversions, &wire.sets);
        if self.last_sent[w].as_ref() == Some(&value) {
            return None;
        }
        self.last_sent[w] = Some(value.clone());
        Some(Delivery {
            input: Input::value(t, &wire.address, value),
            wire: Some(w),
        })
    }

    pub(super) fn send_value(&mut self, w: usize, t: Seconds) {
        if let Some(d) = self.changed_value(w, t) {
            let to = self.wires[w].to;
            self.deliver(to, d);
        }
    }
}

#[cfg(test)]
mod tests;
