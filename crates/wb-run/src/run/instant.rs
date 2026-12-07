//! The instants: which is due next, applying the inputs stamped by it and stepping the Program.

use super::*;
use crate::log::*;
use crate::ports::*;
use crate::seconds::Seconds;
use bench_eval::val_eq;
use bench_rt::Val;

impl<'a> Run<'a> {
    /// The stamp of the first input waiting whose kind `is` takes.
    pub(super) fn next_pending(&self, is: impl Fn(InputKind) -> bool) -> Option<Seconds> {
        let first = self.pending.iter().map(|&i| &self.log[i].input).find(|i| is(i.kind));
        first.map(|i| i.t)
    }

    /// Whether a rebuild input is logged and not yet applied (it restarts a run that stopped).
    pub fn rebuild_waits(&self) -> bool {
        self.pending
            .iter()
            .any(|&i| self.log[i].input.kind == InputKind::Rebuild)
    }

    /// The next instant of a tick or audio clock's own grid: its origin plus the tick-th period.
    pub fn grid_at(&self) -> Option<Seconds> {
        self.cur.clock.period()?.times(self.tick)?.plus(self.origin)
    }

    /// The next instant the Program is due at, not run; `None` when none is: a stopped run, a
    /// language with no `step`, or a demand clock with nothing waiting.
    pub fn next_instant(&self) -> Option<Seconds> {
        // A rebuild lands at its own stamp on any clock, between the instants the clock makes; it
        // restarts a run that stopped.
        let rebuild = self
            .pending
            .iter()
            .map(|&i| &self.log[i].input)
            .find(|i| i.kind == InputKind::Rebuild);
        let rebuild = rebuild.map(|i| i.t);
        let own = if self.stopped.is_some() || self.cur.lang.step.is_none() {
            None
        } else {
            match self.cur.clock {
                Clock::Tick(_) | Clock::Audio { .. } => self.grid_at(),
                Clock::Frame if self.pacing == Pacing::Display => match self.tick {
                    0 => Some(Seconds::ZERO),
                    _ => self.next_pending(|k| k == InputKind::Frame),
                },
                Clock::Frame => nominal_frame().times(self.tick),
                Clock::Demand if self.zero && self.last_instant.is_none() => Some(Seconds::ZERO),
                Clock::Demand => {
                    let input = self.next_pending(|k| k != InputKind::Frame);
                    match (input, self.carry_at) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    }
                }
            }
        };
        match (own, rebuild) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Runs the next instant, however far ahead: its stamp, or `None` when no instant is due. An
    /// input the later history holds makes an instant on a demand clock, as it did before.
    pub fn step(&mut self) -> Result<Option<Seconds>, RunError> {
        let held = match self.cur.clock {
            Clock::Demand if self.stopped.is_none() && self.cur.lang.step.is_some() => self.later.first(),
            Clock::Frame if self.pacing == Pacing::Display => self
                .later
                .first_of(|k| matches!(k, InputKind::Frame | InputKind::Rebuild)),
            _ => self.later.first_of(|k| k == InputKind::Rebuild),
        };
        let next = match (self.next_instant(), held) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let Some(t) = next else {
            return Ok(None);
        };
        let from = self.t;
        self.release(t);
        let ran = self.instant(t);
        self.moved(from);
        ran?;
        Ok(Some(t))
    }

    /// Runs every instant at or before `t`, and stands at `t`. However a run is chunked into
    /// calls, it runs the same instants with the same inputs.
    pub fn run_until(&mut self, t: Seconds) -> Result<(), RunError> {
        let from = self.t;
        self.release(t);
        self.log_frames_to(t);
        let ran = self.run_instants(t);
        if ran.is_ok() {
            self.t = self.t.max(t);
        }
        self.moved(from);
        ran
    }

    pub(super) fn run_instants(&mut self, t: Seconds) -> Result<(), RunError> {
        while let Some(next) = self.next_instant()
            && next <= t
        {
            self.instant(next)?;
        }
        Ok(())
    }

