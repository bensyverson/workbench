//! A Program's requests to the host and their outcomes (bench/HOST.md `[host.effect]`, `[host.outcome]`). The run does
//! no I/O: the host asks what the committed steps pushed (`take_requests`), performs it, and says what came of it
//! (`answer`), which is logged as an input on a later instant.
//!
//! What was pushed is read from the run's emitted records, which hold only committed steps. A request is handed out
//! when its instant is past `through`, the furthest instant already read on this history: a replay of those instants
//! (a rewind, the held later history) hands out nothing, and a branch lowers the mark to where it leaves.

use crate::log::{Input, InputKind, Told};
use crate::seconds::Seconds;
use bench_check::{Checked, DeclInfo, Effect, OnLoss, TyId, TyKind};
use bench_rt::{Rec, Val, blob};
use std::rc::Rc;
use std::sync::Arc;
use wb_base::{Value, canonical};
use wb_host::ask::{Answer, Stop};
use wb_host::tool::ToolResult;

/// A request a step pushed, for the host to perform.
#[derive(Clone, Debug)]
pub struct Asked {
    /// Set by a host on a write it answers without ever handing it over: the logged outcome carries it
    /// (`Input::told`).
    pub unsent: bool,
    id: u64,
    /// The instant of the step that pushed it.
    pub t: Seconds,
    /// The event output it left on (`<port>`, a workbench's `<part>.<port>`).
    pub port: String,
    /// The event input its outcome goes to.
    answers: String,
    pub effect: &'static Effect,
    /// The request record, each `Bytes` in it written as the hash of a held blob.
    pub request: Value,
    /// Why no place may perform it: a place answers with this and performs nothing.
    problem: Option<Stop>,
    /// How many times the state of the Program (a workbench's part) had started over by `t` without the run doing so:
    /// what it asked before the latest is an earlier run's (`[host.outcome]`).
    pub restarts: u32,
}

impl Asked {
    /// The words of the `.failed` a request no place may perform gets (`[host.fetch-request]`, `[host.ask]`);
    /// `None` when one may, or when it is refused instead (`too_large`).
    pub fn problem(&self) -> Option<&str> {
        match &self.problem {
            Some(Stop::Failed(why)) => Some(why),
            _ => None,
        }
    }

    /// Whether no place may perform it for its size: `.refused(why: .tooLarge)`.
    pub fn too_large(&self) -> bool {
        self.problem == Some(Stop::TooLarge)
    }

    /// The held bytes whose hash the request has at `path`, field by field (a `Save`'s `bytes`, an `Encode`'s
    /// `picture` then `rgba`, a `Decode`'s `blob` then `hash`).
    pub fn bytes(&self, path: &[&str]) -> Option<Arc<Vec<u8>>> {
        let at = path.iter().try_fold(&self.request, |v, field| v.get(field))?;
        blob::get(at.as_str()?)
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
    /// Past a limit the Program or the place sets.
    Limited,
}

impl Refusal {
    /// The `Refusal` member's name.
    pub fn word(self) -> &'static str {
        match self {
            Refusal::NotOffered => "notOffered",
            Refusal::Declined => "declined",
            Refusal::TooLarge => "tooLarge",
            Refusal::Limited => "limited",
        }
    }

    pub fn parse(word: &str) -> Option<Refusal> {
        [
            Refusal::NotOffered,
            Refusal::Declined,
            Refusal::TooLarge,
            Refusal::Limited,
        ]
        .into_iter()
        .find(|r| r.word() == word)
    }
}

/// What became of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A `Save`'s `.done`.
    Done,
    /// A `Decode`'s `.done`: the picture, its pixels held as a blob and named by `rgba`.
    Decoded {
        width: u32,
        height: u32,
        rgba: String,
    },
    /// An `Encode`'s `.done`: the file's bytes, held as a blob and named by `bytes`.
    Encoded {
        bytes: String,
    },
    /// A `Fetch`'s `.done`: the status, the headers kept and the body, held as a blob and named by `body`.
    Fetched {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
    },
    /// An `Ask`'s `.done`.
    Answered(Answer),
    /// An `Invoke`'s `.done`.
    Invoked(ToolResult),
    Refused(Refusal),
    Failed(String),
}

impl Outcome {
    /// A decoded picture, its pixels held; a picture past one blob's cap answers `.refused(why: .tooLarge)` and is
    /// held nowhere, so a record never carries a blob a read would refuse (bench/HOST.md `[host.blob-cap]`).
    pub fn decoded(width: u32, height: u32, rgba: Vec<u8>) -> Outcome {
        if crate::blobs::picture_refusal(width, height).is_some() {
            return Outcome::Refused(Refusal::TooLarge);
        }
        let rgba = blob::put(rgba).0;
        Outcome::Decoded { width, height, rgba }
    }

