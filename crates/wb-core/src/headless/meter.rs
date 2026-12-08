//! What a window of the run's sound holds, folded block by block: the [`Meter`] keeps two windows (the one `audio` and
//! `expect audio=` consume, and the look at the last clock move the audio row reports), each in fixed memory.

use super::{AudioRow, Pitch};
use crate::live::AudioBlock;

/// The level a silent window reports, in dB (a window of exact zeros is minus infinity, which no row can hold).
pub(crate) const FLOOR_DB: f64 = -120.0;

/// Below this peak a window is silent: nothing a speaker would make audible.
const SILENT_DB: f64 = -90.0;

/// The samples one spectrum reads. Its bins are `rate / SPECTRUM` wide (2.7 Hz at 44.1 kHz); the strongest is placed
/// between bins by a parabola through it and its neighbors.
const SPECTRUM: usize = 16384;

/// The fewest samples a trailing part of a window needs to be worth a spectrum.
const LEAST_SPECTRUM: usize = 1024;

/// Folds blocks into the numbers a read reports. Memory stays fixed however long the window: the peak, the energy, and
/// the one chunk of the window (of [`SPECTRUM`] samples) that held the most energy.
#[derive(Default)]
struct Window {
    peak: f64,
    energy: f64,
    samples: usize,
    chunk: Vec<f32>,
    best: Vec<f32>,
    best_energy: f64,
}

impl Window {
    /// Folds one pulled block in: the peak over its channels, the energy of all of them, and the mean of them as the
    /// signal the spectrum reads.
    fn push(&mut self, b: &AudioBlock) {
        let n = b.channels.iter().map(Vec::len).min().unwrap_or(0);
        let c = b.channels.len().max(1) as f32;
        for i in 0..n {
            let mut mix = 0.0f32;
            for ch in &b.channels {
                let x = ch[i];
                self.peak = self.peak.max(f64::from(x.abs()));
                self.energy += f64::from(x) * f64::from(x);
                mix += x;
            }
            self.samples += 1;
            self.chunk.push(mix / c);
            if self.chunk.len() == SPECTRUM {
                self.close_chunk();
            }
        }
    }

    fn chunk_energy(chunk: &[f32]) -> f64 {
        chunk.iter().map(|x| f64::from(*x) * f64::from(*x)).sum::<f64>() / chunk.len().max(1) as f64
    }

    fn close_chunk(&mut self) {
        let e = Self::chunk_energy(&self.chunk);
        if self.best.is_empty() || e > self.best_energy {
            self.best_energy = e;
            self.best = std::mem::take(&mut self.chunk);
        } else {
            self.chunk.clear();
        }
    }

    fn read(&self, rate: u32) -> Reading {
        let per = self.samples.max(1) as f64;
        // the unfinished trailing chunk competes, when it is long enough and louder than the best whole one
        let tail = (self.chunk.len() >= LEAST_SPECTRUM).then(|| Self::chunk_energy(&self.chunk));
        let use_tail = tail.is_some_and(|e| self.best.is_empty() || e > self.best_energy);
        let source = if use_tail { &self.chunk } else { &self.best };
        let loud = if use_tail {
            tail.unwrap_or(0.0)
        } else {
            self.best_energy
        };
        let pitch = (!source.is_empty() && db(loud.sqrt()) > SILENT_DB)
            .then(|| strongest_partial(source, rate))
            .flatten();
        let no_pitch = if pitch.is_some() {
            None
        } else if self.samples < LEAST_SPECTRUM {
            Some(NoPitch::TooShort)
        } else if db(self.peak) <= SILENT_DB {
            Some(NoPitch::Silent)
        } else {
            // sound with no mean to read: the channels cancel, or nothing of it was a tone
            Some(NoPitch::Cancelled)
        };
        Reading {
            samples: self.samples,
            peak: self.peak,
            rms: (self.energy / per).sqrt(),
            pitch,
            no_pitch,
        }
    }
}

/// The run's sound in two windows: the one `audio` and `expect audio=` read and start anew, and the look at the last
/// clock move, which the audio row after a command reports (so a long silence after a loud moment shows silence).
#[derive(Default)]
pub(crate) struct Meter {
    window: Window,
    look: Window,
    /// Whether the silence warning was given (once a run, until sound is heard).
    pub(crate) warned: bool,
}

