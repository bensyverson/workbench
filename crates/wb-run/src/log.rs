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
}

impl InputKind {
    pub fn as_str(self) -> &'static str {
        match self {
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
            _ => return None,
        })
    }
}

/// One outside input: stamped, named, with its value as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub t: Seconds,
    pub kind: InputKind,
    /// The event input (or a union port's case), the value input, or the param.
    pub name: String,
    pub value: Value,
}

impl Input {
    pub fn event(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Event,
            name: name.to_string(),
            value,
        }
    }
    pub fn value(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Value,
            name: name.to_string(),
            value,
        }
    }
    pub fn param(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Param,
            name: name.to_string(),
            value,
        }
    }

    fn to_json(&self) -> Value {
        Value::object([
            ("T", Value::string(self.t.text())),
            ("kind", Value::string(self.kind.as_str())),
            ("name", Value::string(self.name.clone())),
            ("value", self.value.clone()),
        ])
    }

    fn from_json(j: &Value, at: &str) -> Result<Input, String> {
        let text = |k: &str| {
            j.get(k)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{at}.{k}: expected a string"))
        };
        Ok(Input {
            t: Seconds::parse(text("T")?).ok_or_else(|| format!("{at}.T: expected \"<n>/<d>\""))?,
            kind: InputKind::parse(text("kind")?)
                .ok_or_else(|| format!("{at}.kind: expected event, value or param"))?,
            name: text("name")?.to_string(),
            value: j.get("value").cloned().unwrap_or(Value::Null),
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
    pub init: [u8; 32],
    pub hashes: Vec<StepHash>,
    pub t: Seconds,
    pub stopped: Option<Seconds>,
}

pub fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<[u8; 32]> {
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
            ("init", Value::string(hex(&self.init))),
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
        Ok(RunRecord {
            log,
            init: hash_at(j.get("init"), "$.init")?,
            hashes,
            t: time_at(j.get("T"), "$.T")?,
            stopped,
        })
    }
}
