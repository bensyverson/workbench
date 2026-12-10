//! A Program's requests to the host and their outcomes (bench/HOST.md `[host.effect]`, `[host.outcome]`). The run does
//! no I/O: the host asks what the committed steps pushed (`take_requests`), performs it, and says what came of it
//! (`answer`), which is logged as an input on a later instant.
//!
//! What was pushed is read from the run's emitted records, which hold only committed steps. A request is handed out
//! when its instant is past `through`, the furthest instant already read on this history: a replay of those instants
//! (a rewind, the held later history) hands out nothing, and a branch lowers the mark to where it leaves.

use crate::log::Input;
use crate::seconds::Seconds;
use bench_check::{Checked, DeclInfo, Effect, TyId, TyKind};
use bench_rt::{Rec, Val, blob};
use std::rc::Rc;
use std::sync::Arc;
use wb_base::Value;

/// A request a step pushed, for the host to perform.
#[derive(Clone, Debug)]
pub struct Asked {
    id: u64,
    /// The instant of the step that pushed it.
    pub t: Seconds,
    /// The event output it left on (`<port>`, a workbench's `<part>.<port>`).
    pub port: String,
    /// The event input its outcome goes to.
    answers: String,
    pub effect: &'static Effect,
    /// The request record, its `Bytes` fields written as the hash of a held blob.
    pub request: Value,
}

impl Asked {
    /// The request's `bytes` field.
    pub fn bytes(&self) -> Option<Arc<Vec<u8>>> {
        blob::get(self.request.get("bytes")?.as_str()?)
    }

    /// The event input its outcome goes to (`<port>`, a workbench's `<part>.<port>`).
    pub fn answers(&self) -> &str {
        &self.answers
    }
}

/// Why the host declined (`[host.refused]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotOffered,
    Declined,
    TooLarge,
}

impl Refusal {
    /// The `Refusal` member's name.
    pub fn word(self) -> &'static str {
        match self {
            Refusal::NotOffered => "notOffered",
            Refusal::Declined => "declined",
            Refusal::TooLarge => "tooLarge",
        }
    }

    pub fn parse(word: &str) -> Option<Refusal> {
        [Refusal::NotOffered, Refusal::Declined, Refusal::TooLarge]
            .into_iter()
            .find(|r| r.word() == word)
    }
}

/// What became of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused(Refusal),
    Failed(String),
}

impl Outcome {
    /// The outcome union's value, carrying `request` (`[host.outcome]`).
    fn value(&self, request: &Value) -> Value {
        let request = ("request", request.clone());
        match self {
            Outcome::Done => Value::object([("done", Value::object([request]))]),
            Outcome::Refused(why) => {
                Value::object([("refused", Value::object([request, ("why", Value::string(why.word()))]))])
            }
            Outcome::Failed(why) => {
                Value::object([("failed", Value::object([request, ("why", Value::string(why.clone()))]))])
            }
        }
    }
}

/// What `answer` did with an outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    /// Logged as an input at this stamp.
    Logged(Seconds),
    /// A later history is held (the run is scrubbed back): offer it again once the run is at its live end.
    Later,
    /// Nobody waits for it: a branch left its request behind, it was answered already, or the Program no longer takes
    /// it.
    Gone,
}

#[derive(Default)]
pub(crate) struct Effects {
    through: Option<Seconds>,
    next_id: u64,
    /// Handed out and not answered: id and instant.
    open: Vec<(u64, Seconds)>,
    /// The logged outcomes with their requests' instants, for a branch that discards an outcome and keeps its request.
    answered: Vec<(Seconds, Input)>,
}

impl Effects {
    /// Whether the instant `t` was not read yet on this history.
    pub(crate) fn is_new(&self, t: Seconds) -> bool {
        self.through.is_none_or(|through| t > through)
    }

    /// Every instant up to `last` has been read.
    pub(crate) fn read_to(&mut self, last: Option<Seconds>) {
        self.through = self.through.max(last);
    }

    pub(crate) fn hand_out(
        &mut self,
        t: Seconds,
        port: String,
        answers: String,
        effect: &'static Effect,
        request: Value,
    ) -> Asked {
        self.next_id += 1;
        self.open.push((self.next_id, t));
        Asked {
            id: self.next_id,
            t,
            port,
            answers,
            effect,
            request,
        }
    }

    pub(crate) fn is_open(&self, asked: &Asked) -> bool {
        self.open.iter().any(|(id, _)| *id == asked.id)
    }

    /// The input that logs `outcome` for `asked` at `at`.
    pub(crate) fn input(asked: &Asked, outcome: &Outcome, at: Seconds) -> Input {
        Input::event(at, asked.answers(), outcome.value(&asked.request))
    }

    /// `asked` was answered by `input`, which the log took.
    pub(crate) fn logged(&mut self, asked: &Asked, input: Input) {
        self.open.retain(|(id, _)| *id != asked.id);
        self.answered.push((asked.t, input));
    }

