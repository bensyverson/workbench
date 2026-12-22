//! The headless host's requests (bench/HOST.md `[host.headless]`): a `Save` is `done`, the file kept for `expect saved=`
//! and handed to the writer `wb run --out` gives; a `Decode` or `Encode` is done by the codecs `wb run` gives; either
//! way `respond` can queue another answer for its port.

use super::ask::Canned;
use super::codes::UNRESOLVED;
use super::host::Host;
use super::{Row, Status};
use crate::session_run::EffectEvent;
use std::collections::{BTreeMap, VecDeque};
use wb_abi::schema::{picture_format, save_outcome};
use wb_base::Value;
use wb_host::tool::ToolResult;
use wb_host::{Picture, PictureError, PictureFormat};
use wb_run::{Asked, Outcome, Refusal};
use wb_verbs::Command;

/// The most files one command may save before the host stops answering: a Program that saves on every answer never
/// settles.
pub(super) const MOST_REQUESTS: usize = 64;

/// Writes a saved file by its name (`wb run --out`); the message when it cannot.
pub(crate) type FileWriter = Box<dyn Fn(&str, &[u8]) -> Result<(), String>>;

/// An answer `respond` queued.
pub(super) enum Queued {
    Outcome(Outcome),
    /// An ask's `done`, whose request is read when it is asked.
    Reply(Canned),
}

#[derive(Default)]
pub(crate) struct Files {
    pub(crate) writer: Option<FileWriter>,
    /// Answers `respond` queued, by port.
    pub(super) queued: BTreeMap<String, VecDeque<Queued>>,
    /// The requests pushed on each port since the last `expect effect=` of it, as text.
    pub(crate) asked: BTreeMap<String, Vec<String>>,
    /// Each file saved, by name.
    pub(crate) saved: BTreeMap<String, Vec<u8>>,
    /// The `effect` and `input` rows not yet in a command's block.
    pub(crate) rows: Vec<Row>,
    /// Saves and picture requests answered since the cores last settled.
    pub(crate) count: usize,
    /// Fetches and asks answered since then, counted apart so that they never leave a save unanswered.
    pub(crate) fetches: usize,
    /// The fetches past the most of one command, by tag.
    pub(crate) held: Vec<u32>,
}

/// A request as Bench text, its bytes by their count.
pub(super) fn request_text(asked: &Asked) -> String {
    let at = |name: &str| asked.request.get(name);
    match asked.effect.request {
        "Fetch" => return super::fetch::fetch_text(&asked.request),
        "Ask" => return super::ask::ask_text(&asked.request),
        "Invoke" => return super::tool::invoke_text(&asked.request),
        _ => {}
    }
    let string = |name: &str| wb_base::canonical(&Value::string(at(name).and_then(Value::as_str).unwrap_or("")));
    let number = |v: Option<&Value>| v.and_then(Value::as_f64).unwrap_or(0.0);
    let held = |path: &[&str]| asked.bytes(path).map_or(0, |b| b.len());
    let fields = match asked.effect.request {
        "Decode" => {
            let hash = at("blob").and_then(|b| b.get("hash")).and_then(Value::as_str);
            let short: String = hash.unwrap_or("").chars().take(6).collect();
            format!(
                "blob: blob {short} ({} bytes), fit: {}",
                held(&["blob", "hash"]),
                number(at("fit"))
            )
        }
        "Encode" => {
            let side = |name: &str| number(at("picture").and_then(|p| p.get(name)));
            format!(
                "picture: {}x{}, format: .{}, quality: {}",
                side("width"),
                side("height"),
                at("format").and_then(Value::as_str).unwrap_or(""),
                number(at("quality"))
            )
        }
        _ => format!(
            "name: {}, media: {}, bytes: {} bytes",
            string("name"),
            string("media"),
            held(&["bytes"])
        ),
    };
    format!("{}({fields})", asked.effect.request)
}

fn outcome_text(asked: &Asked, outcome: &Outcome) -> String {
    let request = request_text(asked);
    let held = |hash: &str| bench_rt::blob::get(hash).map_or(0, |b| b.len());
    match outcome {
        Outcome::Done => format!(".done(request: {request})"),
        Outcome::Decoded { width, height, rgba } => format!(
            ".done(request: {request}, picture: Picture(width: {width}, height: {height}, rgba: {} bytes))",
            held(rgba)
        ),
        Outcome::Encoded { bytes } => format!(".done(request: {request}, bytes: {} bytes)", held(bytes)),
        Outcome::Fetched { status, headers, body } => format!(
            ".done(request: {request}, response: Response(status: {status}, headers: {}, body: {} bytes))",
            headers.len(),
            held(body)
        ),
        Outcome::Answered(answer) => format!(".done(request: {request}, answer: {})", super::ask::answer_text(answer)),
        Outcome::Invoked(result) => format!(
            ".done(request: {request}, result: {})",
            super::tool::result_text(result)
        ),
        Outcome::Refused(why) => format!(".refused(request: {request}, why: .{})", why.word()),
        Outcome::Failed(why) => format!(
            ".failed(request: {request}, why: {})",
            wb_base::canonical(&Value::string(why.clone()))
        ),
    }
}

