//! A tool call on its way (bench/HOST.md `[host.invoke]`): who carries it, the listing of its server it waits for, and
//! what it is then held for. What a listing and a reply mean is the place's caller's to say (`wb_host::caller`).

use super::SessionRun;
use crate::chrome::held_text::HeldFor;
use std::collections::{BTreeMap, BTreeSet};
use wb_abi::{Frame, Request};
use wb_base::Value;
use wb_host::Place;
use wb_host::caller::{Listing, Reply, Stopped, ToolCaller, tool_caller};
use wb_host::tool::ToolEffect;
use wb_run::{Asked, Outcome, Refusal};

/// What a request is held for. It is judged once and travels with the request: whether a read is vouched for is
/// learned as the run goes, so nothing further on can tell from the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judged {
    /// It only reads, and whoever had to vouch for that has.
    Passes,
    /// It may change something.
    Write,
    /// The Program says it only reads, and nothing else does.
    UnvouchedRead,
}

impl Judged {
    /// By what the request says of itself, which is all there is where nothing can be asked.
    pub(crate) fn of(request: &Value) -> Judged {
        if wb_host::writes(request) {
            Judged::Write
        } else {
            Judged::Passes
        }
    }

    /// Why the person is asked; `None` where they are not.
    pub(super) fn held_for(self) -> Option<HeldFor> {
        match self {
            Judged::Passes => None,
            Judged::Write => Some(HeldFor::Write),
            Judged::UnvouchedRead => Some(HeldFor::UnvouchedRead),
        }
    }

    /// What the reply is read as: what is not vouched for may have changed something.
    pub(crate) fn effect(self) -> ToolEffect {
        match self {
            Judged::Passes => ToolEffect::Reads,
            Judged::Write | Judged::UnvouchedRead => ToolEffect::Writes,
        }
    }
}

/// The servers a headless host calls for real, each with the tools its listing says only read: what the run is told
/// as it opens, and judges their calls by.
#[derive(Clone, Debug, Default)]
pub struct LiveReads(pub BTreeMap<String, BTreeSet<String>>);

/// A listing asked of the page and not answered, with the calls that wait for it in push order.
struct Out {
    tag: u32,
    server: String,
    calls: Vec<Asked>,
}

#[derive(Default)]
pub(super) struct Tools {
    /// One at most for a server.
    out: Vec<Out>,
    /// Never reset, so that an answer for a run that is gone names none.
    last_tag: u32,
    /// The tools, by server and name, a listing has proven only read.
    vouched: BTreeSet<(String, String)>,
    /// What the reply of each call handed over is read as, by the call's tag.
    pub(super) read_as: BTreeMap<u32, ToolEffect>,
    /// What each request a headless host was handed was judged, by its tag.
    pub(super) handed_as: BTreeMap<u32, Judged>,
}

impl Tools {
    pub(super) fn forget_run(&mut self) {
        self.out.clear();
        self.vouched.clear();
        self.read_as.clear();
        self.handed_as.clear();
    }
}

