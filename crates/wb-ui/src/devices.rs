//! Device adapters as pure functions of a Control's declaration (the retired JS page module's `devices.js`, `[control.devices]`):
//! a gamepad's buttons and an axis (the browser's standard layout), MIDI note on and off and a CC
//! (velocity over 127; a note on with velocity 0 is off; a CC scaled to its range by the Control's
//! curve). The page forwards raw pad state and MIDI bytes (`web/devices.js`); nothing else here is the browser's.

use crate::controls::{Control, Curve, Field, FieldTy, Kind, Record};

/// A gamepad's state as the browser reports it: each button pressed or not, each axis from -1 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub buttons: Vec<bool>,
    pub axes: Vec<f64>,
}

impl Pad {
    fn pressed(&self, i: i64) -> bool {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.buttons.get(i))
            .copied()
            .unwrap_or(false)
    }

    fn axis(&self, i: i64) -> f64 {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.axes.get(i))
            .copied()
            .unwrap_or(0.0)
    }
}

/// A fraction from 0 to 1 onto `lo..hi` by the curve, kept inside them: the curve's arithmetic can
/// land an ulp past an end, and a record outside its Control's range is refused (N012).
fn scaled(f: f64, lo: f64, hi: f64, curve: Curve) -> f64 {
    let v = match curve {
        Curve::Log => lo * (hi / lo).powf(f),
        Curve::Linear => lo + f * (hi - lo),
    };
    v.max(lo).min(hi)
}

fn value_record(c: &Control, v: f64) -> Record {
    let f = match c.schema.field("value").map(|f| &f.ty) {
        Some(FieldTy::Int { .. }) => Field::Int(bench_math::round_half_up(v) as i64),
        _ => Field::Num(v),
    };
    Record::new().with("value", f)
}

/// The records a gamepad's state makes for one Control, against its previous state (`None` at first): a
/// buttons Control's whole record when a mapped button changed, a number's value from its axis when it moved.
pub fn gamepad_records(c: &Control, pad: &Pad, prev: Option<&Pad>) -> Vec<Record> {
    match &c.kind {
        Kind::Buttons { buttons, gamepad, .. } => {
            if gamepad.is_empty() {
                return Vec::new();
            }
            let changed = gamepad
                .iter()
                .any(|i| prev.is_none_or(|p| pad.pressed(*i) != p.pressed(*i)));
            if !changed {
                return Vec::new();
            }
            let mut r = Record::new();
            for (n, b) in buttons.iter().enumerate() {
                r.set(b, Field::Bool(gamepad.get(n).is_some_and(|i| pad.pressed(*i))));
            }
            vec![r]
        }
        Kind::Number {
            axis: Some(a), curve, ..
        } => {
            let Some((lo, hi)) = c.value_range() else {
                return Vec::new();
            };
            let now = pad.axis(*a);
            if prev.is_some_and(|p| p.axis(*a) == now) {
                return Vec::new();
            }
            vec![value_record(
                c,
                scaled((now.clamp(-1.0, 1.0) + 1.0) / 2.0, lo, hi, *curve),
            )]
        }
        _ => Vec::new(),
    }
}

/// The records one MIDI message makes for one Control: a triggers Control's note on or off (on its
/// channel, from `first`), a number's CC scaled by its curve. A channel the declaration names filters;
/// none takes every channel.
pub fn midi_records(c: &Control, bytes: &[u8]) -> Vec<Record> {
    if bytes.len() < 3 {
        return Vec::new();
    }
    let status = bytes[0] & 0xf0;
    let channel = (bytes[0] & 0x0f) + 1;
    match &c.kind {
        Kind::Triggers {
            count,
            first,
            midi: Some(want),
            ..
        } => {
            if want.is_some_and(|w| w != channel) || (status != 0x90 && status != 0x80) {
                return Vec::new();
            }
            let note = i64::from(bytes[1]);
            if note < *first || note >= first + *count as i64 {
                return Vec::new();
            }
            let on = status == 0x90 && bytes[2] > 0;
            let index = match c.schema.field("index").map(|f| &f.ty) {
                Some(FieldTy::F64 { .. }) => Field::Num(note as f64),
                _ => Field::Int(note),
            };
            vec![
                Record::new()
                    .with("index", index)
                    .with("on", Field::Bool(on))
                    .with("velocity", Field::Num(f64::from(bytes[2]) / 127.0)),
            ]
        }
        Kind::Number {
            midi: Some(m), curve, ..
        } => {
            if m.channel.is_some_and(|w| w != channel) || status != 0xb0 || bytes[1] != m.cc {
                return Vec::new();
            }
            let Some((lo, hi)) = c.value_range() else {
                return Vec::new();
            };
            vec![value_record(c, scaled(f64::from(bytes[2]) / 127.0, lo, hi, *curve))]
        }
        _ => Vec::new(),
    }
}
