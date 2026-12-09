//! The run log and the run record, as data and as JSON: what a replay reads. Values stay in their
//! JSON form (bench-rt's, `bench_eval::json`), so a log reads without the program that wrote it.

use crate::seconds::Seconds;
use wb_base::{Value, canonical};

/// What an input does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    /// One record on an event input (`[port.events]`); a union port's case by the case's name
    /// (`[port.union]`).
    Event,
    /// A value input's value from its stamp on (`[port.value]`).
    Value,
    /// A top-level param's value from its stamp on (`[param.id]`).
    Param,
    /// A new entry text for the Program, whole, as the input's value (a string): the Program is
    /// built again from it between instants (retired JS run's `rebuild` input, for one Program).
    Rebuild,
    /// A display frame (`name` empty; the value `null`, or `{"wall": <seconds>}` for a frame the catch-up
    /// cap held back): a `.frame` Program in a display run steps at each (`Pacing::Display`).
    Frame,
}

impl InputKind {
    pub fn as_str(self) -> &'static str {
        match self {
            InputKind::Rebuild => "rebuild",
            InputKind::Frame => "frame",
            InputKind::Event => "event",
            InputKind::Value => "value",
            InputKind::Param => "param",
        }
    }

    pub fn parse(s: &str) -> Option<InputKind> {
        Some(match s {
            "event" => InputKind::Event,
            "value" => InputKind::Value,
            "param" => InputKind::Param,
            "rebuild" => InputKind::Rebuild,
            "frame" => InputKind::Frame,
            _ => return None,
        })
    }
}

/// Where an input stands in what a person did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// What a person did, or what a run logged on its own: it counts.
    #[default]
    Commit,
    /// A rebuild a gesture logged on the way (a drag's move before its release): the drag's commit is the
    /// person's input, and the count skips this one.
    Preview,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Commit => "commit",
            Phase::Preview => "preview",
        }
    }

    pub fn parse(s: &str) -> Option<Phase> {
        Some(match s {
            "commit" => Phase::Commit,
            "preview" => Phase::Preview,
            _ => return None,
        })
    }
}

/// What a person did up to `t`: the log's entries stamped at or before it, a gesture's previews apart.
pub fn committed_through(log: &[Input], t: Seconds) -> usize {
    log.iter().filter(|i| i.t <= t && i.phase == Phase::Commit).count()
}

/// One outside input: stamped, named, with its value as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub t: Seconds,
    pub kind: InputKind,
    /// The event input (or a union port's case), the value input, or the param.
    pub name: String,
    pub value: Value,
    /// A gesture's preview or what counts; a record that lacks it reads as a commit.
    pub phase: Phase,
}

impl Input {
    /// This input in `phase`.
    pub fn with_phase(self, phase: Phase) -> Input {
        Input { phase, ..self }
    }

    pub fn event(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Event,
            name: name.to_string(),
            value,
            phase: Phase::Commit,
        }
    }
    pub fn value(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Value,
            name: name.to_string(),
            value,
            phase: Phase::Commit,
        }
    }
    /// A display frame at `t`; `capped` is the wall time of the frames merged into one the catch-up cap
    /// held back (a slowdown), `None` for a frame at the pace of the display.
    pub fn frame(t: Seconds, capped: Option<f64>) -> Input {
        Input {
            t,
            kind: InputKind::Frame,
            name: String::new(),
            value: capped.map_or(Value::Null, |w| Value::object([("wall", Value::Number(w))])),
            phase: Phase::Commit,
        }
    }
    /// A rebuild of the Program from `text`, the whole entry file, from `t` on.
    pub fn rebuild(t: Seconds, text: &str) -> Input {
        Input {
            t,
            kind: InputKind::Rebuild,
            name: String::new(),
            value: Value::string(text),
            phase: Phase::Commit,
        }
    }
    /// A rebuild from `text` against the files of package version `version` (the host names them; the
    /// empty version is the files the run started with, as `rebuild`'s).
    pub fn rebuild_in(t: Seconds, version: &str, text: &str) -> Input {
        Input {
            name: version.to_string(),
            ..Input::rebuild(t, text)
        }
    }
    pub fn param(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Param,
            name: name.to_string(),
            value,
            phase: Phase::Commit,
        }
    }

    /// The entry's JSON: a commit writes no `phase`, so a record written before phases and one with only commits
    /// are the same bytes.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("T", Value::string(self.t.text())),
            ("kind", Value::string(self.kind.as_str())),
            ("name", Value::string(self.name.clone())),
            ("value", self.value.clone()),
        ];
        if self.phase != Phase::Commit {
            fields.push(("phase", Value::string(self.phase.as_str())));
        }
        Value::object(fields)
    }

    pub fn from_json(j: &Value, at: &str) -> Result<Input, String> {
        let text = |k: &str| {
            j.get(k)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{at}.{k}: expected a string"))
        };
        Ok(Input {
            t: Seconds::parse(text("T")?).ok_or_else(|| format!("{at}.T: expected \"<n>/<d>\""))?,
            kind: InputKind::parse(text("kind")?)
                .ok_or_else(|| format!("{at}.kind: expected event, value, param, rebuild or frame"))?,
            name: text("name")?.to_string(),
            value: j.get("value").cloned().unwrap_or(Value::Null),
            phase: match j.get("phase") {
                None | Some(Value::Null) => Phase::Commit,
                Some(v) => v
                    .as_str()
                    .and_then(Phase::parse)
                    .ok_or_else(|| format!("{at}.phase: expected commit or preview"))?,
            },
        })
    }
}

