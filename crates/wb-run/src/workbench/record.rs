//! A composed run's record, as data and as JSON: what a replay of a workbench reads.

use crate::log::{HashEvery, Input, Params, hex, params_from_json, params_to_json, unhex};
use crate::run::Pacing;
use crate::seconds::Seconds;
use std::collections::BTreeMap;
use wb_base::{Value, canonical};

/// The `format` field of a workbench record's JSON.
pub const WORKBENCH_RECORD_FORMAT: &str = "wb-workbench-record";

/// One instant at which some part stepped: its stamp, and each part that stepped with the hash of
/// its state after the step (when the run kept one, `HashEvery`), in the order they stepped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstantHash {
    pub t: Seconds,
    pub parts: Vec<PartHash>,
}

/// A part that stepped, and its state's hash after the step when the run kept one.
pub type PartHash = (String, Option<[u8; 32]>);

/// The package files a rebuild of the log names by version (`Input::rebuild_in`): each file that
/// differs from those the run opened with, by its path (`<package>/<path in the package>`), and its
/// text. A replay builds the version from them over its own package files, so a record carries what
/// it rebuilt on, as a rebuild input carries the entry text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordVersion {
    pub version: String,
    pub files: Vec<(String, String)>,
}

/// What a replay compares: the log (inputs addressed `<part>.<input>` or `<slider>`, in the order
/// logged), the seed, each part's `init` hash, every instant's part hashes, where each stopped part
/// stopped, and the T the run reached; and the package files' versions its rebuilds name.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchRecord {
    pub workbench: String,
    pub seed: u32,
    /// `Nominal` under `.display` (headless), `None` under `.none`.
    pub pacing: Pacing,
    pub inputs: Vec<Input>,
    pub init: Vec<(String, [u8; 32])>,
    /// How the parts hashed; not written for `Step`, as `RunRecord`'s.
    pub hash_every: HashEvery,
    pub instants: Vec<InstantHash>,
    pub stopped: Vec<(String, Seconds)>,
    pub t: Seconds,
    /// Each part's params at the start, by name, as its first build had them (`RunRecord::params`'
    /// reason); `None` is a record written before them, not compared.
    pub params: Option<BTreeMap<String, Params>>,
    /// Left out of the JSON when empty, so a record with no package edit reads as it always has.
    pub versions: Vec<RecordVersion>,
    /// `rebuildCrossing`: the outputs of a rebuilt part crossed its wires at the rebuild. Written only when true
    /// (a run that rebuilt); a record without it replays with them held until the part next steps.
    pub rebuild_crossing: bool,
}

fn s(x: &str) -> Value {
    Value::string(x)
}

fn pair(part: &str, h: &[u8; 32]) -> Value {
    Value::Array(vec![s(part), s(&hex(h))])
}

/// A part's entry in an instant: `[part, hash]`, or `[part]` when the run kept no hash at the step.
fn entry(part: &str, h: &Option<[u8; 32]>) -> Value {
    match h {
        Some(h) => pair(part, h),
        None => Value::Array(vec![s(part)]),
    }
}

