//! The live run's `persist` values (`wb_run::Run::restore_kept`, `take_kept`).

use super::Live;
use wb_base::Value;
use wb_run::{Kept, RunError};

impl Live {
    /// Gives the run what the store holds for its Program, before its first instant.
    pub fn restore_kept(&mut self, document: &Value) -> Result<bool, RunError> {
        self.inner.run.restore_kept(document)
    }

    /// What the run has to keep.
    pub fn take_kept(&mut self) -> Option<Kept> {
        self.inner.run.take_kept()
    }

    /// Whether the Program keeps values.
    pub fn keeps_values(&self) -> bool {
        self.inner.run.keeps_values()
    }

    /// Forgets what was stepped, so nothing is kept for it (a recovery's replay).
    pub fn forget_stepped(&mut self) {
        let _ = self.inner.run.take_kept();
    }
}
