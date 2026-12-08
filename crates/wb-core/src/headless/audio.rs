//! The run's sound, read without a device: the blocks the virtual clock pulls (`clock.rs`) are folded into a [`Meter`] as
//! they come, so a run second costs a few numbers, not the 350 KB its samples take. The `audio` command reads it (peak and
//! RMS in dB, the strongest partial in Hz with its nearest note), an audio row follows each command that moved the clock,
//! and `expect audio=` asserts on it. A read since the last read: `audio` and `expect audio=` start a new window; the row
//! after a clock move only looks.

use super::codes::{EXPECT_FAILED, NO_RUN};
use super::host::Host;
use super::meter::{NoPitch, Reading};
use super::{Row, Status};
use wb_verbs::Command;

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
    host.meter.warned = r.silent();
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
    let rate = host.audio_format.map_or(44_100, |(r, _, _)| r);
    let r = host.meter.look(rate);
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
    host.meter.warned = r.silent();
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
            None => {
                let why = match r.no_pitch {
                    Some(NoPitch::TooShort) => "the window was too short to read a pitch (it needs about 1024 samples)",
                    Some(NoPitch::Cancelled) => "the window held no pitch (its channels cancel, or it was no tone)",
                    _ => "the window held no pitch (it was silent)",
                };
                return fail(format!("expect audio=pitch failed: {why}"));
            }
        },
        other => {
            return Status::error(
                crate::headless::codes::UNRESOLVED,
                format!("`audio={other}` is not something to expect"),
                "write audio=sound, audio=silent, audio=peak, audio=rms or audio=pitch",
            );
        }
    };
    // a bound that is not a finite number is refused, never skipped: a skipped bound would let the line pass
    let mut bad = None;
    let mut number = |a: &str| {
        let t = cmd.get(a)?;
        let n = t.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        if n.is_none() && bad.is_none() {
            bad = Some(Status::error(
                crate::headless::codes::UNRESOLVED,
                format!("`{a}={t}` is not a number"),
                format!("write a number: `{a}=2.5`"),
            ));
        }
        n
    };
    let (value, within, above, below) = (number("value"), number("within"), number("above"), number("below"));
    if let Some(e) = bad {
        return e;
    }
    if let Some(want) = value {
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
    if above.is_some() || below.is_some() {
        // a range holds only when both bounds do
        if let Some(floor) = above
            && got <= floor
        {
            return fail(format!(
                "expect audio={subject} failed: {got:.2} {unit}, wanted above {floor}"
            ));
        }
        if let Some(ceil) = below
            && got >= ceil
        {
            return fail(format!(
                "expect audio={subject} failed: {got:.2} {unit}, wanted below {ceil}"
            ));
        }
        return Status::Ok;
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
