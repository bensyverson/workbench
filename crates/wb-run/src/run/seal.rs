//! Which steps keep a state hash (`HashEvery`). A step always keeps its instant and inputs; its hash is
//! kept when the run is asked to hash every step, or later, once the run reaches a checkpoint, a
//! rebuild, a stop or its end, from the state the last step made (it is still in force then: a rebuild
//! seals before it replaces the state, and a restore truncates the steps with the state).

use super::{Run, RunError, hash_error};
use crate::log::{HashEvery, StepHash};
use crate::seconds::Seconds;

impl<'a> Run<'a> {
    /// How this run hashes.
    pub fn hash_every(&self) -> HashEvery {
        self.hash_every
    }

    /// Makes the run hash exactly the steps `plan` marks (by their place among the steps), and no
    /// other: a replay's, from a record that kept hashes at some steps only.
    pub fn set_hash_plan(&mut self, plan: Vec<bool>) {
        self.hash_plan = Some(plan);
    }

    /// Whether the step about to run, the `index`th, hashes its state as it is made.
    pub(super) fn hashes_step(&self, index: usize) -> bool {
        match &self.hash_plan {
            Some(plan) => plan.get(index).copied().unwrap_or(false),
            None => self.hash_every == HashEvery::Step,
        }
    }

    /// Hashes the state the last step made, if that step kept no hash. Only valid while the state in
    /// force is that step's: callers are the places that run before it changes.
    pub(super) fn seal_tail(&mut self) -> Result<(), String> {
        if self.hash_plan.is_some() || self.hashes.last().is_none_or(|h| h.hash.is_some()) {
            return Ok(());
        }
        let h = self.cur.engine.hash()?;
        if let Some(last) = self.hashes.last_mut() {
            last.hash = Some(h);
        }
        Ok(())
    }

    /// A state that does not encode stops the run, as a trap does.
    pub(super) fn seal_or_stop(&mut self, t: Seconds) -> Result<(), RunError> {
        self.seal_tail().map_err(|why| {
            let e = hash_error(why, Some(t));
            self.stopped = Some(e.clone());
            e
        })
    }

    /// The steps as a record keeps them: the last one hashed too, from the state now.
    pub(crate) fn sealed_hashes(&self) -> Vec<StepHash> {
        let mut out = self.hashes.clone();
        if self.hash_plan.is_none()
            && let Some(last) = out.last_mut()
            && last.hash.is_none()
        {
            // `record()` cannot return an error: a state that does not encode leaves the hash unset on purpose, and
            // a replay refuses a sparse record whose final step keeps none. Every place that can seal earlier stops the
            // run on that failure.
            last.hash = self.cur.engine.hash().ok();
        }
        out
    }
}