    /// An encoded file's bytes, held; a file past one blob's cap is refused and held nowhere, as a picture is.
    pub fn encoded(bytes: Vec<u8>) -> Outcome {
        if crate::blobs::refusal(bytes.len() as u64, crate::blobs::BlobCaps::DEFAULT).is_some() {
            return Outcome::Refused(Refusal::TooLarge);
        }
        Outcome::Encoded {
            bytes: blob::put(bytes).0,
        }
    }

    /// A response, its body held; a body past one blob's cap is refused and held nowhere, as a picture is.
    pub fn fetched(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Outcome {
        if crate::blobs::refusal(body.len() as u64, crate::blobs::BlobCaps::DEFAULT).is_some() {
            return Outcome::Refused(Refusal::TooLarge);
        }
        let body = blob::put(body).0;
        Outcome::Fetched { status, headers, body }
    }

    /// The outcome union's value, carrying `request` (`[host.outcome]`).
    fn value(&self, request: &Value) -> Value {
        let request = ("request", request.clone());
        match self {
            Outcome::Done => Value::object([("done", Value::object([request]))]),
            Outcome::Decoded { width, height, rgba } => {
                let picture = Value::object([
                    ("width", Value::Number(f64::from(*width))),
                    ("height", Value::Number(f64::from(*height))),
                    ("rgba", Value::string(rgba.clone())),
                ]);
                Value::object([("done", Value::object([request, ("picture", picture)]))])
            }
            Outcome::Fetched { status, headers, body } => {
                let headers = headers.iter().map(|(name, value)| {
                    Value::object([
                        ("name", Value::string(name.clone())),
                        ("value", Value::string(value.clone())),
                    ])
                });
                // a 64-bit integer is a string of digits in the kit's JSON (`bench_rt::json`)
                let size = blob::size(body).unwrap_or(0).to_string();
                let blob = Value::object([("size", Value::String(size)), ("hash", Value::string(body.clone()))]);
                let response = Value::object([
                    ("status", Value::Number(f64::from(*status))),
                    ("headers", Value::Array(headers.collect())),
                    ("body", blob),
                ]);
                Value::object([("done", Value::object([request, ("response", response)]))])
            }
            Outcome::Encoded { bytes } => Value::object([(
                "done",
                Value::object([request, ("bytes", Value::string(bytes.clone()))]),
            )]),
            Outcome::Answered(answer) => {
                Value::object([("done", Value::object([request, ("answer", answer.to_json())]))])
            }
            Outcome::Invoked(result) => {
                Value::object([("done", Value::object([request, ("result", result.to_json())]))])
            }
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
    /// The earliest instant a branch left from since the host last asked (`None` inside: from before the first).
    branched: Option<Option<Seconds>>,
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
        problem: Option<Stop>,
    ) -> Asked {
        self.next_id += 1;
        self.open.push((self.next_id, t));
        Asked {
            unsent: false,
            id: self.next_id,
            t,
            port,
            answers,
            effect,
            request,
            problem,
            restarts: 0,
        }
    }

    pub(crate) fn is_open(&self, asked: &Asked) -> bool {
        self.open.iter().any(|(id, _)| *id == asked.id)
    }

    /// The input that logs `outcome` for `asked` at `at`.
    pub(crate) fn input(asked: &Asked, outcome: &Outcome, at: Seconds) -> Input {
        let mut input = Input::event(at, asked.answers(), outcome.value(&asked.request));
        if asked.unsent {
            input.told = Told::Unsent;
        }
        input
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
        self.branched = Some(self.branched.map_or(at, |was| was.min(at)));
        self.through = self.through.min(at);
        self.open.retain(|(_, t)| stays(*t));
        self.answered.retain(|(t, _)| stays(*t));
        self.answered
            .iter()
            .filter(|(_, input)| !stays(input.t))
            .map(|(_, input)| input.clone())
            .collect()
    }

    pub(crate) fn take_branch(&mut self) -> Option<Option<Seconds>> {
        self.branched.take()
    }

    /// `was` was logged again, as `now`.
    pub(crate) fn restamped(&mut self, was: &Input, now: Input) {
        for (_, input) in &mut self.answered {
            if input == was {
                *input = now;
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

/// The requests of `pushed` with no outcome among `logged`, the log's inputs: each outcome answers one equal request.
pub(crate) fn unanswered<'i>(
    mut pushed: Vec<crate::run::Pushed>,
    logged: impl Iterator<Item = &'i Input>,
) -> Vec<crate::run::Pushed> {
    pushed.retain(|p| p.effect.on_loss == OnLoss::Interrupted);
    for input in logged {
        let value = input.json_value();
        let Some(request) = ["done", "refused", "failed"]
            .iter()
            .find_map(|case| value.get(case)?.get("request"))
        else {
            continue;
        };
        let answered = pushed.iter().position(|p| {
            input.kind == InputKind::Event && p.answers == input.name && same_request(&p.request, request)
        });
        if let Some(at) = answered {
            pushed.remove(at);
        }
    }
    pushed
}

/// Whether two requests are one. An endpoint made while the Program played is written without what it held
/// (`[host.destination]`), and a later build may hold it: where either side's `to` is so written, `to` is not compared.
pub(crate) fn same_request(a: &Value, b: &Value) -> bool {
    let hidden = |v: &Value| {
        let origin = v.get("to").and_then(|t| t.get("origin"));
        origin.and_then(Value::as_str) == Some("")
    };
    if !hidden(a) && !hidden(b) {
        return canonical(a) == canonical(b);
    }
    let without = |v: &Value| {
        let mut v = v.clone();
        if let Value::Object(fields) = &mut v {
            fields.insert("to".to_string(), Value::Null);
        }
        canonical(&v)
    };
    without(a) == without(b)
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

/// Whether a value of `ty` has `Bytes` in it, through records alone (what the `host` package's requests and outcomes
/// are made of).
fn holds_bytes(ck: &Checked, ty: TyId) -> bool {
    is_bytes(ck, ty) || fields_of(ck, ty).iter().any(|(_, t)| holds_bytes(ck, *t))
}

/// A request record as a log writes it: each `Bytes` in it held as a blob and named by its hash.
pub(crate) fn request_json(ck: &Checked, ty: TyId, record: &Val) -> Result<Value, String> {
    match record {
        Val::Bytes(b) if is_bytes(ck, ty) => Ok(Value::string(blob::put(b.to_vec()).0)),
        Val::Record(r) if holds_bytes(ck, ty) => {
            let fields = fields_of(ck, ty);
            let mut out = Vec::new();
            for ((name, ty), v) in fields.iter().zip(r.fields.iter()) {
                out.push((name.as_str(), request_json(ck, *ty, v)?));
            }
            Ok(Value::object(out))
        }
        v => bench_eval::json::val_to_json(ck, ty, v),
    }
}

/// Bytes taken out of an entry's JSON, and where they go in the value read from the rest: a field index at each step.
type Held = Vec<(Vec<usize>, Arc<Vec<u8>>)>;

/// Takes the hash at every `Bytes` among `fields` of `json` out, leaving an empty list for `decode` to read.
fn take_out(
    ck: &Checked,
    fields: &[(String, TyId)],
    json: &mut Value,
    at: &mut Vec<usize>,
    held: &mut Held,
) -> Result<(), String> {
    let Value::Object(object) = json else {
        return Ok(());
    };
    for (i, (name, ty)) in fields.iter().enumerate() {
        if !holds_bytes(ck, *ty) {
            continue;
        }
        let Some(mut v) = object.get(name).cloned() else {
            continue;
        };
        at.push(i);
        if is_bytes(ck, *ty) {
            if let Value::String(hash) = &v {
                let bytes = blob::get(hash).ok_or_else(|| format!("no bytes are held for the hash {hash}"))?;
                held.push((at.clone(), bytes));
                v = Value::Array(Vec::new());
            }
        } else {
            take_out(ck, &fields_of(ck, *ty), &mut v, at, held)?;
        }
        at.pop();
        object.insert(name.clone(), v);
    }
    Ok(())
}

/// Puts `bytes` at the field path `at` of the case or record `val`.
fn put_back(val: &mut Val, at: &[usize], bytes: &[u8]) {
    let Some((i, rest)) = at.split_first() else {
        *val = Val::bytes(bytes.to_vec());
        return;
    };
    let rec: &mut Rec = match val {
        Val::Case(r) | Val::Record(r) => Rc::make_mut(r),
        _ => return,
    };
    if let Some(slot) = rec.fields.get_mut(*i) {
        put_back(slot, rest, bytes);
    }
}

/// An outcome entry's value as the union `ty`: each `Bytes` in it is named by hash (`request_json`) and read from the
/// held blobs. `decode` reads the rest.
pub(crate) fn outcome_val(
    ck: &Checked,
    ty: TyId,
    json: &Value,
    decode: impl FnOnce(&Value) -> Result<Val, String>,
) -> Result<Val, String> {
    let cases = match ck.types.kind(ty) {
        TyKind::Union(d) => match ck.decl(*d) {
            Some(DeclInfo::Union { cases }) => cases.as_slice(),
            _ => &[],
        },
        _ => &[],
    };
    let mut held = Held::new();
    let mut json = json.clone();
    if let Value::Object(object) = &mut json {
        for case in cases {
            let Some(mut body) = object.get(&case.name).cloned() else {
                continue;
            };
            let fields: Vec<(String, TyId)> = case.fields.iter().map(|f| (f.name.clone(), f.ty)).collect();
            take_out(ck, &fields, &mut body, &mut Vec::new(), &mut held)?;
            object.insert(case.name.clone(), body);
        }
    }
    let mut val = decode(&json)?;
    for (at, bytes) in held {
        put_back(&mut val, &at, &bytes);
    }
    Ok(val)
}
