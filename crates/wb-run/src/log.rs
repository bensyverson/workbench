//! The run log and the run record, as data and as JSON: what a replay reads. Values stay in their
//! JSON form (bench-rt's, `bench_eval::json`), so a log reads without the program that wrote it.

use crate::seconds::Seconds;
use crate::text::Text;
use std::collections::BTreeMap;
use wb_base::{Value, canonical, sha256};

/// The top-level params of a build by name, each as the number it holds.
pub type Params = BTreeMap<String, f64>;

pub(crate) fn params_to_json(p: &Params) -> Value {
    Value::object(p.iter().map(|(n, x)| (n.as_str(), Value::Number(*x))))
}

pub(crate) fn params_from_json(v: &Value, at: &str) -> Result<Params, String> {
    let Value::Object(fields) = v else {
        return Err(format!("{at}: expected an object of numbers"));
    };
    fields
        .iter()
        .map(|(n, x)| {
            x.as_f64()
                .map(|x| (n.clone(), x))
                .ok_or_else(|| format!("{at}.{n}: expected a number"))
        })
        .collect()
}

/// The sha256 of the canonical JSON of `p`: the mark a landed rebuild leaves for the params it put
/// in force.
pub(crate) fn params_hash(p: &Params) -> [u8; 32] {
    sha256(canonical(&params_to_json(p)).as_bytes())
}

/// The first difference between the params a replay started with and the record's, as a sentence
/// naming the param and both values; `None` when they agree.
pub(crate) fn param_difference(replay: &Params, record: &Params) -> Option<String> {
    let num = |x: f64| canonical(&Value::Number(x));
    for (n, x) in replay {
        match record.get(n) {
            None => return Some(format!("the replay has a param `{n}` the record lacks")),
            Some(y) if y.to_bits() != x.to_bits() => {
                return Some(format!(
                    "the param `{n}` is {} in the replay and {} in the record",
                    num(*x),
                    num(*y)
                ));
            }
            Some(_) => {}
        }
    }
    record
        .keys()
        .find(|n| !replay.contains_key(*n))
        .map(|n| format!("the record has a param `{n}` the replay lacks"))
}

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
    /// A value for one place in the Program's builder from its stamp on (`[control.to]`): what a host with no text to
    /// edit logs where the page rebuilds. `name` is the place's address without the Program's name.
    Target,
    /// A new entry text for the Program, whole, as the input's value (a string): the Program is
    /// built again from it between instants (the retired JS run module's `rebuild` input, for one Program).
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
            InputKind::Target => "target",
        }
    }

    pub fn parse(s: &str) -> Option<InputKind> {
        Some(match s {
            "event" => InputKind::Event,
            "value" => InputKind::Value,
            "param" => InputKind::Param,
            "target" => InputKind::Target,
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
    /// The event input (or a union port's case), the value input, the param, or a target's address.
    pub name: String,
    /// What the input carries: JSON, or a rebuild's entry text held shared.
    pub payload: Payload,
    /// A gesture's preview or what counts; a record that lacks it reads as a commit.
    pub phase: Phase,
    /// The picks a rebuild's fresh `init` forgot that the live page put back unlogged (`LiveBench::replay_picks`),
    /// each by the address it was put back at; a replay puts them back once the rebuild lands (leaf `7CcCLY`). A
    /// rebuild's only, so the log holds no input a replay logs itself, and a record written before the field reads
    /// without it.
    pub replayed: Vec<(String, Value)>,
    /// What a host that remembers what it handed over is to make of an outcome. The host's alone (bench/HOST.md
    /// `[host.outcome]`); a record does not write it.
    pub told: Told,
}

/// Which request an outcome speaks for, to a host that remembers those it handed over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Told {
    /// One it may have handed over, told for the first time (and every input that is no outcome).
    #[default]
    First,
    /// A write that was never handed over: it answers nothing remembered.
    Unsent,
    /// An outcome a branch logged again: it answered its request before, and answers no other now.
    Again,
}

/// What an input carries. A rebuild's text is held once however many logs, plans and builds carry the input; the
/// record writes it as the entry's `value`, a string, whole.
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Value(Value),
    Text(Text),
}