    pub(super) fn instant(&mut self, t: Seconds) -> Result<(), RunError> {
        // A workbench part's instant at 0 steps a demand Program once (`zero`).
        let at_zero = self.zero && self.last_instant.is_none() && t == Seconds::ZERO;
        // The inputs stamped by `t` apply first, in stamp order, then log order.
        let due = self.pending.partition_point(|&i| self.log[i].input.t <= t);
        let applied: Vec<usize> = self.pending.drain(..due).collect();
        for &i in &applied {
            self.apply(i, t);
        }
        self.t = self.t.max(t);
        self.last_instant = Some(t);
        // An instant of the clock's own grid steps; a rebuild's, between two of them, does not.
        let on_grid = match self.cur.clock {
            Clock::Tick(_) | Clock::Audio { .. } => self.grid_at() == Some(t),
            Clock::Frame if self.pacing == Pacing::Display => {
                (self.tick == 0 && t == Seconds::ZERO)
                    || applied.iter().any(|&i| self.log[i].input.kind == InputKind::Frame)
            }
            Clock::Frame => nominal_frame().times(self.tick) == Some(t),
            Clock::Demand => false,
        };
        if on_grid {
            self.tick += 1;
        }
        if self.carry_at.is_some_and(|c| c <= t) {
            self.carry_at = None;
        }
        if self.stopped.is_none()
            && self.cur.lang.step.is_some()
            && (on_grid || (self.cur.clock == Clock::Demand && (at_zero || self.woken(t))))
        {
            self.run_step(t, applied)?;
        }
        self.checkpoint_at(t);
        Ok(())
    }

    /// A demand Program steps when a record is ready for it, a value input changed since its last
    /// step, or a param changed (`[lang.clock]`'s `.demand`).
    pub(super) fn woken(&self, t: Seconds) -> bool {
        self.params_changed
            || self.queues.iter().any(|q| q.front().is_some_and(|(s, _)| *s <= t))
            || self.values.iter().zip(&self.read).any(|(now, then)| match (now, then) {
                (Some(a), Some(b)) => !val_eq(a, b),
                (a, b) => a.is_some() != b.is_some(),
            })
    }

