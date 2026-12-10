//! The verbs: each one's name, arguments, rules and surfaces. This table is the single source of the command set.

use crate::command::Command;
use crate::error::{U002, U003, U005, U006, U007, U008, VerbError, nearest};

/// One verb of the command set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verb {
    Open,
    Set,
    Control,
    Show,
    Reveal,
    Book,
    Edit,
    Action,
    Seek,
    Pause,
    Resume,
    Play,
    Ask,
    Wait,
    Press,
    Hold,
    Release,
    Drag,
    Key,
    Print,
    Diagnostics,
    Layouts,
    Audio,
    Shot,
    Expect,
    Names,
    Record,
    Now,
    Pick,
    Drop,
    Respond,
}

/// Where a command may come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// A `wb:` link in a book page.
    Link,
    /// A line of `wb run`'s script or terminal.
    Headless,
    /// A line sent to a live page.
    Bridge,
    /// The in-page agent's `run` verb.
    Agent,
}

impl Surface {
    pub fn name(self) -> &'static str {
        match self {
            Surface::Link => "link",
            Surface::Headless => "headless",
            Surface::Bridge => "bridge",
            Surface::Agent => "agent",
        }
    }
}

/// The surfaces a verb is carried by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surfaces {
    pub link: bool,
    pub headless: bool,
    pub bridge: bool,
    pub agent: bool,
}

impl Surfaces {
    pub fn allows(self, surface: Surface) -> bool {
        match surface {
            Surface::Link => self.link,
            Surface::Headless => self.headless,
            Surface::Bridge => self.bridge,
            Surface::Agent => self.agent,
        }
    }
}

const ALL: Surfaces = Surfaces {
    link: true,
    headless: true,
    bridge: true,
    agent: true,
};
/// Not a link: the commands that write a file or assert belong to a run, never to a page's button.
const NO_LINK: Surfaces = Surfaces { link: false, ..ALL };
/// No link and no agent: the agent has no file system to write to.
const FILES: Surfaces = Surfaces {
    link: false,
    agent: false,
    ..ALL
};
/// The wall clock is the page's own: only a headless run sets it.
const HEADLESS_ONLY: Surfaces = Surfaces {
    link: false,
    headless: true,
    bridge: false,
    agent: false,
};
/// `ask` hands a question to the in-page agent, so the agent never sends it to itself.
const NO_AGENT: Surfaces = Surfaces { agent: false, ..ALL };

/// How many of a group's arguments a command gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    ExactlyOne,
    AtMostOne,
}

/// Arguments of which a command gives one (or at most one).
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub args: &'static [&'static str],
    pub need: Need,
}

/// A rule across arguments that counts alone cannot say.
pub type Rule = fn(&Command) -> Result<(), VerbError>;

/// A verb's arguments: each of `required` must be given; each of `groups` as its `need` says; `optional` may be.
pub struct VerbSpec {
    pub verb: Verb,
    pub name: &'static str,
    /// What the verb does, in a line (the help's and `names`' wording).
    pub summary: &'static str,
    pub required: &'static [&'static str],
    pub groups: &'static [Group],
    pub optional: &'static [&'static str],
    /// Whether it takes bare `<field>=<value>` arguments of any name it does not name itself: a `.record`
    /// Control is played by its record's fields.
    pub fields: bool,
    pub surfaces: Surfaces,
    pub rule: Option<Rule>,
}

impl VerbSpec {
    /// Every argument name the verb takes: required, then each group's, then optional.
    pub fn arg_names(&self) -> impl Iterator<Item = &'static str> + use<> {
        let (required, optional) = (self.required, self.optional);
        let groups = self.groups;
        required
            .iter()
            .copied()
            .chain(groups.iter().flat_map(|g| g.args.iter().copied()))
            .chain(optional.iter().copied())
    }
}

const fn one(args: &'static [&'static str]) -> Group {
    Group {
        args,
        need: Need::ExactlyOne,
    }
}

const fn at_most_one(args: &'static [&'static str]) -> Group {
    Group {
        args,
        need: Need::AtMostOne,
    }
}

const ELEMENT: &[&str] = &["el", "label", "grip", "at"];
const SUBJECTS: &[&str] = &[
    "out", "text", "pane", "path", "state", "store", "effect", "saved", "audio", "diag",
];
const COMPARATORS: &[&str] = &["value", "above", "below", "has", "lacks", "changed"];