    /// The history after `at` (all of it for `None`) is left behind. The outcomes to log again: those of requests that
    /// stay, whose entry went with what is left.
    pub(crate) fn branch(&mut self, at: Option<Seconds>) -> Vec<Input> {
        let stays = |t: Seconds| at.is_some_and(|at| t <= at);
        self.through = self.through.min(at);
        self.open.retain(|(_, t)| stays(*t));
        self.answered.retain(|(t, _)| stays(*t));
        self.answered
            .iter()
            .filter(|(_, input)| !stays(input.t))
            .map(|(_, input)| input.clone())
            .collect()
    }

    /// `input` was logged again at its new stamp.
    pub(crate) fn restamped(&mut self, was: &Input, at: Seconds) {
        for (_, input) in &mut self.answered {
            if input == was {
                input.t = at;
                return;
            }
        }
    }

    /// Nothing read so far is to be performed: a recovery's replay.
    pub(crate) fn skip(&mut self, last: Option<Seconds>) {
        self.read_to(last);
        self.open.clear();
        self.answered.clear();
    }
}

/// The types of the fields of the record `ty`, with their names.
fn fields_of(ck: &Checked, ty: TyId) -> Vec<(String, TyId)> {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return Vec::new();
    };
    match ck.decl(*d) {
        Some(DeclInfo::Record { fields }) => fields.iter().map(|f| (f.name.clone(), f.ty)).collect(),
        _ => Vec::new(),
    }
}

fn is_bytes(ck: &Checked, ty: TyId) -> bool {
    matches!(ck.types.kind(ty), TyKind::Bytes)
}

/// A request record as a log writes it: each `Bytes` field held as a blob and named by its hash.
pub(crate) fn request_json(ck: &Checked, ty: TyId, record: &Val) -> Result<Value, String> {
    let Val::Record(r) = record else {
        return Err("a request is a record".to_string());
    };
    let mut out = Vec::new();
    let fields = fields_of(ck, ty);
    for ((name, ty), v) in fields.iter().zip(r.fields.iter()) {
        let json = match v {
            Val::Bytes(b) if is_bytes(ck, *ty) => Value::string(blob::put(b.to_vec()).0),
            v => bench_eval::json::val_to_json(ck, *ty, v)?,
        };
        out.push((name.as_str(), json));
    }
    Ok(Value::object(out))
}

/// The type of the `request` an outcome union carries.
fn request_type(ck: &Checked, union: TyId) -> Option<TyId> {
    let TyKind::Union(d) = ck.types.kind(union) else {
        return None;
    };
    let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
        return None;
    };
    cases.first()?.fields.first().map(|f| f.ty)
}

/// An outcome entry's value as the union `ty`: the request's `Bytes` fields are named by hash (`request_json`), and are
/// read from the held blobs. `decode` reads the rest.
pub(crate) fn outcome_val(
    ck: &Checked,
    ty: TyId,
    json: &Value,
    decode: impl FnOnce(&Value) -> Result<Val, String>,
) -> Result<Val, String> {
    let fields = request_type(ck, ty).map(|t| fields_of(ck, t)).unwrap_or_default();
    let mut held: Vec<(usize, Arc<Vec<u8>>)> = Vec::new();
    let mut json = json.clone();
    if let Value::Object(cases) = &mut json {
        let names: Vec<String> = cases.iter().map(|(k, _)| k.clone()).collect();
        for case in names {
            let Some(Value::Object(mut body)) = cases.get(&case).cloned() else {
                continue;
            };
            let Some(Value::Object(mut request)) = body.get("request").cloned() else {
                continue;
            };
            for (i, (name, ty)) in fields.iter().enumerate() {
                let Some(Value::String(hash)) = request.get(name).cloned() else {
                    continue;
                };
                if !is_bytes(ck, *ty) {
                    continue;
                }
                let bytes = blob::get(&hash).ok_or_else(|| format!("no bytes are held for the hash {hash}"))?;
                held.push((i, bytes));
                request.insert(name.clone(), Value::Array(Vec::new()));
            }
            body.insert("request".to_string(), Value::Object(request));
            cases.insert(case, Value::Object(body));
        }
    }
    let val = decode(&json)?;
    if held.is_empty() {
        return Ok(val);
    }
    let Val::Case(case) = &val else {
        return Ok(val);
    };
    let mut case: Rec = (**case).clone();
    if let Some(Val::Record(r)) = case.fields.first() {
        let mut request: Rec = (**r).clone();
        for (i, bytes) in held {
            if let Some(slot) = request.fields.get_mut(i) {
                *slot = Val::bytes(bytes.to_vec());
            }
        }
        case.fields[0] = Val::Record(Rc::new(request));
    }
    Ok(Val::Case(Rc::new(case)))
}