    pub(super) fn run_step(&mut self, t: Seconds, applied: Vec<usize>) -> Result<(), RunError> {
        let dt = match self.hashes.last() {
            Some(prev) => t.as_f64() - prev.t.as_f64(),
            None => 0.0,
        };
        let mut args = Vec::new();
        for (i, port) in self.cur.lang.ports.iter().enumerate() {
            let arg = match &port.kind {
                PortKind::EventIn { max, case_max, .. } => {
                    let ready = self.queues[i]
                        .iter()
                        .take_while(|(s, _)| *s <= t)
                        .map(|(_, v)| if let Val::Case(r) = v { r.index as usize } else { 0 });
                    let take = crate::ports::deliverable(ready, *max, case_max);
                    Val::list(self.queues[i].drain(..take).map(|(_, v)| v).collect())
                }
                PortKind::EventLast { last } => {
                    let ready = self.queues[i].iter().take_while(|(s, _)| *s <= t).count();
                    let drop = ready.saturating_sub(*last);
                    self.queues[i].drain(..drop);
                    self.dropped[i] += drop as u64;
                    Val::list(self.queues[i].drain(..ready - drop).map(|(_, v)| v).collect())
                }
                PortKind::EventOut { .. } => Val::list(Vec::new()),
                PortKind::EventEach { names, limit, last } => {
                    // Each declared name takes its own ready records, by its own limit.
                    let mut m: wb_base::OrderedMap<bench_rt::Key, Val> = wb_base::OrderedMap::new();
                    for n in names {
                        let mut mine: Vec<Val> = Vec::new();
                        let mut rest = std::collections::VecDeque::new();
                        let is_mine = |v: &Val| matches!(v, Val::Tuple(p) if matches!(p.first(), Some(Val::Str(s)) if s.as_str() == n));
                        for (s, v) in self.queues[i].drain(..) {
                            if s <= t && is_mine(&v) && (*last || mine.len() < *limit) {
                                if let Val::Tuple(p) = &v {
                                    mine.push(p[1].clone());
                                }
                            } else {
                                rest.push_back((s, v));
                            }
                        }
                        self.queues[i] = rest;
                        if *last && mine.len() > *limit {
                            let drop = mine.len() - *limit;
                            self.dropped[i] += drop as u64;
                            mine.drain(..drop);
                        }
                        m.insert(bench_rt::Key(Val::Str(std::rc::Rc::new(n.clone()))), Val::list(mine));
                    }
                    Val::Map(std::rc::Rc::new(m))
                }
                PortKind::ValueEach { names, optional } => {
                    let held = match &self.values[i] {
                        Some(Val::Map(m)) => Some(m.clone()),
                        _ => None,
                    };
                    let mut m: wb_base::OrderedMap<bench_rt::Key, Val> = wb_base::OrderedMap::new();
                    for n in names {
                        let key = bench_rt::Key(Val::Str(std::rc::Rc::new(n.clone())));
                        match held.as_ref().and_then(|h| h.get(&key)) {
                            Some(v) => {
                                m.insert(key, v.clone());
                            }
                            None if *optional => {
                                m.insert(key, Val::None);
                            }
                            None => {
                                let e = RunError {
                                    code: N023,
                                    message: format!(
                                        "the value input `{}.{n}` has no value at {}",
                                        port.name,
                                        t.text()
                                    ),
                                    t: Some(t),
                                };
                                self.stopped = Some(e.clone());
                                return Err(e);
                            }
                        }
                    }
                    Val::Map(std::rc::Rc::new(m))
                }
                PortKind::Value { default } => match (self.values[i].clone(), default) {
                    (Some(v), _) => v,
                    // Evaluated now, so a default that reads a param reads it live (`[param.id]`).
                    (None, Some(d)) => match self.cur.program.with(|p| p.default_value(d.decl, d.expr)) {
                        Ok(v) => v,
                        Err(e) => {
                            let e = eval_error(e, Some(t), &format!("the default of the value input `{}`", port.name));
                            self.stopped = Some(e.clone());
                            return Err(e);
                        }
                    },
                    (None, None) => {
                        let e = RunError {
                            code: N023,
                            message: format!(
                                "the value input `{}` has no default and no value at {}",
                                port.name,
                                t.text()
                            ),
                            t: Some(t),
                        };
                        self.stopped = Some(e.clone());
                        return Err(e);
                    }
                },
                PortKind::Time => record_of(&self.cur.ck, port.ty, vec![Val::F64(t.as_f64()), Val::F64(dt)]),
                PortKind::Rng => record_of(&self.cur.ck, port.ty, vec![Val::Int(i64::from(self.rng))]),
                PortKind::Audio { channels } => self.silent_port(port.ty, *channels),
            };
            args.push(arg);
        }
        self.read = self.values.clone();
        self.params_changed = false;
        self.rebase_if_due();
        let params = self.live_params();
        let ran = self.cur.program.with(|p| self.cur.engine.step(p, args.clone()));
        let counts = self.cur.engine.counts();
        self.peak.steps = self.peak.steps.max(counts.steps);
        self.peak.depth = self.peak.depth.max(counts.depth);
        self.peak.cells = self.peak.cells.max(counts.cells);
        let outs = match ran {
            Ok(outs) => outs,
            Err(f) => {
                let mut e = fault_error(f, Some(t), "`step`");
                // A step that lost the state gives back the last good one; failing that, the
                // internal error is what the run reports.
                if let Err(lost) = self.recover(t) {
                    e = lost;
                }
                self.stopped = Some(e.clone());
                return Err(e);
            }
        };
        // The other `inout` parameters' final values, in order: each event output and the `Rng`
        // as they come among the ports.
        let mut inouts = outs.into_iter();
        let mut audio_out: Option<(String, Val)> = None;
        for port in &self.cur.lang.ports {
            match &port.kind {
                PortKind::EventOut { .. } => {
                    if let Some(Val::List(xs)) = inouts.next().as_ref() {
                        for x in xs.iter() {
                            self.emitted.push(Emitted {
                                t,
                                port: port.name.clone(),
                                record: x.clone(),
                            });
                        }
                    }
                }
                PortKind::Rng => {
                    if let Some(Val::Record(r)) = inouts.next().as_ref() {
                        self.rng = r.fields.first().map_or(self.rng, |v| v.as_int() as u32);
                    }
                }
                PortKind::Audio { .. } => audio_out = inouts.next().map(|v| (port.name.clone(), v)),
                _ => {}
            }
        }
        if let Some((name, v)) = audio_out {
            self.read_audio(t, &name, &v)?;
        }
        let h = match self.cur.engine.hash() {
            Ok(h) => h,
            Err(why) => {
                // A state that does not encode stops the run, as a trap does.
                let e = hash_error(why, Some(t));
                self.stopped = Some(e.clone());
                return Err(e);
            }
        };
        self.kept_step(args, params, h);
        self.hashes.push(StepHash {
            t,
            hash: h,
            inputs: applied,
        });
        // Records past a max wait for the next step (`[decide.event-overflow]`); on a demand clock
        // that step is a millisecond later, so none waits for an input that may never come.
        let waiting = self.cur.lang.ports.iter().enumerate().any(|(i, p)| {
            // A `max 0` port takes nothing, so a later step would not help it.
            (matches!(p.kind, PortKind::EventIn { max, .. } if max > 0)
                || matches!(p.kind, PortKind::EventEach { limit, last: false, .. } if limit > 0))
                && self.queues[i].front().is_some_and(|(s, _)| *s <= t)
        });
        if self.cur.clock == Clock::Demand && waiting {
            self.carry_at = t.plus(Seconds::MILLI);
        }
        Ok(())
    }
}