#[allow(clippy::too_many_arguments)]
const fn spec(
    verb: Verb,
    name: &'static str,
    summary: &'static str,
    required: &'static [&'static str],
    groups: &'static [Group],
    optional: &'static [&'static str],
    surfaces: Surfaces,
    rule: Option<Rule>,
) -> VerbSpec {
    VerbSpec {
        verb,
        name,
        summary,
        required,
        groups,
        optional,
        fields: false,
        surfaces,
        rule,
    }
}

/// A spec that also takes bare `<field>=<value>` arguments: a `.record` Control is played by its record's fields.
const fn with_fields(s: VerbSpec) -> VerbSpec {
    VerbSpec { fields: true, ..s }
}

/// The verbs: the book's thirteen in the order BOOK.md lists them, then the run verbs.
pub const VERBS: &[VerbSpec] = &[
    spec(
        Verb::Open,
        "open",
        "open a pub let or a package example, as the picker does",
        &["name"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Set,
        "set",
        "write a param's literal, or a builder literal by key path",
        &["value"],
        &[one(&["param", "path"])],
        &[],
        ALL,
        None,
    ),
    with_fields(spec(
        Verb::Control,
        "control",
        "play a Control through the generated form, as a person would",
        &["name"],
        &[],
        &["value", "press", "index", "hold"],
        ALL,
        Some(control_rule),
    )),
    spec(
        Verb::Show,
        "show",
        "bring a pane to front",
        &["pane"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Reveal,
        "reveal",
        "select a name or a text in the Editor",
        &["file"],
        &[one(&["name", "find"])],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Book,
        "book",
        "turn to a book page, or a heading of it",
        &["page"],
        &[],
        &["at"],
        ALL,
        None,
    ),
    spec(
        Verb::Edit,
        "edit",
        "one undoable text edit",
        &["file", "find", "with"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(Verb::Action, "action", "run an action", &["name"], &[], &[], ALL, None),
    spec(
        Verb::Seek,
        "seek",
        "move the timeline to a time",
        &["t"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(Verb::Pause, "pause", "pause the timeline", &[], &[], &[], ALL, None),
    spec(Verb::Resume, "resume", "resume the timeline", &[], &[], &[], ALL, None),
    spec(
        Verb::Play,
        "play",
        "play a run log from its start",
        &["log"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Ask,
        "ask",
        "hand a question to the agent",
        &["q"],
        &[],
        &[],
        NO_AGENT,
        None,
    ),
    spec(
        Verb::Wait,
        "wait",
        "run the clock forward some seconds",
        &["for"],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Press,
        "press",
        "pointer down and up on an element at one instant",
        &[],
        &[one(ELEMENT)],
        &["view"],
        ALL,
        Some(element_rule),
    ),
    spec(
        Verb::Hold,
        "hold",
        "pointer down on an element, up after `for` seconds if given",
        &[],
        &[one(ELEMENT)],
        &["view", "for"],
        ALL,
        Some(element_rule),
    ),
    spec(
        Verb::Release,
        "release",
        "pointer up on an element, or on every held one",
        &[],
        &[at_most_one(ELEMENT)],
        &["view"],
        ALL,
        Some(element_rule),
    ),
    spec(
        Verb::Drag,
        "drag",
        "drag an element to a point, by an offset or along a path, and release",
        &[],
        &[one(ELEMENT), one(&["to", "by", "path"])],
        &["view", "steps"],
        ALL,
        Some(element_rule),
    ),
    spec(
        Verb::Key,
        "key",
        "key down, and up after `for` seconds if given",
        &["code"],
        &[],
        &["for"],
        ALL,
        None,
    ),
    spec(
        Verb::Print,
        "print",
        "each pane as text",
        &[],
        &[],
        &["pane", "tab"],
        ALL,
        None,
    ),
    spec(
        Verb::Diagnostics,
        "diagnostics",
        "the page's Diagnostics rows",
        &[],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Layouts,
        "layouts",
        "the layout per screen size",
        &[],
        &[],
        &["size"],
        ALL,
        None,
    ),
    spec(
        Verb::Audio,
        "audio",
        "peak, RMS and pitch of the sound since the last read",
        &[],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Shot,
        "shot",
        "write the panes at this instant to files",
        &["file"],
        &[],
        &["pane"],
        FILES,
        None,
    ),
    spec(
        Verb::Expect,
        "expect",
        "an assertion about a subject: its failure fails the command",
        &[],
        &[one(SUBJECTS)],
        &["value", "within", "above", "below", "has", "lacks", "changed", "tab"],
        NO_LINK,
        Some(expect_rule),
    ),
    spec(
        Verb::Names,
        "names",
        "everything addressable, as ready lines",
        &[],
        &[],
        &[],
        ALL,
        None,
    ),
    spec(
        Verb::Record,
        "record",
        "write the session's run record to a file",
        &["file"],
        &[],
        &[],
        FILES,
        None,
    ),
    spec(
        Verb::Now,
        "now",
        "set the wall clock a `WallTime` reads",
        &["at"],
        &[],
        &[],
        HEADLESS_ONLY,
        None,
    ),
    spec(
        Verb::Pick,
        "pick",
        "play a `.file` Control a file, as if a person picked it",
        &["input", "path"],
        &[],
        &["media"],
        FILES,
        None,
    ),
    spec(
        Verb::Drop,
        "drop",
        "drop a file on an element that takes drops, as if a person dragged it there",
        &["path"],
        &[one(ELEMENT)],
        &["view", "media"],
        FILES,
        Some(element_rule),
    ),
    spec(
        Verb::Respond,
        "respond",
        "set how the host answers the next request on a port",
        &["to", "outcome"],
        &[],
        &["why"],
        HEADLESS_ONLY,
        Some(respond_rule),
    ),
];

impl Verb {
    pub fn spec(self) -> &'static VerbSpec {
        VERBS.iter().find(|s| s.verb == self).expect("every verb has a spec")
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn from_name(name: &str) -> Option<Verb> {
        VERBS.iter().find(|s| s.name == name).map(|s| s.verb)
    }
}

fn arg_list(names: &[&str]) -> String {
    names.join("= or ") + "="
}

impl VerbSpec {
    /// Whether an argument named `name` may be added to `have`: it must be new and the verb's own.
    pub(crate) fn admit(&self, have: &[crate::command::Arg], name: &str) -> Result<(), VerbError> {
        self.admit_arg(have, name).map_err(|e| e.of_verb(self.verb))
    }

    fn admit_arg(&self, have: &[crate::command::Arg], name: &str) -> Result<(), VerbError> {
        if have.iter().any(|a| a.name == name) {
            return Err(VerbError::new(
                U003,
                format!("argument `{name}` twice"),
                format!("give `{name}=` once"),
            ));
        }
        // a verb with `fields` takes any name it does not name itself: a record Control's fields
        if self.fields && !self.arg_names().any(|n| n == name) {
            return Ok(());
        }
        if self.arg_names().any(|n| n == name) {
            return Ok(());
        }
        let list = if self.arg_names().next().is_none() {
            "none".to_owned()
        } else {
            self.arg_names().collect::<Vec<_>>().join(", ")
        };
        let tip = match nearest(name, self.arg_names()) {
            Some(near) => format!("did you mean `{near}`?"),
            None => format!("{} takes: {list}", self.name),
        };
        Err(VerbError::new(
            U002,
            format!("unknown argument `{name}` for {} (arguments: {list})", self.name),
            tip,
        ))
    }

    /// The counts and the verb's own rule, once every argument is in.
    pub(crate) fn check(&self, cmd: &Command) -> Result<(), VerbError> {
        self.check_args(cmd).map_err(|e| e.of_verb(self.verb))
    }

    fn check_args(&self, cmd: &Command) -> Result<(), VerbError> {
        for r in self.required {
            if !cmd.has(r) {
                return Err(VerbError::new(
                    U005,
                    format!("{} needs {r}=", self.name),
                    format!("write {r}=<value>"),
                ));
            }
        }
        for g in self.groups {
            let given = g.args.iter().filter(|k| cmd.has(k)).count();
            let list = arg_list(g.args);
            if given > 1 {
                return Err(VerbError::new(
                    U007,
                    format!("{} takes {list}, not both", self.name),
                    "keep one of them",
                ));
            }
            if given == 0 && g.need == Need::ExactlyOne {
                return Err(VerbError::new(
                    U006,
                    format!("{} needs {list}", self.name),
                    format!("write one of {}", g.args.join(", ")),
                ));
            }
        }
        match self.rule {
            Some(rule) => rule(cmd),
            None => Ok(()),
        }
    }
}

fn rule_error(message: impl Into<String>, tip: impl Into<String>) -> Result<(), VerbError> {
    Err(VerbError::new(U008, message, tip))
}

fn control_rule(c: &Command) -> Result<(), VerbError> {
    // a bare `<field>=<value>` argument is a record Control's field: any name the verb does not name; `value=`
    // among them is a field named `value`, not the slider form
    let fields = c.args.iter().any(|a| !c.verb.spec().arg_names().any(|n| n == a.name));
    let forms = [
        c.has("value") || fields,
        c.has("press"),
        c.has("index") || c.has("hold"),
    ];
    if forms.iter().filter(|f| **f).count() != 1 {
        return rule_error(
            "control takes one of value=, press=, index=&hold= or a record Control's fields",
            "value= sets a slider or field, press= taps a button, index= with hold= holds one of a pad's inputs for hold= seconds; a `.record` Control takes each field it plays as <field>=<value>, a field left out taking its default",
        );
    }
    if c.has("index") != c.has("hold") {
        return rule_error(
            "control index= and hold= go together",
            "write both: index=<n> hold=<seconds>",
        );
    }
    Ok(())
}

fn element_rule(c: &Command) -> Result<(), VerbError> {
    let name = c.verb.name();
    if c.has("at") && !c.has("view") {
        return rule_error(
            format!("{name} at= needs view="),
            "a place is a point in a view: view=<pane> at=<x>,<y>",
        );
    }
    if c.has("view") && !(c.has("label") || c.has("at")) {
        return rule_error(
            format!("{name} view= goes with label= or at="),
            "el=<view>/<key> already names its view; drop view=",
        );
    }
    Ok(())
}

/// `respond outcome=` is one of the outcome union's cases, and `why=` is what that case carries.
fn respond_rule(c: &Command) -> Result<(), VerbError> {
    const REFUSALS: [&str; 3] = ["notOffered", "declined", "tooLarge"];
    let why = c.get("why");
    match c.get("outcome").unwrap_or_default() {
        "done" if why.is_some() => rule_error("outcome=done takes no why=", "leave why= out"),
        "done" => Ok(()),
        "refused" => match why {
            Some(w) if REFUSALS.contains(&w) => Ok(()),
            Some(_) => rule_error(
                format!("outcome=refused takes why= {}", REFUSALS.join(", ")),
                "write why=declined",
            ),
            None => rule_error(
                "outcome=refused needs why=",
                format!("write why= {}", REFUSALS.join(", ")),
            ),
        },
        "failed" if why.is_none() => rule_error("outcome=failed needs why=", "write why=\"<what went wrong>\""),
        "failed" => Ok(()),
        _ => rule_error("outcome= is done, refused or failed", "write outcome=done"),
    }
}

fn expect_rule(c: &Command) -> Result<(), VerbError> {
    let subject = SUBJECTS.iter().find(|s| c.has(s)).copied().unwrap_or_default();
    if !COMPARATORS.iter().any(|k| c.has(k)) && !matches!(subject, "audio" | "diag") {
        return rule_error(
            format!(
                "expect {subject}= needs a comparator ({})",
                COMPARATORS.join("=, ") + "="
            ),
            "say what to compare it with: value=<x>, above=<x>, has=<words>, changed=yes",
        );
    }
    // above= with below= is a range, one comparator; every other pair contradicts or repeats
    let kinds = [
        c.has("value"),
        c.has("above") || c.has("below"),
        c.has("has"),
        c.has("lacks"),
        c.has("changed"),
    ];
    if kinds.iter().filter(|k| **k).count() > 1 {
        return rule_error(
            "expect takes one comparator, not both: value=, above= (with below= for a range), has=, lacks= or changed=",
            "keep one; above=<x> below=<y> together is a range, and both must hold",
        );
    }
    if c.has("within") && !c.has("value") {
        return rule_error(
            "expect within= goes with value=",
            "within= is the tolerance of value=<x>",
        );
    }
    if let Some(v) = c.get("changed")
        && !matches!(v, "yes" | "no")
    {
        return rule_error(
            format!("expect changed= is yes or no, not `{v}`"),
            "write changed=yes or changed=no",
        );
    }
    Ok(())
}
