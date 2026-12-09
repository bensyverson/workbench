//! Playing Controls: a record a person, a key or a device makes is judged, delivered to the run
//! (equal to the last one or not, `[gesture.delivered]`) and, for a Control with a target, previewed
//! by a rebuild and written back as one text edit at the commit (`[path.literal]`). The run, the
//! log and the text are the host's, behind [`Seams`]; this holds the decisions.

use crate::controls::{Control, Field, FieldTy, Record, Refusal};
use crate::grip_math::round_number;
use crate::hold_marks::{Downs, Source};
use std::collections::BTreeMap;

/// Whether a record is in flight or final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Preview,
    Commit,
}

/// How long a device must leave a Control with a target alone, in ms of device time, before its
/// gesture ends and its last record is committed (the retired JS page module's `GESTURE_IDLE_MS`). A knob turned by
/// hand sends a message every few ms; a pause past this is the hand letting go.
pub const GESTURE_IDLE_MS: f64 = 300.0;

pub use wb_base::Literal;

/// Why a target cannot be written (H011) or a value cannot apply (H012).
#[derive(Clone, Debug, PartialEq)]
pub struct WriteProblem {
    pub code: String,
    pub message: String,
}

/// What the host does with what the player decides.
pub trait Seams {
    /// Logs a record for a Control's Event input: each one, equal to the last or not.
    fn deliver(&mut self, control: &str, record: &Record, phase: Phase);
    /// Why `to` cannot be written, or `None` (the text is the host's).
    fn write_problem(&mut self, to: &str) -> Option<WriteProblem>;
    /// A preview of a target's value: a rebuild with the literal replaced, logged.
    fn preview(&mut self, to: &str, value: Literal);
    /// The write of a commit: one text edit, one undo step.
    fn commit(&mut self, to: &str, value: Literal) -> Result<(), WriteProblem>;
}

/// Why a record was not played.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayError {
    /// The page has no Control by this name; the text lists the ones it has.
    NoControl(String),
    /// N012: outside the declaration; nothing was logged.
    Refused(Refusal),
    /// A record for a Control with a target holds no value to write.
    NoValue(String),
}

impl From<Refusal> for PlayError {
    fn from(r: Refusal) -> PlayError {
        PlayError::Refused(r)
    }
}

/// What playing one record did.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Played {
    /// The record reached the Control's Event input.
    pub delivered: bool,
    /// The commit wrote its target.
    pub written: bool,
    /// The target cannot be written: the record still played and nothing was written.
    pub disabled: Option<WriteProblem>,
}

/// The Controls of a page and the seams they play through.
pub struct Player<S: Seams> {
    controls: Vec<Control>,
    pub seams: S,
    /// Previews waiting for the next frame, the latest of each target.
    waiting: BTreeMap<String, Literal>,
    /// Each Control with a target a device is moving: its last record and that record's device time.
    gestures: BTreeMap<String, (Record, f64)>,
    /// The places of the held Controls that are on, from every record played, whoever made it (`[gesture.hold]`).
    pub downs: Downs,
}

impl<S: Seams> Player<S> {
    pub fn new(controls: Vec<Control>, seams: S) -> Player<S> {
        Player {
            controls,
            seams,
            waiting: BTreeMap::new(),
            gestures: BTreeMap::new(),
            downs: Downs::default(),
        }
    }