impl Meter {
    pub(crate) fn push(&mut self, b: &AudioBlock) {
        self.window.push(b);
        self.look.push(b);
    }

    /// A command begins: the look starts over.
    pub(crate) fn begin_look(&mut self) {
        self.look = Window::default();
    }

    /// What the last clock move made; the consuming window is left alone.
    pub(crate) fn look(&self, rate: u32) -> Reading {
        self.look.read(rate)
    }

    /// What the consuming window holds; `consume` starts a new one.
    pub(crate) fn read(&mut self, rate: u32, consume: bool) -> Reading {
        let r = self.window.read(rate);
        if consume {
            self.window = Window::default();
        }
        r
    }
}

/// Why a window has no pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NoPitch {
    Silent,
    TooShort,
    Cancelled,
}

/// What a read of the window says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reading {
    pub(crate) samples: usize,
    pub(crate) peak: f64,
    pub(crate) rms: f64,
    pub(crate) pitch: Option<Pitch>,
    pub(crate) no_pitch: Option<NoPitch>,
}

impl Reading {
    pub(crate) fn peak_db(&self) -> f64 {
        db(self.peak)
    }

    /// The RMS over all samples of all channels, in dB.
    pub(crate) fn rms_db(&self, channels: u32) -> f64 {
        db(self.rms / f64::from(channels.max(1)).sqrt())
    }

    pub(crate) fn silent(&self) -> bool {
        self.peak_db() <= SILENT_DB
    }

    pub(crate) fn row(&self, channels: u32) -> AudioRow {
        AudioRow {
            samples: self.samples,
            peak_db: self.peak_db(),
            rms_db: self.rms_db(channels),
            pitch: self.pitch.clone(),
        }
    }
}

/// A linear level in dB, floored.
fn db(x: f64) -> f64 {
    if x <= 0.0 {
        FLOOR_DB
    } else {
        (20.0 * x.log10()).max(FLOOR_DB)
    }
}

/// The strongest partial of `samples`, in Hz, with the nearest equal-tempered note (A4 = 440 Hz) and how many cents off it
/// is. A Hann window and an FFT of [`SPECTRUM`] points (zero padded); the peak bin is refined by a parabola on the log
/// magnitudes.
fn strongest_partial(samples: &[f32], rate: u32) -> Option<Pitch> {
    let n = samples.len().min(SPECTRUM);
    let mut re = vec![0.0f64; SPECTRUM];
    let mut im = vec![0.0f64; SPECTRUM];
    for (i, x) in samples.iter().take(n).enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (n.max(2) - 1) as f64).cos();
        re[i] = f64::from(*x) * w;
    }
    fft(&mut re, &mut im);
    let mag: Vec<f64> = (0..SPECTRUM / 2).map(|k| re[k].hypot(im[k])).collect();
    // bin 0 and 1 are the offset and its leakage: not a pitch
    let (k, m) = mag
        .iter()
        .enumerate()
        .skip(2)
        .fold((0, 0.0), |a, (k, &m)| if m > a.1 { (k, m) } else { a });
    if m <= 0.0 || k + 1 >= mag.len() {
        return None;
    }
    let (a, b, c) = (mag[k - 1].max(1e-30).ln(), mag[k].ln(), mag[k + 1].max(1e-30).ln());
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() < 1e-12 {
        0.0
    } else {
        0.5 * (a - c) / denom
    };
    let hz = (k as f64 + shift) * f64::from(rate) / SPECTRUM as f64;
    Some(nearest_note(hz))
}

/// The note nearest `hz`.
fn nearest_note(hz: f64) -> Pitch {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let near = midi.round();
    let m = near as i64;
    Pitch {
        hz,
        note: format!("{}{}", NAMES[m.rem_euclid(12) as usize], m.div_euclid(12) - 1),
        cents: (midi - near) * 100.0,
    }
}

/// In-place radix-2 FFT; `re.len()` is a power of two.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f64::consts::TAU / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}
