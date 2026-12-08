//! The virtual clock (the wb run design, section 4, T1): it moves only on command (`wait`, `@<T>`, `seek`'s pause, a
//! gesture's `for=`), a nominal display frame every 1/60 s, as the page's `requestAnimationFrame` would give them while the
//! run asks for frames. An audio Program is paced by its device, not by frames: its blocks are pulled at its rate as the
//! clock passes, as `web/audio.js` pulls them when its ring runs low. The same commands make the same frames, so the same
//! output.

use super::host::Host;

/// Display frames a second.
pub(crate) const FPS: u64 = 60;

/// The most blocks one pull asks for: the run worker's own cap on a page's ask (`MOST_BLOCKS_A_PULL` in wb-wasm).
const MOST_BLOCKS_A_PULL: u64 = 64;

/// The page's clock at display frame `k`, in ms.
fn wall_ms(k: u64) -> f64 {
    k as f64 * 1000.0 / FPS as f64
}

/// The display frame nearest `seconds` of clock.
pub(crate) fn frames_in(seconds: f64) -> u64 {
    (seconds * FPS as f64).round().max(0.0) as u64
}

impl Host {
    /// Runs the clock to display frame `target`: each frame pulls the audio due by it, then gives the run worker the frame
    /// when it asks for frames.
    pub(crate) fn run_clock_to(&mut self, target: u64) {
        while self.frame < target {
            self.prime();
            self.frame += 1;
            self.pull_due();
            if self.frames_on {
                self.framed = Some(self.frame);
                self.display_frame(wall_ms(self.frame));
            } else {
                self.framed = None;
            }
        }
        self.prime();
    }

    /// A run that has just started asking for frames (or was resumed) gets one at the clock as it stands: the run worker's
    /// first frame only sets its clock, so the next one moves the run by a whole frame, as the page's first
    /// `requestAnimationFrame` does.
    fn prime(&mut self) {
        if self.frames_on && self.framed.is_none() {
            self.framed = Some(self.frame);
            self.display_frame(wall_ms(self.frame));
        }
    }

    /// The run worker's next frame starts its clock afresh (a resume forgets the last wall time).
    pub(crate) fn reprime(&mut self) {
        self.framed = None;
        self.prime();
    }

    /// The device's pulls for one frame: the blocks its rate makes in 1/60 s, carried as whole blocks.
    fn pull_due(&mut self) {
        let Some((rate, _, block)) = self.audio_format else {
            self.audio_owed = 0;
            return;
        };
        // samples times FPS, so a frame's share of the rate stays a whole number
        self.audio_owed += u64::from(rate);
        let per_block = u64::from(block) * FPS;
        while self.audio_owed >= per_block {
            let ask = (self.audio_owed / per_block).min(MOST_BLOCKS_A_PULL);
            let made = self.pull_audio(ask as usize) as u64;
            if made < ask {
                // paused, stopped or silent: the device's ring drains, and nothing is owed
                self.audio_owed = 0;
                break;
            }
            self.audio_owed -= made * per_block;
        }
        self.settle();
    }
}
