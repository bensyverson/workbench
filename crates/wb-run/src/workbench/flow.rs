//! An instant of the composed run and what crosses the wires: deliveries held for their consumer,
//! handed over when it runs (an overflow policy keeps what one step takes), and each part's new
//! records and changed outputs sent after it steps.

use super::record::InstantHash;
use super::{Delivery, Overflow, WorkbenchRun, cap_of, carry};
use crate::codes::N012;
use crate::log::{Input, InputKind};
use crate::run::{Clock, Note};
use crate::seconds::Seconds;
use wb_base::Value;

impl<'a> WorkbenchRun<'a> {
    pub(super) fn instant(&mut self, t: Seconds) {
        let mut stepped = Vec::new();
        let mut steps = Vec::new();
        let mut after: Vec<(usize, Delivery)> = Vec::new();
        let mut rebuilt = false;
        let recarried = self.switch_plans(t);
        let order = self.plan.order.clone();
        for i in order {
            self.flush(i, t);
            let before = self.parts[i].hashes().len();
            let built = self.parts[i].rebuild_inits().len();
            if let Err(e) = self.parts[i].run_until(t)
                && self.stops[i].is_none()
            {
                self.stops[i] = Some(e);
            }
            for n in self.parts[i].take_forwarded_drops() {
                self.notes.push(Note {
                    message: format!("part `{}`: {}", self.names[i], n.message),
                    ..n
                });
            }
            if self.parts[i].stopped().is_none() {
                // A rebuild restarts a part that trapped.
                self.stops[i] = None;
            }
            rebuilt |= self.parts[i].rebuild_inits().len() > built;
            if let Some(h) = self.parts[i].hashes().get(before) {
                stepped.push((self.names[i].clone(), h.hash));
                steps.push(before);
                self.send(i, t, &mut after);
            } else if self.crosses_rebuilds
                && self.parts[i].stopped().is_none()
                && (self.parts[i].rebuild_inits().len() > built || recarried.contains(&i))
            {
                // a rebuilt part's outputs, or those a wire now carries otherwise, cross with no step to send them
                self.send(i, t, &mut after);
            }
            if self.parts[i].stopped().is_some() {
                // Records sent to a stopped part are dropped (the retired JS run module).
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
            self.hash_steps.push(steps);
        }
        self.last_instant = Some(t);
        self.t = self.t.max(t);
        if rebuilt {
            self.put_back(t);
        }
        self.checkpoint_at(t);
    }

    /// Queues `d` for part `to`; a value wire's newer value at the same stamp replaces its older one.
    fn deliver(&mut self, to: usize, d: Delivery) {
        let plan = self.plan.clone();
        let q = &mut self.pending[to];
        if let Some(w) = d.wire
            && !plan.wires[w].event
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
        let plan = self.plan.clone();
        for (w, wire) in plan.wires.iter().enumerate() {
            let Some(policy) = wire.overflow.filter(|_| wire.to == i) else {
                continue;
            };
            let mine: Vec<usize> = (0..now.len()).filter(|&k| now[k].wire == Some(w)).collect();
            let queued = self.parts[i].queued(&wire.address);
            let over = (queued + mine.len()).saturating_sub(cap_of(&self.parts[i], &wire.address));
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
            // The part logs what it takes at the instant it takes it, not at the delivery's stamp:
            // a record the producer sent at an instant a composed checkpoint stands at, handed over
            // only at a later instant, would otherwise sit in the part's log at or before the
            // checkpoint, and a rewind would replay it into the part while the checkpoint still
            // holds it as waiting, delivering it twice.
            let mut d = d;
            d.input.t = t;
            // A part whose rebuild lands at this instant reads it under the new build, not the one in force.
            if self.crosses_rebuilds && self.parts[i].rebuild_due(t) {
                self.parts[i].log_delivered(d.input);
                continue;
            }
            if let Err(e) = self.parts[i].input(d.input) {
                let wire = d
                    .wire
                    .map_or_else(|| "a param wire".to_string(), |w| format!("`{}`", plan.wires[w].text));
                self.notes.push(Note {
                    code: e.code,
                    t,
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
        let plan = self.plan.clone();
        for (w, wire) in plan.wires.iter().enumerate() {
            if wire.from != i {
                continue;
            }
            if wire.event {
                let mine: Vec<&bench_rt::Val> = fresh.iter().filter(|(p, _)| *p == wire.port).map(|(_, r)| r).collect();
                // The check proved the wire's ends: its port is an event output of the producer, so
                // it has a record type (a port that is none has emitted nothing).
                let Some(item) = self.item_of(wire.from, &wire.port) else {
                    continue;
                };
                for record in mine {
                    let j = match bench_eval::json::val_to_json(self.parts[i].checked(), item, record) {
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
            } else if wire.delay {
                if let Some(d) = self.changed_value(w, t) {
                    after.push((wire.to, d));
                }
            } else {
                self.send_value(w, t);
            }
        }
        for k in 0..plan.params.len() {
            if plan.params[k].from != i {
                continue;
            }
            let Some(x) = self.parts[i].output_json(&plan.params[k].port).and_then(|v| v.as_f64()) else {
                continue;
            };
            if self.param_sent[k] == Some(x) {
                continue;
            }
            self.param_sent[k] = Some(x);
            for &r in &plan.params[k].readers {
                after.push((
                    r,
                    Delivery {
                        input: Input::param(t, &plan.params[k].slider, Value::Number(x)),
                        wire: None,
                    },
                ));
            }
        }
    }

    /// The value wire `w`'s producer output, carried, when it differs from what the wire last sent.
    fn changed_value(&mut self, w: usize, t: Seconds) -> Option<Delivery> {
        let plan = self.plan.clone();
        let wire = &plan.wires[w];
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
            let to = self.plan.wires[w].to;
            self.deliver(to, d);
        }
    }
}

#[cfg(test)]
mod tests;