impl Input {
    /// A rebuild's entry text, made; `None` for any other input.
    pub fn rebuild_source(&self) -> Option<std::borrow::Cow<'_, str>> {
        self.text().map(Text::get)
    }

    /// A rebuild's entry text, shared; `None` for any other input.
    pub fn text(&self) -> Option<&Text> {
        match &self.payload {
            Payload::Text(t) => Some(t),
            Payload::Value(_) => None,
        }
    }

    /// The input's value as the record writes it: a rebuild's text is the string.
    pub fn json_value(&self) -> std::borrow::Cow<'_, Value> {
        match &self.payload {
            Payload::Value(v) => std::borrow::Cow::Borrowed(v),
            Payload::Text(t) => std::borrow::Cow::Owned(Value::string(t.get())),
        }
    }

    /// This input in `phase`.
    pub fn with_phase(self, phase: Phase) -> Input {
        Input { phase, ..self }
    }

    pub fn event(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Event,
            name: name.to_string(),
            payload: Payload::Value(value),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }
    pub fn value(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Value,
            name: name.to_string(),
            payload: Payload::Value(value),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }
    /// A display frame at `t`; `capped` is the wall time of the frames merged into one the catch-up cap
    /// held back (a slowdown), `None` for a frame at the pace of the display.
    pub fn frame(t: Seconds, capped: Option<f64>) -> Input {
        Input {
            t,
            kind: InputKind::Frame,
            name: String::new(),
            payload: Payload::Value(capped.map_or(Value::Null, |w| Value::object([("wall", Value::Number(w))]))),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }
    /// A rebuild of the Program from `text`, the whole entry file, from `t` on.
    pub fn rebuild(t: Seconds, text: &str) -> Input {
        Input::rebuild_text(t, "", Text::new(text))
    }
    /// A rebuild from `text`, held already, against package version `version`.
    pub fn rebuild_text(t: Seconds, version: &str, text: Text) -> Input {
        Input {
            t,
            kind: InputKind::Rebuild,
            name: version.to_string(),
            payload: Payload::Text(text),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }
    /// A rebuild from `text` against the files of package version `version` (the host names them; the
    /// empty version is the files the run started with, as `rebuild`'s).
    pub fn rebuild_in(t: Seconds, version: &str, text: &str) -> Input {
        Input::rebuild_text(t, version, Text::new(text))
    }
    pub fn param(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Param,
            name: name.to_string(),
            payload: Payload::Value(value),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }

    /// The builder's value at the address `name` from `t` on, as bench-rt's JSON of the place's type.
    pub fn target(t: Seconds, name: &str, value: Value) -> Input {
        Input {
            t,
            kind: InputKind::Target,
            name: name.to_string(),
            payload: Payload::Value(value),
            phase: Phase::Commit,
            replayed: Vec::new(),
            told: Told::First,
        }
    }

    /// The entry's JSON: a commit writes no `phase`, so a record written before phases and one with only commits
    /// are the same bytes.
    pub(crate) fn to_json(&self) -> Value {
        let mut fields = vec![
            ("T", Value::string(self.t.text())),
            ("kind", Value::string(self.kind.as_str())),
            ("name", Value::string(self.name.clone())),
            ("value", self.json_value().into_owned()),
        ];
        if self.phase != Phase::Commit {
            fields.push(("phase", Value::string(self.phase.as_str())));
        }
        // a rebuild writes `replayed` only when it carries any, so a record written before the field writes back the
        // same bytes
        if !self.replayed.is_empty() {
            fields.push((
                "replayed",
                Value::Array(
                    self.replayed
                        .iter()
                        .map(|(name, value)| {
                            Value::object([("input", Value::string(name.clone())), ("value", value.clone())])
                        })
                        .collect(),
                ),
            ));
        }
        Value::object(fields)
    }

    pub fn from_json(j: &Value, at: &str) -> Result<Input, String> {
        let text = |k: &str| {
            j.get(k)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("{at}.{k}: expected a string"))
        };
        let kind = InputKind::parse(text("kind")?)
            .ok_or_else(|| format!("{at}.kind: expected event, value, param, target, rebuild or frame"))?;
        let value = j.get("value").cloned().unwrap_or(Value::Null);
        // a rebuild's text is held shared, not as the value
        let payload = match (kind, value.as_str()) {
            (InputKind::Rebuild, Some(s)) => Payload::Text(Text::new(s)),
            _ => Payload::Value(value),
        };
        let replayed = match j.get("replayed") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .enumerate()
                .map(|(k, item)| {
                    let at = format!("{at}.replayed[{k}]");
                    let name = item
                        .get("input")
                        .and_then(Value::as_str)
                        .ok_or_else(|| format!("{at}.input: expected a string"))?;
                    let value = item.get("value").ok_or_else(|| format!("{at}.value: missing"))?.clone();
                    Ok((name.to_string(), value))
                })
                .collect::<Result<Vec<_>, String>>()?,
            Some(_) => return Err(format!("{at}.replayed: expected an array")),
        };
        Ok(Input {
            t: Seconds::parse(text("T")?).ok_or_else(|| format!("{at}.T: expected \"<n>/<d>\""))?,
            kind,
            name: text("name")?.to_string(),
            payload,
            phase: match j.get("phase") {
                None | Some(Value::Null) => Phase::Commit,
                Some(v) => v
                    .as_str()
                    .and_then(Phase::parse)
                    .ok_or_else(|| format!("{at}.phase: expected commit or preview"))?,
            },
            replayed,
            told: Told::First,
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
/// binary form) when the run kept one, and the log's inputs applied at it, by their place in the log.
/// A step keeps its instant and inputs always; the hash is kept at checkpoints, rebuilds, a stop and
/// the end (`HashEvery`), so a record's list is sparse and a replay compares wherever it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepHash {
    pub t: Seconds,
    pub hash: Option<[u8; 32]>,
    pub inputs: Vec<usize>,
}

/// How often a run hashes its state (the record's `hashEvery`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HashEvery {
    /// After every step: the parity suite, the goldens and `wb play` (a hash is about 8 ms on a 1 MB state).
    #[default]
    Step,
    /// At each checkpoint, each rebuild, a stop and the end: the page.
    Checkpoints,
    /// At each rebuild, a stop and the end only.
    End,
}

impl HashEvery {
    pub fn as_str(self) -> &'static str {
        match self {
            HashEvery::Step => "step",
            HashEvery::Checkpoints => "checkpoints",
            HashEvery::End => "end",
        }
    }

    pub fn parse(s: &str) -> Option<HashEvery> {
        match s {
            "step" => Some(HashEvery::Step),
            "checkpoints" => Some(HashEvery::Checkpoints),
            "end" => Some(HashEvery::End),
            _ => None,
        }
    }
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
    /// The params in force at the start, by name, before any input: what the run's first build had.
    /// A param no state hook reads moves no hash, so only these show that a replay's Program has
    /// another default. `None` is a record written before them; it is not compared.
    pub params: Option<Params>,
    /// The sha256 of the params in force after each landed rebuild (`rebuild_inits`' order): a
    /// rebuild that read package files the replaying folder changed shows only here. Absent when
    /// no rebuild landed, and in a record written before it; not compared then.
    pub rebuild_params: Option<Vec<[u8; 32]>>,
    /// How the run hashed. Not written for `Step`, so a record written before it writes back as it
    /// was; a step that kept no hash is the entry's own sign.
    pub hash_every: HashEvery,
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
    /// The record's JSON. A key that carries nothing is left out (`rebuildInits` of a record that has
    /// none, `rebuildParams` of a run with no landed rebuild), so a record written before a key
    /// writes back as it was.
    pub fn to_json(&self) -> Value {
        let marks = |h: &[[u8; 32]]| Value::Array(h.iter().map(|h| Value::string(hex(h))).collect());
        let mut fields = vec![
            ("format", Value::string(RECORD_FORMAT)),
            ("log", self.log.to_json()),
            ("pacing", Value::string(self.pacing.as_str())),
            ("catchUp", Value::string(self.catch_up.text())),
            ("init", Value::string(hex(&self.init))),
            (
                "hashes",
                Value::Array(
                    self.hashes
                        .iter()
                        .map(|h| {
                            let inputs = Value::Array(h.inputs.iter().map(|&i| Value::Number(i as f64)).collect());
                            let mut f = vec![("T", Value::string(h.t.text())), ("inputs", inputs)];
                            if let Some(x) = &h.hash {
                                f.push(("hash", Value::string(hex(x))));
                            }
                            Value::object(f)
                        })
                        .collect(),
                ),
            ),
            ("T", Value::string(self.t.text())),
            ("stopped", self.stopped.map_or(Value::Null, |t| Value::string(t.text()))),
        ];
        if self.hash_every != HashEvery::Step {
            fields.push(("hashEvery", Value::string(self.hash_every.as_str())));
        }
        if let Some(m) = &self.rebuild_inits {
            fields.push(("rebuildInits", marks(m)));
        }
        if let Some(p) = &self.params {
            fields.push(("params", params_to_json(p)));
        }
        if let Some(b) = crate::blobs::to_json(&self.log.inputs) {
            fields.push(("blobs", b));
        }
        if let Some(m) = self.rebuild_params.as_ref().filter(|m| !m.is_empty()) {
            fields.push(("rebuildParams", marks(m)));
        }
        Value::object(fields)
    }

    /// [`to_text`](Self::to_text) for a file that is to be read back: refused, with why (N028), when its blobs pass a
    /// cap (bench/HOST.md `[host.blob-cap]`).
    pub fn file_text(&self) -> Result<String, String> {
        self.file_text_within(crate::blobs::BlobCaps::DEFAULT)
    }

    /// [`file_text`](Self::file_text) under `caps`.
    pub fn file_text_within(&self, caps: crate::blobs::BlobCaps) -> Result<String, String> {
        match crate::blobs::record_refusal(&self.log.inputs, caps) {
            Some(why) => Err(why),
            None => Ok(self.to_text()),
        }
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
        crate::blobs::read_json(j.get("blobs"))?;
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
        let hash_every = match j.get("hashEvery") {
            None | Some(Value::Null) => HashEvery::Step,
            Some(v) => v
                .as_str()
                .and_then(HashEvery::parse)
                .ok_or("$.hashEvery: expected step, checkpoints or end")?,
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
                hash: match h.get("hash") {
                    // only a sparse record may leave a step's hash out; a per-step one is damaged without it
                    None | Some(Value::Null) if hash_every != HashEvery::Step => None,
                    v => Some(hash_at(v, &format!("{at}.hash"))?),
                },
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
        let rebuild_params = match j.get("rebuildParams") {
            None | Some(Value::Null) => None,
            Some(v) => Some(
                v.as_array()
                    .ok_or("$.rebuildParams: expected an array")?
                    .iter()
                    .enumerate()
                    .map(|(i, x)| hash_at(Some(x), &format!("$.rebuildParams[{i}]")))
                    .collect::<Result<_, _>>()?,
            ),
        };
        let params = match j.get("params") {
            None | Some(Value::Null) => None,
            Some(v) => Some(params_from_json(v, "$.params")?),
        };
        Ok(RunRecord {
            log,
            pacing,
            catch_up,
            hash_every,
            init: hash_at(j.get("init"), "$.init")?,
            rebuild_inits,
            params,
            rebuild_params,
            hashes,
            t: time_at(j.get("T"), "$.T")?,
            stopped,
        })
    }
}