impl WorkbenchRecord {
    pub fn to_json(&self) -> Value {
        let mut out = Value::object([
            ("format", s(WORKBENCH_RECORD_FORMAT)),
            ("workbench", s(&self.workbench)),
            ("seed", Value::Number(f64::from(self.seed))),
            ("pacing", s(self.pacing.as_str())),
            ("inputs", Value::Array(self.inputs.iter().map(Input::to_json).collect())),
            (
                "init",
                Value::Array(self.init.iter().map(|(p, h)| pair(p, h)).collect()),
            ),
            (
                "instants",
                Value::Array(
                    self.instants
                        .iter()
                        .map(|i| {
                            Value::object([
                                ("T", s(&i.t.text())),
                                (
                                    "parts",
                                    Value::Array(i.parts.iter().map(|(p, h)| entry(p, h)).collect()),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "stopped",
                Value::Array(
                    self.stopped
                        .iter()
                        .map(|(p, t)| Value::Array(vec![s(p), s(&t.text())]))
                        .collect(),
                ),
            ),
            ("T", s(&self.t.text())),
        ]);
        if let (Value::Object(fields), true) = (&mut out, self.hash_every != HashEvery::Step) {
            fields.insert("hashEvery".to_owned(), s(self.hash_every.as_str()));
        }
        if let (Value::Object(fields), Some(params)) = (&mut out, &self.params) {
            let parts = params.iter().map(|(p, x)| (p.as_str(), params_to_json(x)));
            fields.insert("params".to_owned(), Value::object(parts));
        }
        if let (Value::Object(fields), false) = (&mut out, self.versions.is_empty()) {
            let versions = self.versions.iter().map(|v| {
                let files = v.files.iter().map(|(path, text)| Value::Array(vec![s(path), s(text)]));
                Value::object([("version", s(&v.version)), ("files", Value::Array(files.collect()))])
            });
            fields.insert("versions".to_owned(), Value::Array(versions.collect()));
        }
        if let (Value::Object(fields), true) = (&mut out, self.rebuild_crossing) {
            fields.insert("rebuildCrossing".to_owned(), Value::Bool(true));
        }
        if let (Value::Object(fields), Some(blobs)) = (&mut out, crate::blobs::to_json(&self.inputs)) {
            fields.insert("blobs".to_owned(), blobs);
        }
        out
    }

    /// [`to_text`](Self::to_text) for a file that is to be read back: refused, with why (N028), when its blobs pass a
    /// cap (bench/HOST.md `[host.blob-cap]`).
    pub fn file_text(&self) -> Result<String, String> {
        self.file_text_within(crate::blobs::BlobCaps::DEFAULT)
    }

    /// [`file_text`](Self::file_text) under `caps`.
    pub fn file_text_within(&self, caps: crate::blobs::BlobCaps) -> Result<String, String> {
        match crate::blobs::record_refusal(&self.inputs, caps) {
            Some(why) => Err(why),
            None => Ok(self.to_text()),
        }
    }

    /// The record as canonical JSON text, a newline after it.
    pub fn to_text(&self) -> String {
        canonical(&self.to_json()) + "\n"
    }

    pub fn from_json(j: &Value) -> Result<WorkbenchRecord, String> {
        if j.get("format").and_then(Value::as_str) != Some(WORKBENCH_RECORD_FORMAT) {
            return Err(format!("$.format: expected \"{WORKBENCH_RECORD_FORMAT}\""));
        }
        let text = |v: Option<&Value>, at: &str| -> Result<String, String> {
            v.and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("{at}: expected a string"))
        };
        let time = |v: Option<&Value>, at: &str| -> Result<Seconds, String> {
            v.and_then(Value::as_str)
                .and_then(Seconds::parse)
                .ok_or_else(|| format!("{at}: expected \"<n>/<d>\""))
        };
        let array = |v: Option<&Value>, at: &str| -> Result<Vec<Value>, String> {
            v.and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .ok_or_else(|| format!("{at}: expected an array"))
        };
        let pairs = |v: &Value, at: &str| -> Result<Vec<(String, [u8; 32])>, String> {
            array(Some(v), at)?
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let at = format!("{at}[{i}]");
                    let p = x
                        .as_array()
                        .filter(|p| p.len() == 2)
                        .ok_or(format!("{at}: expected [part, hash]"))?;
                    let h = p[1]
                        .as_str()
                        .and_then(unhex)
                        .ok_or(format!("{at}: expected 64 hex digits"))?;
                    Ok((text(p.first(), &at)?, h))
                })
                .collect()
        };
        let hash_every = match j.get("hashEvery") {
            None | Some(Value::Null) => HashEvery::Step,
            Some(v) => v
                .as_str()
                .and_then(HashEvery::parse)
                .ok_or("$.hashEvery: expected step, checkpoints or end")?,
        };
        // an instant's parts: `[part, hash]`, or `[part]` (or a null hash) where the run kept none
        let entries = |v: &Value, at: &str| -> Result<Vec<PartHash>, String> {
            array(Some(v), at)?
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let at = format!("{at}[{i}]");
                    let p = x
                        .as_array()
                        .filter(|p| matches!(p.len(), 1 | 2))
                        .ok_or(format!("{at}: expected [part, hash]"))?;
                    let h = match p.get(1) {
                        // only a sparse record may leave a hash out; a per-step one is damaged without it
                        None | Some(Value::Null) if hash_every != HashEvery::Step => None,
                        None | Some(Value::Null) => return Err(format!("{at}: expected a hash (`hashEvery` is step)")),
                        Some(h) => Some(
                            h.as_str()
                                .and_then(unhex)
                                .ok_or(format!("{at}: expected 64 hex digits"))?,
                        ),
                    };
                    Ok((text(p.first(), &at)?, h))
                })
                .collect()
        };
        let seed = j
            .get("seed")
            .and_then(Value::as_f64)
            .filter(|s| s.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(s))
            .ok_or("$.seed: expected a whole number from 0 to 2^32 - 1")? as u32;
        let pacing = j
            .get("pacing")
            .and_then(Value::as_str)
            .and_then(Pacing::parse)
            .ok_or("$.pacing: expected nominal, display or none")?;
        let inputs = array(j.get("inputs"), "$.inputs")?
            .iter()
            .enumerate()
            .map(|(i, x)| Input::from_json(x, &format!("$.inputs[{i}]")))
            .collect::<Result<_, _>>()?;
        crate::blobs::read_json(j.get("blobs"))?;
        let init = pairs(j.get("init").unwrap_or(&Value::Null), "$.init")?;
        let mut instants = Vec::new();
        for (i, x) in array(j.get("instants"), "$.instants")?.iter().enumerate() {
            let at = format!("$.instants[{i}]");
            instants.push(InstantHash {
                t: time(x.get("T"), &format!("{at}.T"))?,
                parts: entries(x.get("parts").unwrap_or(&Value::Null), &format!("{at}.parts"))?,
            });
        }
        let mut stopped = Vec::new();
        for (i, x) in array(j.get("stopped"), "$.stopped")?.iter().enumerate() {
            let at = format!("$.stopped[{i}]");
            let p = x
                .as_array()
                .filter(|p| p.len() == 2)
                .ok_or(format!("{at}: expected [part, T]"))?;
            stopped.push((text(p.first(), &at)?, time(p.get(1), &at)?));
        }
        // a record written before records carried the package files has none
        let mut versions = Vec::new();
        for (i, x) in array(j.get("versions").or(Some(&Value::Array(Vec::new()))), "$.versions")?
            .iter()
            .enumerate()
        {
            let at = format!("$.versions[{i}]");
            let mut files = Vec::new();
            for (k, f) in array(x.get("files"), &format!("{at}.files"))?.iter().enumerate() {
                let at = format!("{at}.files[{k}]");
                let f = f
                    .as_array()
                    .filter(|f| f.len() == 2)
                    .ok_or(format!("{at}: expected [path, text]"))?;
                files.push((text(f.first(), &at)?, text(f.get(1), &at)?));
            }
            versions.push(RecordVersion {
                version: text(x.get("version"), &format!("{at}.version"))?,
                files,
            });
        }
        let params = match j.get("params") {
            None | Some(Value::Null) => None,
            Some(Value::Object(parts)) => Some(
                parts
                    .iter()
                    .map(|(p, x)| Ok((p.clone(), params_from_json(x, &format!("$.params.{p}"))?)))
                    .collect::<Result<BTreeMap<_, _>, String>>()?,
            ),
            Some(_) => return Err("$.params: expected an object of objects of numbers".to_string()),
        };
        let rebuild_crossing = match j.get("rebuildCrossing") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err("$.rebuildCrossing: expected true or false".to_string()),
        };
        Ok(WorkbenchRecord {
            rebuild_crossing,
            workbench: text(j.get("workbench"), "$.workbench")?,
            seed,
            pacing,
            inputs,
            init,
            hash_every,
            instants,
            stopped,
            t: time(j.get("T"), "$.T")?,
            params,
            versions,
        })
    }
}
