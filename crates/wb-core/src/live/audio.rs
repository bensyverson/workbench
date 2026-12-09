//! Audio out on the run's side (MODULES.md "Audio out", leaf hWZ0LG): the device paces the run. The page asks for blocks
//! when its ring runs low (`pull_audio`); the run makes the next ones on its grid and nothing is logged for a pull.

use super::Live;
pub use wb_run::{AudioBlock, AudioFormat};
// the `pub use` above is the module's API; `live.rs` re-exports it

impl Live {
    /// What the run plays: its rate, block and channels; `None` for a Program with no audio output.
    pub fn audio_format(&self) -> Option<AudioFormat> {
        self.inner.run.audio_format()
    }

    /// The next `blocks` blocks of the run, on its grid, after any a Step made. Paused, stopped or with no sound it
    /// makes none (the ring drains to silence, which is not an underrun). A trap in a step is the run's stop, which
    /// `stopped` reads; the blocks made before it still play.
    pub fn pull_audio(&mut self, blocks: usize) -> Vec<AudioBlock> {
        let i = &mut *self.inner;
        if i.run.stopped().is_some() {
            return Vec::new();
        }
        let had_later = i.run.later().is_some();
        let made = match i.driver.pull(&mut i.run, blocks) {
            Ok(made) => made,
            // the error is the run's stop; the blocks made before it wait in the run
            Err(_) => i.run.take_audio(),
        };
        // an audio run's releases at the head are stamped at the next block, which a later pull makes
        i.release_at_head(had_later);
        made
    }

    /// The underruns the page's device has counted so far (`[audio.underrun]`): the status line says them.
    pub fn set_audio_underruns(&mut self, total: u64) {
        self.inner.audio_underruns = total;
    }
}