impl Host {
    /// The port the request under `tag` left on, and the answer `respond` queued for it; `Err` once a command has made
    /// too many requests, which are then left unanswered. `None` when `tag` is no request's.
    fn queued_answer(&mut self, tag: u32) -> Option<Result<Option<Outcome>, ()>> {
        let port = self.run.effect_of(tag)?.port.clone();
        self.take_effect_rows();
        self.files_out.count += 1;
        if self.files_out.count > MOST_REQUESTS {
            if self.files_out.count == MOST_REQUESTS + 1 {
                self.notes.push(format!(
                    "one command made more than {MOST_REQUESTS} saves and picture requests; no more of them are answered"
                ));
            }
            return Some(Err(()));
        }
        let queued = self.files_out.queued.get_mut(&port).and_then(VecDeque::pop_front);
        // a port of pictures or saves takes no text, so no model's reply is queued on it
        Some(Ok(queued.and_then(|q| match q {
            Queued::Outcome(outcome) => Some(outcome),
            Queued::Reply(_) => None,
        })))
    }

    pub(super) fn answer_request(&mut self, tag: u32, outcome: Outcome) {
        let f = self.run.effect_answered(tag, outcome);
        self.carry_run_later(f);
    }

    /// A `Decode`'s answer: the queued one, else what the codecs make of the bytes.
    pub(super) fn decode_picture(&mut self, tag: u32, bytes: &[u8], fit: u32) {
        let Some(Ok(queued)) = self.queued_answer(tag) else {
            return;
        };
        let outcome = match queued {
            Some(o) if o != Outcome::Done => o,
            _ => self.with_codecs(|c| {
                let p = c.decode(bytes, fit)?;
                Ok(Outcome::decoded(p.width, p.height, p.rgba))
            }),
        };
        self.answer_request(tag, outcome);
    }

    /// An `Encode`'s answer, as `decode_picture`.
    pub(super) fn encode_picture(&mut self, tag: u32, picture: Picture, format: u32, quality: u32) {
        let Some(Ok(queued)) = self.queued_answer(tag) else {
            return;
        };
        let format = if format == picture_format::JPEG {
            PictureFormat::Jpeg
        } else {
            PictureFormat::Png
        };
        let outcome = match queued {
            Some(o) if o != Outcome::Done => o,
            _ => self.with_codecs(|c| {
                let quality = u8::try_from(quality.clamp(1, 100)).unwrap_or(100);
                c.encode(&picture, format, quality).map(Outcome::encoded)
            }),
        };
        self.answer_request(tag, outcome);
    }

    fn with_codecs(
        &mut self,
        work: impl FnOnce(&dyn wb_host::PictureCodecs) -> Result<Outcome, PictureError>,
    ) -> Outcome {
        let Some(codecs) = self.codecs.as_deref() else {
            let note = "this headless page has no picture codecs: a decode or an encode is refused (`wb run` has them)";
            if !self.notes.iter().any(|n| n == note) {
                self.notes.push(note.to_owned());
            }
            return Outcome::Refused(Refusal::NotOffered);
        };
        match work(codecs) {
            Ok(outcome) => outcome,
            Err(PictureError::TooLarge) => Outcome::Refused(Refusal::TooLarge),
            Err(PictureError::Failed(why)) => Outcome::Failed(why),
        }
    }

    /// The answer to the file offered under `tag`: the queued one for its port, else `done` with the file saved.
    pub(super) fn save_file(&mut self, tag: u32, name: &str, bytes: &[u8]) -> Option<()> {
        let Ok(queued) = self.queued_answer(tag)? else {
            return Some(());
        };
        let mut outcome = queued.unwrap_or(Outcome::Done);
        if outcome == Outcome::Done {
            let wrote = self.files_out.writer.as_ref().map_or(Ok(()), |w| w(name, bytes));
            match wrote {
                Ok(()) => {
                    self.files_out.saved.insert(name.to_owned(), bytes.to_vec());
                }
                Err(why) => outcome = Outcome::Failed(why),
            }
        }
        self.answer_request(tag, outcome);
        Some(())
    }

    /// An action's file (`Request::Download` whose tag is no step `Save`'s): written by `--out`'s writer as a save is,
    /// kept for `expect saved=`, and answered beside the action's button in the Run pane. Without a writer the file is
    /// kept and the answer is the one a headless `Save` gets: done.
    pub(super) fn save_action_file(&mut self, tag: u32, name: &str, bytes: &[u8]) {
        let mut outcome = save_outcome::SAVED;
        let mut why = None;
        match self.files_out.writer.as_ref().map(|write| write(name, bytes)) {
            Some(Err(e)) => {
                outcome = save_outcome::REFUSED;
                why = Some(e);
            }
            _ => {
                self.files_out.saved.insert(name.to_owned(), bytes.to_vec());
            }
        }
        let f = match why {
            Some(e) => self.run.saved_frame(tag, outcome, &e),
            None => self.run.saved_frame(tag, outcome, ""),
        };
        if let Some(f) = f {
            self.carry_run_later(f);
        }
    }

