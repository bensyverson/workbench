//! Audio out of a composed run (`[wb.audio]`, MODULES.md "Audio out"): the part with an audio output is heard, the device
//! paces the run as it does a Program's (`live/audio.rs`), and nothing is logged for a pull.

use super::LiveBench;
pub use wb_run::{AudioBlock, AudioFormat};

impl LiveBench {
    /// What the run plays: its rate, block and channels; `None` for a workbench with no part that has an audio output.
    pub fn audio_format(&self) -> Option<AudioFormat> {
        self.inner.run.audio_format()
    }

    /// The next `blocks` blocks of the run, on its grid, after any a Step made. Paused, with a part stopped by a trap or
    /// with no sound it makes none (the ring drains to silence, which is not an underrun).
    pub fn pull_audio(&mut self, blocks: usize) -> Vec<AudioBlock> {
        let i = &mut *self.inner;
        match i.driver.pull(&mut i.run, blocks) {
            Ok(made) => made,
            // the error is a part's stop, which `stopped` reads; the blocks made before it wait in the run
            Err(_) => i.run.take_audio(),
        }
    }

    /// The underruns the page's device has counted so far (`[audio.underrun]`): the status line says them.
    pub fn set_audio_underruns(&mut self, total: u64) {
        self.inner.audio_underruns = total;
    }
}
