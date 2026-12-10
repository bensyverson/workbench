//! The headless host's `Save` (bench/HOST.md `[host.headless]`): `done`, the file kept for `expect saved=` and handed to
//! the writer `wb run --out` gives, unless `respond` queued another answer for its port.

use super::codes::UNRESOLVED;
use super::host::Host;
use super::{Row, Status};
use crate::session_run::EffectEvent;
use std::collections::{BTreeMap, VecDeque};
use wb_abi::schema::save_outcome;
use wb_base::Value;
use wb_run::{Asked, Outcome, Refusal};
use wb_verbs::Command;

/// The most files one command may save before the host stops answering: a Program that saves on every answer never
/// settles.
const MOST_SAVES: usize = 64;

/// Writes a saved file by its name (`wb run --out`); the message when it cannot.
pub(crate) type FileWriter = Box<dyn Fn(&str, &[u8]) -> Result<(), String>>;

#[derive(Default)]
pub(crate) struct Files {
    pub(crate) writer: Option<FileWriter>,
    /// Answers `respond` queued, by port.
    queued: BTreeMap<String, VecDeque<Outcome>>,
    /// The requests pushed on each port since the last `expect effect=` of it, as text.
    pub(crate) asked: BTreeMap<String, Vec<String>>,
    /// Each file saved, by name.
    pub(crate) saved: BTreeMap<String, Vec<u8>>,
    /// The `effect` and `input` rows not yet in a command's block.
    pub(crate) rows: Vec<Row>,
    /// Files saved since the cores last settled.
    pub(crate) count: usize,
}

/// A request as Bench text, its bytes by their count.
fn request_text(asked: &Asked) -> String {
    let field = |name: &str| asked.request.get(name).and_then(Value::as_str).unwrap_or("");
    format!(
        "{}(name: {}, media: {}, bytes: {} bytes)",
        asked.effect.request,
        wb_base::canonical(&Value::string(field("name"))),
        wb_base::canonical(&Value::string(field("media"))),
        asked.bytes().map_or(0, |b| b.len())
    )
}

fn outcome_text(asked: &Asked, outcome: &Outcome) -> String {
    let request = request_text(asked);
    match outcome {
        Outcome::Done => format!(".done(request: {request})"),
        Outcome::Refused(why) => format!(".refused(request: {request}, why: .{})", why.word()),
        Outcome::Failed(why) => format!(
            ".failed(request: {request}, why: {})",
            wb_base::canonical(&Value::string(why.clone()))
        ),
    }
}

impl Host {
    /// The answer to the file offered under `tag`: the queued one for its port, else `done` with the file saved.
    pub(super) fn save_file(&mut self, tag: u32, name: &str, bytes: &[u8]) -> Option<()> {
        let port = self.run.effect_of(tag)?.port.clone();
        self.take_effect_rows();
        self.files_out.count += 1;
        if self.files_out.count > MOST_SAVES {
            if self.files_out.count == MOST_SAVES + 1 {
                self.notes.push(format!(
                    "one command made more than {MOST_SAVES} saves; no more of them are answered"
                ));
            }
            return Some(());
        }
        let mut outcome = self
            .files_out
            .queued
            .get_mut(&port)
            .and_then(VecDeque::pop_front)
            .unwrap_or(Outcome::Done);
        if outcome == Outcome::Done {
            let wrote = self.files_out.writer.as_ref().map_or(Ok(()), |w| w(name, bytes));
            match wrote {
                Ok(()) => {
                    self.files_out.saved.insert(name.to_owned(), bytes.to_vec());
                }
                Err(why) => outcome = Outcome::Failed(why),
            }
        }
        let f = self.run.effect_answered(tag, outcome);
        self.carry_run_later(f);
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

/// `respond to=<port> outcome=<case> [why=<why>]`: the answer to the next request on the port.
pub(crate) fn respond(host: &mut Host, cmd: &Command) -> Status {
    let port = cmd.get("to").unwrap_or_default().to_owned();
    let ports = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => l.request_ports(),
        (None, Some(b)) => b.request_ports(),
        (None, None) => Vec::new(),
    };
    if !ports.contains(&port) {
        let tip = if ports.is_empty() {
            "the Program pushes no requests: it has no `inout [Save max <n>]` output".to_owned()
        } else {
            format!("the ports that take requests are: {}", ports.join(", "))
        };
        return Status::error(UNRESOLVED, format!("`to={port}` takes no requests"), tip);
    }
    let why = cmd.get("why").unwrap_or_default();
    let outcome = match cmd.get("outcome").unwrap_or_default() {
        "refused" => match Refusal::parse(why) {
            Some(r) => Outcome::Refused(r),
            None => return Status::error(UNRESOLVED, format!("`why={why}` is no refusal"), "write why=declined"),
        },
        "failed" => Outcome::Failed(why.to_owned()),
        _ => Outcome::Done,
    };
    host.files_out.queued.entry(port).or_default().push_back(outcome);
    Status::Ok
}