    /// The requests and answers the run worker has made, as rows.
    pub(super) fn take_effect_rows(&mut self) {
        for event in self.run.take_effect_events() {
            match event {
                EffectEvent::Asked(asked) => {
                    let text = request_text(&asked);
                    self.files_out
                        .asked
                        .entry(asked.port.clone())
                        .or_default()
                        .push(text.clone());
                    self.files_out.rows.push(Row::Effect {
                        port: asked.port.clone(),
                        request: text,
                    });
                }
                EffectEvent::Answered(asked, outcome) => self.files_out.rows.push(Row::Input {
                    port: asked.answers().to_owned(),
                    value: outcome_text(&asked, &outcome),
                }),
            }
        }
    }
}

/// `respond to=<port> outcome=<case> [why=<why>]`, on a fetch's port `[status=<n>] [body=<file>]`, on an ask's
/// `text=<answer> [truncated=<bool>] [by=<tier|preferred>] [model=<name>]` and on a tool call's `text=<answer>`: the
/// answer to the next request on the port.
pub(crate) fn respond(host: &mut Host, cmd: &Command) -> Status {
    let port = cmd.get("to").unwrap_or_default().to_owned();
    let ports = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => l.request_ports(),
        (None, Some(b)) => b.request_ports(),
        (None, None) => Vec::new(),
    };
    let Some(request) = ports.iter().find(|(name, _)| *name == port).map(|(_, r)| *r) else {
        let tip = if ports.is_empty() {
            "the Program pushes no requests: it has no `inout [<Request> max <n>]` output".to_owned()
        } else {
            let names: Vec<&str> = ports.iter().map(|(name, _)| name.as_str()).collect();
            format!("the ports that take requests are: {}", names.join(", "))
        };
        return Status::error(UNRESOLVED, format!("`to={port}` takes no requests"), tip);
    };
    let why = cmd.get("why").unwrap_or_default();
    let response = cmd.has("status") || cmd.has("body");
    if response && request != "Fetch" {
        return Status::error(
            UNRESOLVED,
            format!("`to={port}` takes no `status=` or `body=`: they answer a `Fetch`"),
            "leave them out",
        );
    }
    if cmd.has("text") && !matches!(request, "Ask" | "Invoke") {
        return Status::error(
            UNRESOLVED,
            format!("`to={port}` takes no `text=`: it answers an `Ask` or an `Invoke`"),
            "leave it out",
        );
    }
    let asks_only = ["truncated", "by", "model"].into_iter().find(|arg| cmd.has(arg));
    if let Some(arg) = asks_only.filter(|_| request != "Ask") {
        return Status::error(
            UNRESOLVED,
            format!("`to={port}` takes no `{arg}=`: it answers an `Ask`"),
            "leave it out",
        );
    }
    let outcome = match cmd.get("outcome").unwrap_or_default() {
        "refused" => match Refusal::parse(why) {
            Some(r) => Outcome::Refused(r),
            None => return Status::error(UNRESOLVED, format!("`why={why}` is no refusal"), "write why=declined"),
        },
        "failed" => Outcome::Failed(why.to_owned()),
        _ if request == "Ask" => {
            let args = ["text", "truncated", "by", "model"].map(|arg| cmd.get(arg));
            let [text, truncated, by, model] = args;
            return match super::ask::queued(text, truncated, by, model) {
                Ok(reply) => queue(host, port, Queued::Reply(reply)),
                Err((problem, tip)) => Status::error(UNRESOLVED, problem, tip),
            };
        }
        _ if request == "Invoke" => match cmd.get("text") {
            Some(text) => Outcome::Invoked(ToolResult::new(vec![text.to_owned()], 0)),
            None => {
                return Status::error(
                    UNRESOLVED,
                    "an `Invoke`'s `done` needs `text=`",
                    "write text=\"<answer>\"",
                );
            }
        },
        _ if response => {
            let status = match cmd.get("status") {
                None => 200,
                Some(text) => match text.parse().ok().and_then(super::responses::status_of) {
                    Some(n) => n,
                    None => {
                        return Status::error(UNRESOLVED, format!("`status={text}` is no status"), "write status=200");
                    }
                },
            };
            let body = match cmd.get("body") {
                None => Vec::new(),
                Some(path) => match host.files.as_ref().and_then(|read| read(path)) {
                    Some(bytes) => bytes,
                    None => {
                        return Status::error(
                            UNRESOLVED,
                            format!("`body={path}` cannot be read"),
                            "name a file that is there",
                        );
                    }
                },
            };
            Outcome::fetched(status, Vec::new(), body)
        }
        _ => Outcome::Done,
    };
    queue(host, port, Queued::Outcome(outcome))
}

fn queue(host: &mut Host, port: String, answer: Queued) -> Status {
    host.files_out.queued.entry(port).or_default().push_back(answer);
    Status::Ok
}
