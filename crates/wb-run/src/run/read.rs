//! What a run shows: its state, outputs, params, log, hashes and record.

use super::*;
use crate::log::*;
use crate::seconds::Seconds;
use bench_rt::Val;
use wb_base::Value;

impl<'a> Run<'a> {
    /// Where the run stands: the last `run_until` target or instant, whichever is later.
    pub fn t(&self) -> Seconds {
        self.t
    }

    /// The state now: `init`'s, then each step's, read from the engine that holds it.
    pub fn state(&self) -> Val {
        self.cur.engine.state().unwrap_or(Val::Unit)
    }

    /// The state as JSON (bench-rt's form).
    pub fn state_json(&self) -> Value {
        bench_eval::json::val_to_json(&self.cur.ck, self.cur.state_ty, &self.state()).unwrap_or(Value::Null)
    }

    /// The engine the build in force runs its hooks on, the one asked for, and why they differ.
    pub fn engine(&self) -> &crate::engine::EngineUse {
        &self.cur.engine_use
    }

    /// The most steps, depth and cells one `step` call used so far (each its own peak).
    pub fn peak(&self) -> bench_rt::Counts {
        self.peak
    }

    /// The `text` hook on the state now (`[lang.text]`); empty when the language has none.
    pub fn text(&mut self) -> Result<String, RunError> {
        if !self.cur.lang.has_text {
            return Ok(String::new());
        }
        let t = self.t;
        let v = self
            .cur
            .program
            .with(|p| self.cur.engine.text(p))
            .map_err(|f| fault_error(&self.cur.ck, f, Some(t), "`text`"))?;
        Ok(v.as_str().to_string())
    }

    /// The value outputs (`[port.out]`, `[port.out-path]`), by name, in field order.
    pub fn outputs(&self) -> Vec<(String, Val)> {
        let Val::Record(r) = &self.state() else {
            return Vec::new();
        };
        self.cur
            .lang
            .outputs
            .iter()
            .map(|o| (o.name.clone(), r.field(&self.cur.ck, o.index)))
            .collect()
    }

    /// One value output as JSON.
    pub fn output_json(&self, name: &str) -> Option<Value> {
        self.output_value(name).ok()
    }

    /// One value output as JSON, or why it has none: no such output, a state that is no record, or a value JSON cannot
    /// hold (nested deeper than its reader reads).
    pub fn output_value(&self, name: &str) -> Result<Value, String> {
        let o = self
            .cur
            .lang
            .outputs
            .iter()
            .find(|o| o.name == name)
            .ok_or_else(|| format!("no output `{name}`"))?;
        let Val::Record(r) = &self.state() else {
            return Err("the state is not a record".to_string());
        };
        bench_eval::json::val_to_json(&self.cur.ck, o.ty, &r.field(&self.cur.ck, o.index))
    }

    /// Every record the event outputs sent, with the instant that sent it, in order.
    pub fn emitted(&self) -> &[Emitted] {
        &self.emitted
    }

    /// A param's value now.
    pub fn param_value(&self, name: &str) -> Option<Val> {
        let p = self.cur.lang.params.iter().find(|p| p.name == name)?;
        self.cur.constant_value(p.decl)
    }

    /// The records a `last <n>` input dropped (`[port.last]`).
    pub fn dropped(&self, port: &str) -> u64 {
        self.cur
            .lang
            .ports
            .iter()
            .position(|p| p.name == port)
            .map_or(0, |i| self.dropped[i])
    }

    /// What stopped the run (a trap, N015), if anything did.
    pub fn stopped(&self) -> Option<&RunError> {
        self.stopped.as_ref()
    }

    /// The input log as data.
    pub fn log(&self) -> RunLog {
        RunLog {
            program: self.name.clone(),
            seed: self.seed,
            inputs: self.log.iter().map(|l| l.input.clone()).collect(),
        }
    }

    /// Puts the logged input at `at` in `phase` (the host that logged it knows whether it was a gesture's
    /// preview); false when the log has no such entry.
    pub fn set_phase(&mut self, at: usize, phase: crate::log::Phase) -> bool {
        let Some(l) = self.log.get_mut(at) else {
            return false;
        };
        l.input.phase = phase;
        true
    }

    /// Puts the last rebuild in the log in `phase`, whatever was logged after it (a frame); false when there is none.
    pub fn set_last_rebuild_phase(&mut self, phase: crate::log::Phase) -> bool {
        match self.last_rebuild_at() {
            Some(at) => self.set_phase(at, phase),
            None => false,
        }
    }

    /// The index of the last rebuild in the log, if there is one.
    fn last_rebuild_at(&self) -> Option<usize> {
        self.log
            .iter()
            .rposition(|l| l.input.kind == crate::log::InputKind::Rebuild)
    }

    /// The last rebuild the log holds, borrowed: a scan that reads only its phase must not clone the whole log.
    pub fn last_rebuild(&self) -> Option<&crate::log::Input> {
        self.last_rebuild_at().map(|at| &self.log[at].input)
    }

    /// The last event input named `name`, borrowed: as for [`last_rebuild`](Self::last_rebuild).
    pub fn last_event(&self, name: &str) -> Option<&crate::log::Input> {
        self.log
            .iter()
            .rev()
            .find(|l| l.input.kind == crate::log::InputKind::Event && l.input.name == name)
            .map(|l| &l.input)
    }

    /// How many inputs the log holds.
    pub fn log_len(&self) -> usize {
        self.log.len()
    }

    /// The logged inputs from index `at` on: a host that keeps a copy of the log takes only what is new.
    pub fn log_from(&self, at: usize) -> Vec<crate::log::Input> {
        self.log.iter().skip(at).map(|l| l.input.clone()).collect()
    }

    /// One entry per instant that stepped; its hash is there when the run kept one (`HashEvery`: every step, or a
    /// checkpoint's, a rebuild's and a stop's). A record has the last one too.
    pub fn hashes(&self) -> &[StepHash] {
        &self.hashes
    }

    /// The hash of `init`'s state.
    pub fn init_hash(&self) -> [u8; 32] {
        self.init_hash
    }

    /// The hash of the state each landed rebuild's `init` made, in order.
    pub fn rebuild_inits(&self) -> &[[u8; 32]] {
        &self.rebuild_inits
    }

    /// What a replay compares.
    pub fn record(&self) -> RunRecord {
        RunRecord {
            log: self.log(),
            pacing: self.pacing,
            catch_up: self.catch_up,
            init: self.init_hash,
            rebuild_inits: Some(self.rebuild_inits.clone()),
            params: Some(self.start_params.clone()),
            rebuild_params: (!self.rebuild_params.is_empty())
                .then(|| self.rebuild_params.iter().map(|(_, h)| *h).collect()),
            hash_every: self.hash_every,
            hashes: self.sealed_hashes(),
            t: self.t,
            stopped: self.stopped.as_ref().and_then(|e| e.t),
        }
    }
}
