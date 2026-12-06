//! A composed run's record, as data and as JSON: what a replay of a workbench reads.

use crate::log::{Input, hex, unhex};
use crate::run::Pacing;
use crate::seconds::Seconds;
use wb_base::{Value, canonical};

/// The `format` field of a workbench record's JSON.
pub const WORKBENCH_RECORD_FORMAT: &str = "wb-workbench-record";

/// One instant at which some part stepped: its stamp, and each part that stepped with the hash of
/// its state after the step, in the order they stepped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstantHash {
    pub t: Seconds,
    pub parts: Vec<(String, [u8; 32])>,
}

/// What a replay compares: the log (inputs addressed `<part>.<input>` or `<slider>`, in the order
/// logged), the seed, each part's `init` hash, every instant's part hashes, where each stopped part
/// stopped, and the T the run reached.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkbenchRecord {
    pub workbench: String,
    pub seed: u32,
    /// `Nominal` under `.display` (headless), `None` under `.none`.
    pub pacing: Pacing,
    pub inputs: Vec<Input>,
    pub init: Vec<(String, [u8; 32])>,
    pub instants: Vec<InstantHash>,
    pub stopped: Vec<(String, Seconds)>,
    pub t: Seconds,
}

fn s(x: &str) -> Value {
    Value::string(x)
}

fn pair(part: &str, h: &[u8; 32]) -> Value {
    Value::Array(vec![s(part), s(&hex(h))])
}

impl WorkbenchRecord {
    pub fn to_json(&self) -> Value {
        Value::object([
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
                                ("parts", Value::Array(i.parts.iter().map(|(p, h)| pair(p, h)).collect())),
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
        ])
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
        let init = pairs(j.get("init").unwrap_or(&Value::Null), "$.init")?;
        let mut instants = Vec::new();
        for (i, x) in array(j.get("instants"), "$.instants")?.iter().enumerate() {
            let at = format!("$.instants[{i}]");
            instants.push(InstantHash {
                t: time(x.get("T"), &format!("{at}.T"))?,
                parts: pairs(x.get("parts").unwrap_or(&Value::Null), &format!("{at}.parts"))?,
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
        Ok(WorkbenchRecord {
            workbench: text(j.get("workbench"), "$.workbench")?,
            seed,
            pacing,
            inputs,
            init,
            instants,
            stopped,
            t: time(j.get("T"), "$.T")?,
        })
    }
}