/// Everything a run is a function of besides the checked program: the Program, the seed and the
/// inputs in the order they were logged.
#[derive(Clone, Debug, PartialEq)]
pub struct RunLog {
    pub program: String,
    pub seed: u32,
    pub inputs: Vec<Input>,
}

/// The `format` field of a log's and a record's JSON.
pub const LOG_FORMAT: &str = "wb-run-log";
pub const RECORD_FORMAT: &str = "wb-run-record";

impl RunLog {
    pub fn to_json(&self) -> Value {
        Value::object([
            ("format", Value::string(LOG_FORMAT)),
            ("program", Value::string(self.program.clone())),
            ("seed", Value::Number(f64::from(self.seed))),
            ("inputs", Value::Array(self.inputs.iter().map(Input::to_json).collect())),
        ])
    }

    pub fn from_json(j: &Value) -> Result<RunLog, String> {
        if j.get("format").and_then(Value::as_str) != Some(LOG_FORMAT) {
            return Err(format!("$.format: expected \"{LOG_FORMAT}\""));
        }
        let program = j
            .get("program")
            .and_then(Value::as_str)
            .ok_or("$.program: expected a string")?
            .to_string();
        let seed = j
            .get("seed")
            .and_then(Value::as_f64)
            .filter(|s| s.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(s))
            .ok_or("$.seed: expected a whole number from 0 to 2^32 - 1")? as u32;
        let inputs = j
            .get("inputs")
            .and_then(Value::as_array)
            .ok_or("$.inputs: expected an array")?
            .iter()
            .enumerate()
            .map(|(i, x)| Input::from_json(x, &format!("$.inputs[{i}]")))
            .collect::<Result<_, _>>()?;
        Ok(RunLog { program, seed, inputs })
    }
}

/// One instant that stepped: its stamp, the sha256 of the state after it (bench-rt's canonical
/// binary form) and the log's inputs applied at it, by their place in the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepHash {
    pub t: Seconds,
    pub hash: [u8; 32],
    pub inputs: Vec<usize>,
}

/// What a replay compares: the log, the hash of `init`'s state and of each step's, where the run
/// stood, and where it stopped if a hook trapped.
#[derive(Clone, Debug, PartialEq)]
pub struct RunRecord {
    pub log: RunLog,
    /// How time passed, and the catch-up cap of a display run: a replay needs both.
    pub pacing: crate::run::Pacing,
    pub catch_up: Seconds,
    pub init: [u8; 32],
    /// The hash of the state each landed rebuild's `init` made, in order (a rebuild that changed
    /// nothing or failed makes none): a rebuild whose `init` alone differs, with no step after
    /// it, shows only here. `None` is a record written before the marks; it is not compared.
    pub rebuild_inits: Option<Vec<[u8; 32]>>,
    pub hashes: Vec<StepHash>,
    pub t: Seconds,
    pub stopped: Option<Seconds>,
}

pub fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

