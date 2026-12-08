//! The run's sound, read without a device: the blocks the virtual clock pulls (`clock.rs`) are folded into a [`Meter`] as
//! they come, so a run second costs a few numbers, not the 350 KB its samples take. The `audio` command reads it (peak and
//! RMS in dB, the strongest partial in Hz with its nearest note), an audio row follows each command that moved the clock,
//! and `expect audio=` asserts on it. A read since the last read: `audio` and `expect audio=` start a new window; the row
//! after a clock move only looks.

use super::codes::{EXPECT_FAILED, NO_RUN};
use super::host::Host;
use super::{AudioRow, Pitch, Row, Status};
use crate::live::AudioBlock;
use wb_verbs::Command;

/// The level a silent window reports, in dB (a window of exact zeros is minus infinity, which no row can hold).
pub const FLOOR_DB: f64 = -120.0;

/// Below this peak a window is silent: nothing a speaker would make audible.
const SILENT_DB: f64 = -90.0;

/// The samples one spectrum reads. Its bins are `rate / SPECTRUM` wide (2.7 Hz at 44.1 kHz); the strongest is placed
/// between bins by a parabola through it and its neighbors.
const SPECTRUM: usize = 16384;

/// The fewest samples a trailing part of a window needs to be worth a spectrum.
const LEAST_SPECTRUM: usize = 1024;

/// Folds the blocks a run makes into the numbers a read reports. Memory stays fixed however long the run: the peak, the
/// energy, and the one chunk of the window (of [`SPECTRUM`] samples) that held the most energy.
#[derive(Default)]
pub(crate) struct Meter {
    peak: f64,
    energy: f64,
    samples: usize,
    chunk: Vec<f32>,
    best: Vec<f32>,
    best_energy: f64,
    /// Whether the silence warning was given (once a run, until sound is heard).
    warned: bool,
}

impl Meter {
    /// Folds one pulled block in: the peak over its channels, the energy of all of them, and the mean of them as the
    /// signal the spectrum reads.
    pub(crate) fn push(&mut self, b: &AudioBlock) {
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

    /// What the window holds. `consume` starts a new window; a look leaves it.
    fn read(&mut self, rate: u32, consume: bool) -> Reading {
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
        let r = Reading {
            samples: self.samples,
            peak: self.peak,
            rms: (self.energy / per).sqrt(),
            pitch,
        };
        if consume {
            let warned = self.warned;
            *self = Meter::default();
            self.warned = warned;
        }
        r
    }
}

/// What a read of the window says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reading {
    pub(crate) samples: usize,
    pub(crate) peak: f64,
    pub(crate) rms: f64,
    pub(crate) pitch: Option<Pitch>,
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

