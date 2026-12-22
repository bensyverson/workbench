//! Which kind a local server is: `server/discover` first, and `initialize` where the answer is no modern one, or none
//! comes. Told what came in; says what goes out.

use super::rpc::{self, Answer, Incoming};
use super::{legacy, modern};
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Era {
    Modern,
    Legacy(&'static str),
}

pub(crate) enum Probed {
    Send(String),
    /// Start the process again: what follows is for the new one.
    Restart,
    Decided(Era),
    /// Why the server is refused.
    Refused(String),
}

/// What came to the probe, a line already read.
pub(crate) enum Heard {
    Message(Incoming),
    /// The time for an answer to `server/discover` passed.
    Quiet,
    Ended,
}

#[derive(Default)]
pub(crate) struct Probe {
    /// The id of each request that awaits its answer.
    discover: Option<u64>,
    initialize: Option<u64>,
    refused_initialize: bool,
    restarted: bool,
}

fn refused(why: impl Into<String>) -> Vec<Probed> {
    vec![Probed::Refused(why.into())]
}

impl Probe {
    /// The probe and its first line, under the next of `ids`.
    pub(crate) fn new(ids: &mut u64) -> (Probe, String) {
        *ids += 1;
        let probe = Probe {
            discover: Some(*ids),
            ..Probe::default()
        };
        (probe, rpc::request(*ids, "server/discover", modern::params([])))
    }

    fn initialize(&mut self, ids: &mut u64) -> Probed {
        *ids += 1;
        self.initialize = Some(*ids);
        Probed::Send(rpc::request(*ids, "initialize", legacy::initialize_params()))
    }

    pub(crate) fn heard(&mut self, heard: Heard, ids: &mut u64) -> Vec<Probed> {
        match heard {
            Heard::Message(Incoming::Request { id, method }) => {
                vec![Probed::Send(rpc::to_their_request(id, &method))]
            }
            Heard::Message(Incoming::Notification) => Vec::new(),
            Heard::Message(Incoming::Reply { id, answer }) => {
                let asked = |a: Option<u64>| a.is_some_and(|a| rpc::id_value(a) == id);
                let (discover, initialize) = (asked(self.discover), asked(self.initialize));
                if discover {
                    self.discover = None;
                    self.discovered(answer, ids)
                } else if initialize {
                    self.initialize = None;
                    self.initialized(answer)
                } else {
                    Vec::new()
                }
            }
            Heard::Quiet if self.initialize.is_none() && !self.refused_initialize => vec![self.initialize(ids)],
            Heard::Quiet => Vec::new(),
            Heard::Ended if !self.restarted => {
                *self = Probe {
                    restarted: true,
                    ..Probe::default()
                };
                vec![Probed::Restart, self.initialize(ids)]
            }
            Heard::Ended => refused("it ended while starting"),
        }
    }

    fn discovered(&mut self, answer: Answer, ids: &mut u64) -> Vec<Probed> {
        const NO_VERSION: &str = "it speaks no version of MCP that this client does";
        match answer {
            Answer::Result(result) if result.get("supportedVersions").and_then(Value::as_array).is_some() => {
                match modern::supports(result.get("supportedVersions")) {
                    true => vec![Probed::Decided(Era::Modern)],
                    false => refused(NO_VERSION),
                }
            }
            Answer::Error {
                code: Some(-32022),
                data,
            } => match modern::supports(data.as_ref().and_then(|d: &Value| d.get("supported"))) {
                true => vec![Probed::Decided(Era::Modern)],
                false => refused(NO_VERSION),
            },
            Answer::Error { code: Some(code), .. } if modern::is_error_code(code) => {
                vec![Probed::Decided(Era::Modern)]
            }
            _ if self.refused_initialize => refused("it answered neither `server/discover` nor `initialize`"),
            _ if self.initialize.is_some() => Vec::new(),
            _ => vec![self.initialize(ids)],
        }
    }

    fn initialized(&mut self, answer: Answer) -> Vec<Probed> {
        match answer {
            Answer::Result(result) => match legacy::version_of(&result) {
                Some(version) => vec![
                    Probed::Send(rpc::notification(legacy::INITIALIZED, None)),
                    Probed::Decided(Era::Legacy(version)),
                ],
                None => refused("it speaks no version of MCP that this client does"),
            },
            // a slow modern server refuses `initialize` and may yet answer the probe
            _ if self.discover.is_some() => {
                self.refused_initialize = true;
                Vec::new()
            }
            _ => refused("it answered neither `server/discover` nor `initialize`"),
        }
    }
}