impl RunRecord {
    pub fn to_json(&self) -> Value {
        Value::object([
            ("format", Value::string(RECORD_FORMAT)),
            ("log", self.log.to_json()),
            ("pacing", Value::string(self.pacing.as_str())),
            ("catchUp", Value::string(self.catch_up.text())),
            ("init", Value::string(hex(&self.init))),
            (
                "rebuildInits",
                self.rebuild_inits.as_ref().map_or(Value::Null, |marks| {
                    Value::Array(marks.iter().map(|h| Value::string(hex(h))).collect())
                }),
            ),
            (
                "hashes",
                Value::Array(
                    self.hashes
                        .iter()
                        .map(|h| {
                            Value::object([
                                ("T", Value::string(h.t.text())),
                                ("hash", Value::string(hex(&h.hash))),
                                (
                                    "inputs",
                                    Value::Array(h.inputs.iter().map(|&i| Value::Number(i as f64)).collect()),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("T", Value::string(self.t.text())),
            ("stopped", self.stopped.map_or(Value::Null, |t| Value::string(t.text()))),
        ])
    }

    /// The record as canonical JSON text, a newline after it.
    pub fn to_text(&self) -> String {
        canonical(&self.to_json()) + "\n"
    }

    pub fn from_json(j: &Value) -> Result<RunRecord, String> {
        if j.get("format").and_then(Value::as_str) != Some(RECORD_FORMAT) {
            return Err(format!("$.format: expected \"{RECORD_FORMAT}\""));
        }
        let log = RunLog::from_json(j.get("log").ok_or("$.log: missing")?)?;
        let pacing = match j.get("pacing") {
            None | Some(Value::Null) => crate::run::Pacing::Nominal,
            Some(v) => v
                .as_str()
                .and_then(crate::run::Pacing::parse)
                .ok_or("$.pacing: expected nominal, display or none")?,
        };
        let catch_up = match j.get("catchUp") {
            None | Some(Value::Null) => Seconds::new(1, 15).unwrap_or(Seconds::MILLI),
            v => v
                .and_then(Value::as_str)
                .and_then(Seconds::parse)
                .ok_or("$.catchUp: expected \"<n>/<d>\"")?,
        };
        let hash_at = |v: Option<&Value>, at: &str| {
            v.and_then(Value::as_str)
                .and_then(unhex)
                .ok_or_else(|| format!("{at}: expected 64 hex digits"))
        };
        let time_at = |v: Option<&Value>, at: &str| {
            v.and_then(Value::as_str)
                .and_then(Seconds::parse)
                .ok_or_else(|| format!("{at}: expected \"<n>/<d>\""))
        };
        let mut hashes = Vec::new();
        for (i, h) in j
            .get("hashes")
            .and_then(Value::as_array)
            .ok_or("$.hashes: expected an array")?
            .iter()
            .enumerate()
        {
            let at = format!("$.hashes[{i}]");
            let inputs = h
                .get("inputs")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{at}.inputs: expected an array"))?
                .iter()
                .map(|x| {
                    x.as_f64()
                        .filter(|n| n.fract() == 0.0 && *n >= 0.0)
                        .map(|n| n as usize)
                        .ok_or_else(|| format!("{at}.inputs: expected whole numbers"))
                })
                .collect::<Result<_, _>>()?;
            hashes.push(StepHash {
                t: time_at(h.get("T"), &format!("{at}.T"))?,
                hash: hash_at(h.get("hash"), &format!("{at}.hash"))?,
                inputs,
            });
        }
        let stopped = match j.get("stopped") {
            None | Some(Value::Null) => None,
            v => Some(time_at(v, "$.stopped")?),
        };
        let rebuild_inits = match j.get("rebuildInits") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_array()
                    .ok_or("$.rebuildInits: expected an array")?
                    .iter()
                    .enumerate()
                    .map(|(i, x)| hash_at(Some(x), &format!("$.rebuildInits[{i}]")))
                    .collect::<Result<_, _>>()?,
            ),
        };
        Ok(RunRecord {
            log,
            pacing,
            catch_up,
            init: hash_at(j.get("init"), "$.init")?,
            rebuild_inits,
            hashes,
            t: time_at(j.get("T"), "$.T")?,
            stopped,
        })
    }
}