    pub fn controls(&self) -> &[Control] {
        &self.controls
    }

    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.name == name)
    }

    /// Plays a Control's record, from the source `source`: a place a buttons record holds is held by that source, so a key,
    /// the pointer and a device each hold it on their own ([`Source`]). Judged first (N012 and nothing logged, nothing
    /// previewed); then delivered if the Control has an input; then, for a Control with a target, a preview waits for
    /// `flush` and a commit writes once.
    pub fn play_from(
        &mut self,
        name: &str,
        record: &Record,
        phase: Phase,
        source: Source,
    ) -> Result<Played, PlayError> {
        self.play_with(name, record, phase, true, source)
    }

    /// [`Player::play_from`] from a source the page cannot name (a view's `send`, a part's panel): one holder for all of them.
    pub fn play(&mut self, name: &str, record: &Record, phase: Phase) -> Result<Played, PlayError> {
        self.play_from(name, record, phase, Source::Other)
    }

    /// [`Player::play`], delivering the record to the Control's input only when `deliver` (a device gesture's end
    /// writes its last record, which was delivered when it arrived).
    fn play_with(
        &mut self,
        name: &str,
        record: &Record,
        phase: Phase,
        deliver: bool,
        source: Source,
    ) -> Result<Played, PlayError> {
        let Some(c) = self.controls.iter().find(|c| c.name == name) else {
            let names: Vec<&str> = self.controls.iter().map(|c| c.name.as_str()).collect();
            return Err(PlayError::NoControl(format!(
                "the page has no Control '{name}': its Controls are {}",
                if names.is_empty() {
                    "none".into()
                } else {
                    names.join(", ")
                }
            )));
        };
        c.judge(record)?;
        // a holder of a place another holds, or one that leaves while another remains, changes nothing the run is told
        let deliver = if deliver {
            self.downs.observe(c, record, source)
        } else {
            deliver
        };
        let to = c.target_of(record).map(str::to_owned);
        let literal = match &to {
            Some(_) => Some(literal_of(c, record).ok_or_else(|| {
                PlayError::NoValue(format!(
                    "the Control '{name}' writes its record's value back, and its record holds no value of the target's type"
                ))
            })?),
            None => None,
        };
        let input = c.input;
        let mut played = Played::default();
        if input && deliver {
            self.seams.deliver(name, record, phase);
            played.delivered = true;
        }
        let (Some(to), Some(lit)) = (to, literal) else {
            return Ok(played);
        };
        if let Some(p) = self.seams.write_problem(&to) {
            played.disabled = Some(p);
            return Ok(played);
        }
        match phase {
            Phase::Preview => {
                self.waiting.insert(to, lit);
            }
            Phase::Commit => {
                self.waiting.remove(&to);
                // a commit is the last word on the target: a device gesture it overtook must not settle over it
                self.gestures.remove(name);
                match self.seams.commit(&to, lit) {
                    Ok(()) => played.written = true,
                    Err(p) => played.disabled = Some(p),
                }
            }
        }
        Ok(played)
    }

    /// Plays a device's record, stamped with the device's time `at_ms` (the host's; the library has no
    /// clock). A Control with a target previews and opens a gesture that [`Player::settle`] commits
    /// once the device leaves it alone; one with none is delivered as a commit, as a click is.
    pub fn device(&mut self, name: &str, record: &Record, at_ms: f64) -> Result<Played, PlayError> {
        let has_target = self.control(name).is_some_and(|c| c.target_of(record).is_some());
        if !has_target {
            return self.play_from(name, record, Phase::Commit, Source::Device);
        }
        let played = self.play_from(name, record, Phase::Preview, Source::Device)?;
        self.gestures.insert(name.to_owned(), (record.clone(), at_ms));
        Ok(played)
    }

    /// Commits each device gesture idle for [`GESTURE_IDLE_MS`] by the frame's device time `now_ms`:
    /// its last record, once, one edit. The host calls it each frame while [`Player::gestures_open`].
    pub fn settle(&mut self, now_ms: f64) -> Vec<(String, Result<Played, PlayError>)> {
        let idle: Vec<String> = self
            .gestures
            .iter()
            .filter(|(_, (_, at))| now_ms - at >= GESTURE_IDLE_MS)
            .map(|(n, _)| n.clone())
            .collect();
        idle.into_iter()
            .filter_map(|n| {
                let (record, _) = self.gestures.remove(&n)?;
                // every record of the gesture was logged as it arrived, `device`'s previews: the end only writes
                let played = self.play_with(&n, &record, Phase::Commit, false, Source::Device);
                Some((n, played))
            })
            .collect()
    }

    /// Whether a device gesture waits to end: the host keeps its frames going while it does.
    pub fn gestures_open(&self) -> bool {
        !self.gestures.is_empty()
    }

    /// Previews what the Controls left waiting: the page calls it once a frame.
    pub fn flush(&mut self) {
        for (to, lit) in std::mem::take(&mut self.waiting) {
            self.seams.preview(&to, lit);
        }
    }

    /// Forgets the previews waiting and the device gestures in flight, logging nothing: the run moved under them.
    pub fn drop_previews(&mut self) {
        self.waiting.clear();
        self.gestures.clear();
    }
}

/// The literal a record writes to its target, of the target's own type: a number rounded to the Control's step and
/// held inside its range (`int` for an `int in` value, else `f64`), or the record's bool, text, member, vector or
/// points as they are (the judge has held them to the type); an optional target's `none` (`[control.auto]`).
pub fn literal_of(c: &Control, record: &Record) -> Option<Literal> {
    // `[control.auto]`: an optional target's `none`, sent as `none` or left out (a `send` of `.(value: none)`)
    let value = match record.get("value") {
        None if c.auto => return Some(Literal::None),
        v => v?,
    };
    match value {
        Field::Auto(_) => return Some(Literal::None),
        Field::Bool(b) => return Some(Literal::Bool(*b)),
        Field::Str(s) => return Some(Literal::Str(s.clone())),
        Field::Member(m) => return Some(Literal::Member(m.clone())),
        Field::Vec(v) => return Some(Literal::Vec(v.clone())),
        Field::Points(p) => return Some(Literal::Points(p.clone())),
        Field::Num(_) | Field::Int(_) => {}
    }
    let v = value.as_f64()?;
    let (mut lo, mut hi) = c.value_range().unzip();
    if let Some(i) = record.get("key").and_then(|k| match k {
        Field::Str(s) => c.instance(s),
        _ => None,
    }) {
        lo = i.min.or(lo);
        hi = i.max.or(hi);
    }
    let finite = |x: Option<f64>| x.filter(|n| n.is_finite());
    let x = round_number(v, c.step(), finite(lo), finite(hi));
    Some(match c.schema.field("value").map(|f| &f.ty) {
        Some(FieldTy::Int { .. }) => Literal::Int(x.round() as i64),
        _ => Literal::F64(x),
    })
}
