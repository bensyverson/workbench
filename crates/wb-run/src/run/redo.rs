//! Restoring a state that a faulted step lost. An engine may move the state into `step` (the IR
//! interpreter does, so a step changes it in place; compiled code keeps it resident and changes it
//! in place too), and a trap then leaves it half changed or gone. The run keeps a base state and
//! every step since, with the ports and live params it was given and the hash it made, and steps
//! them again from the base: a run is a pure function of what it was given, so the hashes must
//! match, and a difference is an internal error.

use super::{Run, RunError, fault_error};
use crate::codes::N004;
use crate::seconds::Seconds;
use bench_check::{Checked, DeclRef};
use bench_rt::{ParamId, Val};

/// Steps kept before the state now becomes the base again: a base holds a count on the state, so
/// the step after it copies what it changes once; this bounds both that cost and the memory.
const SPAN: usize = 64;

/// The base state and the steps since it.
#[derive(Default)]
pub(super) struct Redo {
    base: Option<Val>,
    /// The base's hash, taken when the run does not hash every step (a run that does has the previous step's), to hold
    /// the state written back to it.
    base_hash: Option<[u8; 32]>,
    steps: Vec<Again>,
}

/// One step as it was run: its ports (the arguments after the state and the Program), the live
/// params it read, and the hash of the state it made.
struct Again {
    ports: Vec<Val>,
    params: Vec<(ParamId, Val)>,
    hash: Option<[u8; 32]>,
}

/// A top-level param's id (`[param.id]`): its `let`'s place in `const_order`.
pub(super) fn param_id(ck: &Checked, decl: DeclRef) -> Option<ParamId> {
    ck.const_order
        .iter()
        .position(|d| *d == decl)
        .map(|i| ParamId(i as u32))
}

impl<'a> Run<'a> {
    /// Takes the state now as the base: a start, a rebuild's `init`, a restored checkpoint, or
    /// every `SPAN` steps.
    pub(super) fn rebase(&mut self) {
        let sparse = self.hash_plan.is_none() && self.hash_every != super::HashEvery::Step;
        self.redo = Redo {
            base: self.cur.engine.state(),
            base_hash: sparse.then(|| self.cur.engine.hash().ok()).flatten(),
            steps: Vec::new(),
        };
    }

    /// Before a step: a fresh base once enough steps are kept.
    pub(super) fn rebase_if_due(&mut self) {
        if self.redo.steps.len() >= SPAN {
            self.rebase();
        }
    }

    /// The top-level params' live values, as bench-eval (the build-time engine) holds them.
    pub(super) fn live_params(&self) -> Vec<(ParamId, Val)> {
        self.cur
            .lang
            .params
            .iter()
            .filter_map(|p| {
                let id = param_id(&self.cur.ck, p.decl)?;
                Some((id, self.cur.constant_value(p.decl)?))
            })
            .collect()
    }

    /// Sets a param live on the build-time program and on the engine in use.
    pub(super) fn set_param_live(&mut self, decl: DeclRef, value: Val) {
        self.cur.program.with(|p| p.set_param(decl, value.clone()));
        if let Some(id) = param_id(&self.cur.ck, decl) {
            self.cur.program.with(|p| self.cur.engine.set_param(p, id, value));
        }
    }

    /// Keeps a step that finished, for a later restore.
    pub(super) fn kept_step(&mut self, ports: Vec<Val>, params: Vec<(ParamId, Val)>, hash: Option<[u8; 32]>) {
        self.redo.steps.push(Again { ports, params, hash });
    }

    /// Puts back the state the last step that finished made, when the faulted step at `t` lost it:
    /// the base, then each step since run again. N004 when the base is missing, a step faults
    /// again, or a hash differs from the one recorded.
    pub(super) fn recover(&mut self, t: Seconds) -> Result<(), RunError> {
        if self.cur.engine.state().is_some() {
            return Ok(());
        }
        let internal = |why: String| RunError {
            code: N004,
            message: format!("the state a trapped step lost could not be restored: {why}"),
            t: Some(t),
            at: None,
        };
        let Some(base) = self.redo.base.clone() else {
            return Err(internal("no base state is kept".to_string()));
        };
        if !self.cur.engine.set_state(base) {
            return Err(internal("the engine could not write the base state back".to_string()));
        }
        if let Some(kept) = self.redo.base_hash
            && self.cur.engine.hash().ok() != Some(kept)
        {
            return Err(internal(
                "the base state written back hashes differently from the base".to_string(),
            ));
        }
        let steps = std::mem::take(&mut self.redo.steps);
        let mut done = Ok(());
        for again in &steps {
            for (id, v) in &again.params {
                self.cur.program.with(|p| self.cur.engine.set_param(p, *id, v.clone()));
            }
            if let Err(f) = self.cur.program.with(|p| self.cur.engine.step(p, again.ports.clone())) {
                done = Err(internal(fault_error(&self.cur.ck, f, Some(t), "`step`").message));
                break;
            }
            match self.cur.engine.hash() {
                Ok(h) if again.hash.is_none_or(|kept| kept == h) => {}
                Ok(_) => {
                    done = Err(internal("a step run again made another state".to_string()));
                    break;
                }
                Err(why) => {
                    done = Err(internal(why));
                    break;
                }
            }
        }
        for (id, v) in self.live_params() {
            self.cur.program.with(|p| self.cur.engine.set_param(p, id, v));
        }
        self.redo.steps = steps;
        done
    }
}
