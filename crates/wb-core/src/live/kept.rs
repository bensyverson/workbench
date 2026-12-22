//! The live run's `persist` values (`wb_run::Run::restore_kept`, `take_kept`).

use super::Live;
use wb_base::Value;
use wb_run::RunError;

impl Live {
    /// Gives the run what the store holds for its Program, before its first instant.
    pub fn restore_kept(&mut self, document: &Value) -> Result<bool, RunError> {
        self.inner.run.restore_kept(document)
    }

    /// What the run has to keep.
    pub fn take_kept(&mut self) -> Option<Value> {
        self.inner.run.take_kept()
    }

    /// Whether the Program keeps values.
    pub fn keeps_values(&self) -> bool {
        self.inner.run.keeps_values()
    }

    /// The `persist` field names the Program keeps now: the document keys the store should hold for it (empty for a
    /// Program that keeps none).
    pub fn kept_fields(&self) -> Vec<String> {
        self.inner.run.kept_names().map(str::to_owned).collect()
    }

    /// Forgets what the recovery's replay stepped, without offering its values: a value a lost worker had logged but
    /// not yet kept must still be offered after the recovery (leaf Q14T8X).
    pub fn forget_stepped(&mut self) {
        self.inner.run.forget_stepped();
    }

    /// `Run::offer_kept`.
    pub fn offer_kept(&mut self) {
        self.inner.run.offer_kept();
    }
}