    fn row(&self, channels: u32) -> AudioRow {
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

impl Host {
    /// What the sound is: the channels the run plays, `None` for a run with no audio output.
    fn audio_channels(&self) -> Option<u32> {
        self.audio_format.map(|(_, c, _)| c)
    }

    fn read_audio(&mut self, consume: bool) -> Reading {
        let rate = self.audio_format.map_or(44_100, |(r, _, _)| r);
        self.meter.read(rate, consume)
    }
}

/// `audio`: the peak, RMS and strongest partial of the sound since the last read; a silent window of a run that has an
/// audio clock is a warning (a note, never a failure: `expect audio=sound` makes it one).
pub(crate) fn audio(host: &mut Host, rows: &mut Vec<Row>) -> Status {
    let Some(channels) = host.audio_channels() else {
        if host.run.live().is_none() && host.run.bench().is_none() {
            return Status::error(
                NO_RUN,
                "there is no run to hear",
                "run `diagnostics` to see why the file did not open a run",
            );
        }
        return Status::Note("this run has no audio output".into());
    };
    let r = host.read_audio(true);
    rows.push(Row::Audio(r.row(channels)));
    if r.silent() {
        rows.push(Row::Note(silence_warning(r.samples)));
    }
    host.meter.warned = !r.silent();
    Status::Ok
}

fn silence_warning(samples: usize) -> String {
    if samples == 0 {
        "warning: the run made no audio since the last read (paused, stopped, or no time passed)".into()
    } else {
        "warning: the run's audio clock made only silence since the last read".into()
    }
}

/// After a command that moved the clock: a look at the window (it stays open for `audio` and `expect audio=`), and the
/// silence warning once while the run has made nothing but silence. None for a run with no audio output.
pub(crate) fn after_clock_move(host: &mut Host, rows: &mut Vec<Row>) {
    let Some(channels) = host.audio_channels() else {
        return;
    };
    let r = host.read_audio(false);
    if r.samples == 0 {
        return;
    }
    rows.push(Row::Audio(r.row(channels)));
    if r.silent() {
        if !host.meter.warned {
            host.meter.warned = true;
            rows.push(Row::Note(silence_warning(r.samples)));
        }
    } else {
        host.meter.warned = false;
    }
}

/// `expect audio=<what>`: `sound` (the window's peak is audible), `silent`, or a level or pitch compared with
/// `value=<x>` (`within=<tolerance>`: dB for `peak` and `rms`, cents for `pitch`), `above=<x>` or `below=<x>`. It reads
/// the window since the last `audio` or audio `expect` and starts a new one. A failed expectation is `WB026`.
pub(crate) fn expect(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let what = cmd.get("audio").unwrap_or("");
    let Some(channels) = host.audio_channels() else {
        return Status::error(
            EXPECT_FAILED,
            "expect audio=: this run has no audio output",
            "an audio Program declares an audio clock; `names` and `print` show what the run is",
        );
    };
    let r = host.read_audio(true);
    host.meter.warned = !r.silent();
    rows.push(Row::Audio(r.row(channels)));
    let (subject, got, unit) = match what {
        "sound" | "silent" => {
            let ok = r.silent() == (what == "silent");
            return if ok {
                Status::Ok
            } else {
                fail(format!(
                    "expect audio={what} failed: the peak since the last read was {:.1} dB over {} samples",
                    r.peak_db(),
                    r.samples
                ))
            };
        }
        "peak" => ("peak", r.peak_db(), "dB"),
        "rms" => ("rms", r.rms_db(channels), "dB"),
        "pitch" => match &r.pitch {
            Some(p) => ("pitch", p.hz, "Hz"),
            None => return fail("expect audio=pitch failed: the window held no pitch (it was silent)".into()),
        },
        other => {
            return Status::error(
                crate::headless::codes::UNRESOLVED,
                format!("`audio={other}` is not something to expect"),
                "write audio=sound, audio=silent, audio=peak, audio=rms or audio=pitch",
            );
        }
    };
    let number = |a: &str| cmd.get(a).and_then(|t| t.parse::<f64>().ok());
    if let Some(want) = number("value") {
        let within = number("within");
        let ok = if subject == "pitch" {
            // cents apart, so the tolerance means the same at every pitch
            let cents = 1200.0 * (got / want).log2();
            cents.abs() <= within.unwrap_or(0.0)
        } else {
            (got - want).abs() <= within.unwrap_or(0.0)
        };
        let tol = within.map_or(String::new(), |w| {
            format!(" within {w} {}", if subject == "pitch" { "cents" } else { unit })
        });
        return if ok {
            Status::Ok
        } else {
            fail(format!(
                "expect audio={subject} failed: {got:.2} {unit}, wanted {want}{tol}"
            ))
        };
    }
    if let Some(floor) = number("above") {
        return if got > floor {
            Status::Ok
        } else {
            fail(format!(
                "expect audio={subject} failed: {got:.2} {unit}, wanted above {floor}"
            ))
        };
    }
    if let Some(ceil) = number("below") {
        return if got < ceil {
            Status::Ok
        } else {
            fail(format!(
                "expect audio={subject} failed: {got:.2} {unit}, wanted below {ceil}"
            ))
        };
    }
    fail(format!(
        "expect audio={subject} needs value=<x> (with within=), above=<x> or below=<x>"
    ))
}

fn fail(message: String) -> Status {
    Status::error(
        EXPECT_FAILED,
        message,
        "`audio` prints the same window; hold or play longer before reading, or loosen the bound",
    )
}
