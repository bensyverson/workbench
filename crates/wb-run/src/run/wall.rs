//! The wall clock (bench/HOST.md `[host.date]`, `[host.date-log]`): a `WallTime` parameter of `step`. The host reads the
//! clock and the zone and tells the run (`observe_wall`); the run logs a reading only when it is the first or has drifted
//! more than a second from the last logged one advanced by T (and by the time the run itself lost, which the host
//! measures), so a replay, which reads the log alone, sees the same `WallTime` at every step.
//!
//! A logged entry says the clock at its stamp. The run holds it as the clock at T = 0 (the entry less its stamp), so a step
//! at `t` reads that plus `t`, and a rewind, which restores held values, restores the clock with them.

use super::*;
use crate::log::{Input, InputKind};
use crate::ports::{PortKind, ValueDefault};
use bench_rt::Val;
use wb_base::Value;

/// The name a logged clock entry carries, whatever the Program calls its `WallTime` parameter: the capability's own.
pub const WALL_INPUT: &str = "host.date";

/// A reading past this many milliseconds from the clock the log implies is logged again.
const DRIFT_MS: i64 = 1000;

/// What a host reads of the wall clock: milliseconds since 1970-01-01T00:00Z and the zone's offset, east positive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallReading {
    pub epoch_ms: i64,
    pub offset_minutes: i32,
}

/// Whole milliseconds of `t` (T never goes below zero).
fn millis(t: Seconds) -> i64 {
    t.floor_div(Seconds::MILLI)
}

/// The epoch and offset a logged entry says.
fn entry_clock(input: &Input) -> Option<(i64, i32)> {
    let v = input.json_value();
    let Value::Object(o) = &*v else { return None };
    // a 64-bit integer is a string of digits in the kit's JSON (`bench_rt::json`)
    let epoch = match o.get("epochMs")? {
        Value::String(s) => s.parse::<i64>().ok()?,
        Value::Number(x) => *x as i64,
        _ => return None,
    };
    Some((epoch, o.get("offsetMinutes")?.as_f64()? as i32))
}

impl<'a> Run<'a> {
    /// Tells the run what the host's clock reads at the run's T. A Program with a `WallTime` parameter logs it when it is
    /// the first reading, the zone changed, or it is more than a second from the clock the log implies (the last logged
    /// reading advanced by T); a Program without one logs nothing. True when it logged.
    pub fn observe_wall(&mut self, reading: WallReading) -> Result<bool, RunError> {
        self.observe_wall_behind(reading, 0)
    }

    /// [`observe_wall`](Self::observe_wall) for a host that has measured that the run's T fell `behind_ms` milliseconds
    /// behind its clock since the last logged reading, by running slower than it (`[host.date-log]`): that much is no
    /// drift. An entry that is logged holds the reading as it is.
    pub fn observe_wall_behind(&mut self, reading: WallReading, behind_ms: i64) -> Result<bool, RunError> {
        match self.wall_entry(reading, None, behind_ms) {
            Some(entry) => self.input(entry).map(|()| true),
            None => Ok(false),
        }
    }

    /// The entry `observe_wall` would log for `reading`, or `None` when the log already implies it (or the Program takes
    /// no clock): a composed run logs it under its part's address, and passes the last instant any part ran (`composed_last`),
    /// which its own log refuses a stamp at or before.
    pub(crate) fn wall_entry(
        &self,
        reading: WallReading,
        composed_last: Option<Seconds>,
        behind_ms: i64,
    ) -> Option<Input> {
        if !self
            .cur
            .lang
            .ports
            .iter()
            .any(|p| matches!(p.kind, PortKind::Wall { .. }))
        {
            return None;
        }
        let now = millis(self.t);
        let known = self
            .log
            .iter()
            .rev()
            .find(|l| l.input.kind == InputKind::Value && l.input.name == WALL_INPUT)
            .and_then(|l| entry_clock(&l.input).map(|(epoch, offset)| (epoch + now - millis(l.input.t), offset)));
        if let Some((implied, offset)) = known
            && offset == reading.offset_minutes
            && (reading.epoch_ms - implied - behind_ms).abs() <= DRIFT_MS
        {
            return None;
        }
        // an instant that already ran at T takes no input, so the entry goes a millisecond later
        let last = match (self.last_instant, composed_last) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let stamp = match last {
            Some(last) if last >= self.t => last.plus(Seconds::MILLI).unwrap_or(last),
            _ => self.t,
        };
        let at_stamp = reading.epoch_ms + millis(stamp) - now;
        let value = Value::object([
            ("epochMs", Value::String(at_stamp.to_string())),
            ("offsetMinutes", Value::Number(f64::from(reading.offset_minutes))),
        ]);
        Some(Input::value(stamp, WALL_INPUT, value))
    }

    /// The clock a logged entry stamped `at` says, as held: the clock at T = 0.
    pub(super) fn wall_origin(&self, port: &crate::ports::Port, entry: &Val, at: Seconds) -> Val {
        match entry {
            Val::Record(r) => {
                let mut fields = r.fields.clone();
                if let Some(Val::Int(epoch)) = fields.first_mut() {
                    *epoch -= millis(at);
                }
                Val::Record(Rc::new(Rec {
                    decl: r.decl,
                    index: r.index,
                    fields,
                }))
            }
            other => {
                debug_assert!(false, "{}: a clock entry reads as a record", port.name);
                other.clone()
            }
        }
    }

    /// The `WallTime` the step at `t` reads: the held clock advanced by T; with none logged, the Program's own default if
    /// it wrote one, else the fixed date (`[host.refuse-up-front]`) advancing the same way.
    pub(super) fn wall_arg(
        &self,
        port: &crate::ports::Port,
        default: Option<&ValueDefault>,
        held: Option<&Val>,
        t: Seconds,
    ) -> Result<Val, RunError> {
        let TyKind::Record(decl) = self.cur.ck.types.kind(port.ty) else {
            return Ok(Val::Unit);
        };
        let make = |epoch: i64, offset: i64| {
            Val::Record(Rc::new(Rec {
                decl: *decl,
                index: 0,
                fields: vec![Val::Int(epoch), Val::Int(offset)],
            }))
        };
        match (held, default) {
            (Some(Val::Record(r)), _) => match r.fields.as_slice() {
                [Val::Int(epoch), Val::Int(offset)] => Ok(make(epoch + millis(t), *offset)),
                _ => Ok(Val::Record(r.clone())),
            },
            (None, Some(d)) => self
                .cur
                .program
                .with(|p| p.default_value(d.decl, d.expr))
                .map_err(|e| eval_error(&self.cur.ck, e, Some(t), &format!("the default of `{}`", port.name))),
            _ => Ok(make(
                wb_host::DEFAULT_NOW_EPOCH_MS + millis(t),
                i64::from(wb_host::DEFAULT_NOW_OFFSET_MINUTES),
            )),
        }
    }
}
