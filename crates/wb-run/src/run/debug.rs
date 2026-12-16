//! A hook of the build in force as a call a debugger can step: the hook lowered for the IR interpreter, and the arguments
//! the run would give it now. Whatever engine the run plays its hooks on, the IR interpreter is the reference every
//! other engine is held to, so stepping it explains the run's own. Nothing here runs the hook or changes the run.

use super::*;
use bench_rt::Val;

/// One of a language's hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookName {
    Clock,
    Init,
    Step,
    Text,
}

impl HookName {
    /// The hook's name as the language block writes it (and as the IR entry is named).
    pub fn word(self) -> &'static str {
        match self {
            HookName::Clock => "clock",
            HookName::Init => "init",
            HookName::Step => "step",
            HookName::Text => "text",
        }
    }
}

/// A hook ready to be run on the IR interpreter.
pub struct HookCall {
    /// The hook lowered with the build's own constants and params.
    pub ir: bench_ir::Program,
    /// The entry to call (`HookName::word`).
    pub entry: &'static str,
    /// The arguments: for `step` the state in force, the Program value and the ports of the run's next instant.
    pub args: Vec<Val>,
    /// The budget the run gives a hook call.
    pub budget: bench_rt::Budget,
}

impl<'a> Run<'a> {
    /// The hooks the Program's language has, in the order a run calls them.
    pub fn hooks(&self) -> Vec<HookName> {
        let l = &self.cur.lang;
        [
            (HookName::Clock, l.has_clock),
            (HookName::Init, l.has_init),
            (HookName::Step, l.step.is_some()),
            (HookName::Text, l.has_text),
        ]
        .into_iter()
        .filter_map(|(h, has)| has.then_some(h))
        .collect()
    }

    /// `hook` of the build in force, lowered, with the arguments of a call made now from the state in force: `step` gets
    /// the ports the run's own next instant would pass (`next_ports`), so it makes the state that instant makes. An error
    /// says why there is none: a form the lowering does not lower, a state the run lost, or no stepping instant next.
    pub fn hook_call(&self, hook: HookName) -> Result<HookCall, String> {
        let names = self.hooks();
        if !names.contains(&hook) {
            return Err(format!("the Program's language has no `{}`", hook.word()));
        }
        let ck = &self.cur.ck;
        let words: Vec<&str> = names.iter().map(|h| h.word()).collect();
        let ir = self
            .cur
            .program
            .with(|build| bench_ir::lower_program_with(ck, &self.name, &words, build))
            .map_err(|e| e.to_string())?;
        if let Some(f) = bench_ir::verify(&ir).first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let built = bench_ir::interp::Interp::new(&ir)
            .map_err(|e| format!("{e:?}"))?
            .program_value()
            .ok_or("the lowered program holds no Program value")?;
        let p = if self.cur.applied.is_empty() {
            built
        } else {
            self.builder()
        };
        let state = || {
            self.cur
                .engine
                .state()
                .ok_or_else(|| "the run holds no state: a step that trapped lost it".to_string())
        };
        let args = match hook {
            HookName::Clock | HookName::Init => vec![p],
            HookName::Text => vec![state()?, p],
            HookName::Step => {
                let mut a = vec![state()?, p];
                a.extend(self.next_ports()?);
                a
            }
        };
        Ok(HookCall {
            ir,
            entry: hook.word(),
            args,
            budget: self.budget,
        })
    }

    /// The ports the run's next instant would pass `step`, built on copies of the queues and value inputs so the run is
    /// not touched: the next stamp on its clock (`T` and `dt` from it), the next `Rng` record, the records ready then and
    /// the value inputs the logged inputs due by then set. A param input due by then is not applied (it would rebuild),
    /// so the call reads the params as lowered now. An error when no instant is due, a rebuild lands first, or a port has
    /// no value at that instant.
    fn next_ports(&self) -> Result<Vec<Val>, String> {
        let t = self
            .next_instant()
            .ok_or("no instant is due, so there are no ports to step with")?;
        if self
            .pending
            .iter()
            .any(|&i| self.log[i].input.kind == crate::log::InputKind::Rebuild && self.log[i].input.t <= t)
        {
            return Err("a rebuild lands before the next instant, so its ports are not known yet".into());
        }
        let (mut queues, mut values) = (self.queues.clone(), self.values.clone());
        let mut dropped = self.dropped.clone();
        for &i in self.pending.iter().take_while(|&&i| self.log[i].input.t <= t) {
            let input = &self.log[i].input;
            if matches!(input.kind, crate::log::InputKind::Event | crate::log::InputKind::Value) {
                // One that no longer reads is dropped by the run too.
                let _ = self.apply_io(input, &mut queues, &mut values);
            }
        }
        // A demand Program steps only when woken; a param input due by `t` counts as waking it (it is not applied here).
        if self.cur.clock == Clock::Demand {
            let at_zero = self.zero && self.last_instant.is_none() && t == Seconds::ZERO;
            let param_due = self
                .pending
                .iter()
                .take_while(|&&i| self.log[i].input.t <= t)
                .any(|&i| self.log[i].input.kind == crate::log::InputKind::Param);
            if !(at_zero || self.woken(t, self.params_changed || param_due, &queues, &values)) {
                return Err("the run makes no step at its next instant: nothing wakes the demand Program".into());
            }
        }
        let dt = self.stepped_at.map_or(0.0, |last| t.as_f64() - last.as_f64());
        self.ports_at(t, dt, &mut queues, &values, &mut dropped)
            .map_err(|e| e.message)
    }
}
