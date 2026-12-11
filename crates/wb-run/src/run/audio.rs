//! Audio out (MODULES.md "Audio out"): a step's `Mono` or `Stereo` output read as f32 blocks. The blocks are no
//! state and no log: a run keeps them only when asked (`RunOptions::collect_audio`), and a replay of the log makes
//! the same ones, since the instants are the clock's own grid (`[audio.time]`, `[audio.replay]`).

use super::*;
use crate::codes::N025;
use crate::ports::PortKind;
use crate::seconds::Seconds;

/// One block a step made: the instant it was made at and, per channel, `block` samples.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioBlock {
    pub t: Seconds,
    pub channels: Vec<Vec<f32>>,
}

/// What the audio output plays: samples per second per channel, samples per block and the channel count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioFormat {
    pub rate: u32,
    pub block: u32,
    pub channels: u32,
}

/// The `Clock::Audio` ranges (`[audio.clock]`).
pub const RATES: std::ops::RangeInclusive<i64> = 8000..=96000;
pub const BLOCKS: std::ops::RangeInclusive<i64> = 16..=4096;

impl<'a> Run<'a> {
    /// The audio output's format under the build in force; `None` for a Program with no audio output.
    pub fn audio_format(&self) -> Option<AudioFormat> {
        let Clock::Audio { rate, block } = self.cur.clock else {
            return None;
        };
        self.cur.lang.ports.iter().find_map(|p| match p.kind {
            PortKind::Audio { channels } => Some(AudioFormat {
                rate,
                block,
                channels: channels as u32,
            }),
            _ => None,
        })
    }

    /// The blocks made since the last call, oldest first. Empty when the run does not collect.
    pub fn take_audio(&mut self) -> Vec<AudioBlock> {
        std::mem::take(&mut self.audio)
    }

    /// Gives blocks back to the run, ahead of any it holds: what a pull made and could not hand over yet.
    pub(crate) fn put_back_audio(&mut self, mut blocks: Vec<AudioBlock>) {
        blocks.append(&mut self.audio);
        self.audio = blocks;
    }

    /// How many samples played as 0 because they were `nan` or infinite (`[audio.output]`).
    pub fn audio_nonfinite(&self) -> u64 {
        self.audio_nonfinite
    }

    /// The block a step made, read from the final value of the audio port: each list must be `block` long (N025).
    pub(super) fn read_audio(&mut self, t: Seconds, port: &str, value: &Val) -> Result<(), RunError> {
        let Clock::Audio { block, .. } = self.cur.clock else {
            return Ok(());
        };
        let Val::Record(r) = value else {
            return Ok(());
        };
        let mut channels = Vec::new();
        let mut bad = 0;
        for list in &r.fields {
            let Val::List(xs) = list else { continue };
            if xs.len() != block as usize {
                let e = RunError {
                    code: N025,
                    message: format!(
                        "the audio output `{port}` holds {} samples after the step, but a block is {block}",
                        xs.len()
                    ),
                    t: Some(t),
                    at: None,
                };
                self.stopped = Some(e.clone());
                return Err(e);
            }
            channels.push(
                xs.iter()
                    .map(|x| {
                        let s = x.as_f64() as f32;
                        if s.is_finite() {
                            s
                        } else {
                            bad += 1;
                            0.0
                        }
                    })
                    .collect(),
            );
        }
        self.audio_nonfinite += bad;
        if self.collect_audio {
            self.audio.push(AudioBlock { t, channels });
        }
        Ok(())
    }

    /// The zeroed lists a step starts its audio port with: `block` silent samples a channel.
    pub(super) fn silent_port(&self, ty: TyId, channels: usize) -> Val {
        let Clock::Audio { block, .. } = self.cur.clock else {
            return Val::Unit;
        };
        let silence = Val::list((0..block).map(|_| Val::F64(0.0)).collect());
        record_of(&self.cur.ck, ty, vec![silence; channels])
    }
}