fn named<'v>(request: &'v Value, key: &str) -> &'v str {
    request
        .get("to")
        .and_then(|t| t.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn server_and_tool(request: &Value) -> (String, String) {
    (named(request, "server").to_owned(), named(request, "name").to_owned())
}

pub(super) fn refusal(why: Stopped) -> Outcome {
    Outcome::Refused(match why {
        Stopped::NotOffered => Refusal::NotOffered,
        Stopped::Declined => Refusal::Declined,
        Stopped::TooLarge => Refusal::TooLarge,
        Stopped::Limited => Refusal::Limited,
    })
}

impl SessionRun {
    /// Says which servers are called for real, before the run opens and so before anything is judged.
    pub(crate) fn with_live_reads(mut self, reads: LiveReads) -> SessionRun {
        self.live_reads = reads;
        self
    }

    /// Whether calls to the server `server` are judged by a listing.
    pub(crate) fn judges_live(&self, server: &str) -> bool {
        self.live_reads.0.contains_key(server)
    }

    /// What `request` is held for, where nobody has a listing to ask for: its own word, but that a tool of a server
    /// called for real is not taken to only read where that server's listing does not say so.
    pub(super) fn judged(&self, request: &Value) -> Judged {
        match (Judged::of(request), self.live_reads.0.get(named(request, "server"))) {
            (Judged::Passes, Some(reads)) if !reads.contains(named(request, "name")) => Judged::UnvouchedRead,
            (judged, _) => judged,
        }
    }

    /// The judgment the request under `tag` was handed to a headless host with.
    pub(crate) fn judged_of(&self, tag: u32) -> Judged {
        let judged = self.effects.tools.handed_as.get(&tag).copied();
        judged.unwrap_or(Judged::Write)
    }

    /// Who calls this session's tools: the place's caller, where something outside carries for it.
    pub(super) fn caller(&self) -> Option<&'static dyn ToolCaller> {
        self.tool_performer.then(|| tool_caller(self.host.place())).flatten()
    }

    /// An `Invoke` the run judged (`Asked::problem`). The headless host answers it, and takes the Program's word for
    /// what it changes but for a server it calls for real. A page first has its server listed.
    pub(super) fn invoke(&mut self, asked: Asked) {
        if let Some(why) = asked.problem() {
            let why = why.to_owned();
            return self.effects.answer(asked, Outcome::Failed(why));
        }
        if asked.too_large() {
            return self.effects.answer(asked, Outcome::Refused(Refusal::TooLarge));
        }
        let judged = self.judged(&asked.request);
        let t = asked.t;
        if self.host.place() == Place::Headless {
            return self.once_stored(asked, judged, t);
        }
        let Some(caller) = self.caller() else {
            return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
        };
        if let Some(why) = caller.refused(&asked.request) {
            return self.effects.answer(asked, refusal(why));
        }
        let (server, tool) = server_and_tool(&asked.request);
        let tools = &mut self.effects.tools;
        if let Some(out) = tools.out.iter_mut().find(|o| o.server == server) {
            out.calls.push(asked);
            return;
        }
        if judged == Judged::Passes && tools.vouched.contains(&(server.clone(), tool)) {
            return self.once_stored(asked, judged, t);
        }
        tools.last_tag += 1;
        let tag = tools.last_tag;
        tools.out.push(Out {
            tag,
            server: server.clone(),
            calls: vec![asked],
        });
        self.effects.out.push(Request::ListTools { tag, server });
    }

    /// What the page said of the listing under `tag`: the calls that waited for it go on, in the order they were pushed.
    /// `None` when this run waits for no such listing.
    pub fn listed_frame(&mut self, tag: u32, reply: &str) -> Option<Frame> {
        let at = self.effects.tools.out.iter().position(|o| o.tag == tag)?;
        let out = self.effects.tools.out.remove(at);
        for asked in out.calls {
            if self.wanted(&asked) {
                self.listed(asked, reply);
            }
        }
        Some(self.effects_frame())
    }

    fn listed(&mut self, asked: Asked, reply: &str) {
        let Some(caller) = self.caller() else {
            return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered));
        };
        let tool = server_and_tool(&asked.request);
        let vouched = &mut self.effects.tools.vouched;
        match caller.listing(&asked.request, reply) {
            // the run's own answer, so that a Program that asks again on it comes to rest (`answers.rs`)
            Listing::NotOffered => return self.effects.answer(asked, Outcome::Refused(Refusal::NotOffered)),
            Listing::ReadsOnly => {
                vouched.insert(tool.clone());
            }
            Listing::SaysOtherwise => {
                vouched.remove(&tool);
            }
            Listing::Silent => {}
        }
        let judged = match Judged::of(&asked.request) {
            Judged::Passes if !vouched.contains(&tool) => Judged::UnvouchedRead,
            judged => judged,
        };
        let t = self.run_t();
        self.once_stored(asked, judged, t);
    }

    /// The outcome of the tool call under `tag`, from the place's reply.
    pub(super) fn called(&mut self, tag: u32, asked: &Asked, reply: &str) -> Outcome {
        // what is not known to have been a read may have changed something
        let effect = self.effects.tools.read_as.remove(&tag).unwrap_or(ToolEffect::Writes);
        let Some(caller) = self.caller() else {
            return Outcome::Failed("interrupted".to_string());
        };
        match caller.read(&asked.request, effect, reply) {
            Reply::Answered(result) => Outcome::Invoked(result),
            Reply::Refused(why) => refusal(why),
            Reply::Failed(why) => Outcome::Failed(why),
        }
    }
}
