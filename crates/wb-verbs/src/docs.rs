//! What each verb and argument means, in the words `wb help run-verbs` prints: units, windows and naming that a reader
//! otherwise learns by probing. The page is generated from the verb table plus this one (`page`), so a verb or an argument
//! added to the table without a line here fails a test, and a line here for something the table lacks fails another.

use crate::verb::{VERBS, Verb, VerbSpec};

/// One argument's meaning, for every verb in `verbs` that takes it.
pub struct ArgDoc {
    pub verbs: &'static [Verb],
    pub arg: &'static str,
    pub doc: &'static str,
}

const fn arg(verbs: &'static [Verb], arg: &'static str, doc: &'static str) -> ArgDoc {
    ArgDoc { verbs, arg, doc }
}

/// The gestures that name an element.
const GESTURES: &[Verb] = &[Verb::Press, Verb::Hold, Verb::Release, Verb::Drag, Verb::Drop];

pub const ARG_DOCS: &[ArgDoc] = &[
    arg(
        &[Verb::Open],
        "name",
        "a `pub let` or a package example, as `names` lists it",
    ),
    arg(
        &[Verb::Set],
        "value",
        "the literal to write: a number, or a member as `.name`; it must still check",
    ),
    arg(
        &[Verb::Set],
        "param",
        "a `param` let by name (`<part>.<name>` in a workbench file): a slider's release",
    ),
    arg(
        &[Verb::Set],
        "path",
        "a builder literal: `<let>.<key path>`, the entry's top-level `let` (a workbench file: the part's name) then the builder's keys; `names` lists them",
    ),
    arg(
        &[Verb::Pick],
        "input",
        "a `.file` Control by its name (`<part>.<control>` in a workbench file)",
    ),
    arg(
        &[Verb::Pick, Verb::Drop],
        "path",
        "the file to give, or several with `multiple: true`, as `<file>,<file>`; a comma in a name is written `\\,`; read relative to where `wb run` runs",
    ),
    arg(
        &[Verb::Pick, Verb::Drop],
        "media",
        "the media type the place would report for each file; without it the extension names one (`\"\"` when unknown)",
    ),
    arg(
        &[Verb::Control],
        "name",
        "a Control by name (`<part>.<control>` in a workbench file)",
    ),
    arg(
        &[Verb::Control],
        "value",
        "a slider's or field's value, a member as `.name`, a vector as `<x>,<y>`",
    ),
    arg(&[Verb::Control], "press", "a button of the Control, by its name: a tap"),
    arg(
        &[Verb::Control],
        "index",
        "a trigger of a `.triggers` Control, by its index (a `.record` Control's field named `index` is its own)",
    ),
    arg(
        &[Verb::Control],
        "hold",
        "seconds of the clock the trigger stays down (0 is a tap), with index= (a `.record` Control's `hold` field is its own)",
    ),
    arg(
        &[Verb::Show],
        "pane",
        "a pane by name: a view is `<part>.<view>`, as `names` lists it",
    ),
    arg(&[Verb::Reveal, Verb::Edit], "file", "a file of the workbench, by path"),
    arg(&[Verb::Reveal], "name", "a declaration's name, selected in the Editor"),
    arg(
        &[Verb::Reveal, Verb::Edit],
        "find",
        "a text that occurs exactly once in the file (more or fewer is refused)",
    ),
    arg(
        &[Verb::Edit],
        "with",
        "the text that replaces `find=`; the edited file must still check",
    ),
    arg(&[Verb::Book], "page", "a page of the workbench's book"),
    arg(&[Verb::Book], "at", "a heading of that page"),
    arg(&[Verb::Action], "name", "an action by name: the Run pane's button"),
    arg(
        &[Verb::Seek],
        "t",
        "seconds of run time (`1.5` or `3/4`); the run pauses there, as scrubbing does",
    ),
    arg(&[Verb::Play], "log", "a run log file, played from its start"),
    arg(
        &[Verb::Ask],
        "q",
        "the question; headless answers a note, there is no model",
    ),
    arg(
        &[Verb::Wait],
        "for",
        "seconds the clock runs forward (`0.5` or `1/2`); an hour is the most",
    ),
    arg(
        GESTURES,
        "el",
        "an element by key path: `<pane>/<key>/<key>` (`names` lists them); an unkeyed node is its place among its siblings; one drawn over entirely by another, or under a transform a pointer cannot be aimed through, is refused with the reason (`names` prints it as a comment)",
    ),
    arg(
        GESTURES,
        "label",
        "an element by the text a person reads on it; two matches are refused and listed",
    ),
    arg(
        GESTURES,
        "grip",
        "a Grip by the literal it writes, the address `names` lists",
    ),
    arg(
        GESTURES,
        "at",
        "a place, with view=: `<x>,<y>` in the view's frame units (the units the author wrote), else CSS pixels from the box's top left; the element drawn last there takes the gesture, as under a person's pointer",
    ),
    arg(
        GESTURES,
        "view",
        "the pane that at= or label= looks in; el= already names its own",
    ),
    arg(
        &[Verb::Hold, Verb::Key],
        "for",
        "seconds the clock runs before the release; without it the key or pointer stays down until `release`",
    ),
    arg(
        &[Verb::Drag],
        "to",
        "the destination, `<x>,<y>` in the view's frame units",
    ),
    arg(
        &[Verb::Drag],
        "by",
        "an offset from the element's landed point, `<dx>,<dy>` in frame units",
    ),
    arg(
        &[Verb::Drag],
        "path",
        "points to go through, `<x>,<y>;<x>,<y>;...`, in frame units",
    ),
    arg(
        &[Verb::Drag],
        "steps",
        "moves for each leg of the path, one per display frame (default 1)",
    ),
    arg(
        &[Verb::Key],
        "code",
        "a `KeyboardEvent.code`: `KeyZ`, `Digit1`, `Space`, `ArrowUp`; one the run routes (a Control's `key:`), else the refusal lists them",
    ),
    arg(
        &[Verb::Print, Verb::Shot],
        "pane",
        "one pane or one part; without it every pane",
    ),
    arg(
        &[Verb::Print, Verb::Expect],
        "tab",
        "with `pane=`: a panel reads its shown tab and every tab's label; `tab=<label>` shows that tab instead",
    ),
    arg(
        &[Verb::Layouts],
        "size",
        "one size, `<w>x<h>` in whole pixels; without it three defaults",
    ),
    arg(
        &[Verb::Shot, Verb::Record],
        "file",
        "the path to write, relative to where `wb run` was started; `shot` writes one file per pane, named from it",
    ),
    arg(
        &[Verb::Now],
        "at",
        "an instant, `<yyyy>-<mm>-<dd>T<hh>:<mm>:<ss>` and a zone (`Z`, `+<hh>:<mm>` or `-<hh>:<mm>`): from here the wall clock reads it, in that zone, and moves with the run's T",
    ),
    arg(
        &[Verb::Expect],
        "out",
        "an output (`<part>.<output>` in a workbench file)",
    ),
    arg(&[Verb::Expect], "text", "a part's text hook, all its lines"),
    arg(&[Verb::Expect], "pane", "what `print pane=` shows, all its lines"),
    arg(
        &[Verb::Expect],
        "store",
        "the value `--store` keeps for a `persist` field (a workbench's is `<part>.<field>`), as JSON",
    ),
    arg(
        &[Verb::Expect],
        "effect",
        "the requests pushed on a port (`<part>.<port>` in a workbench file) since the last `expect effect=` of it, as text, one a line; value= compares their count",
    ),
    arg(
        &[Verb::Expect],
        "saved",
        "the file a `Save` gave, by its name: has= searches its text, value= compares its size in bytes",
    ),
    arg(
        &[Verb::Respond],
        "to",
        "an event output of `step` that takes requests (`<part>.<port>` in a workbench file)",
    ),
    arg(&[Verb::Respond], "outcome", "`done`, `refused` or `failed`"),
    arg(
        &[Verb::Respond],
        "why",
        "with refused, `notOffered`, `declined`, `tooLarge` or `limited`; with failed, the words (quote them)",
    ),
    arg(
        &[Verb::Respond],
        "status",
        "with done on a `Fetch` port, the response's status, 100 to 599 (200 when left out)",
    ),
    arg(
        &[Verb::Respond],
        "body",
        "with done on a `Fetch` port, the file that holds the response's body (empty when left out)",
    ),
    arg(
        &[Verb::Respond],
        "text",
        "with done on an `Ask` port, the model's answer; on an `Invoke` port, the one text the tool gave (needed on both; quote it)",
    ),
    arg(
        &[Verb::Respond],
        "truncated",
        "with done on an `Ask` port, `true` when the answer was cut short (`false` when left out)",
    ),
    arg(
        &[Verb::Respond],
        "by",
        "with done on an `Ask` port, `tier` or `preferred`: which of the `Model`'s two answered (left out, `preferred` where it has a `prefer`)",
    ),
    arg(
        &[Verb::Respond],
        "model",
        "with done on an `Ask` port, the model's name (left out, the `prefer` name where `preferred` answered, else empty)",
    ),
    arg(
        &[Verb::Expect],
        "path",
        "the number a bound input would show at a literal, named as `set path=` names it: `<let>.<key path>`",
    ),
    arg(
        &[Verb::Expect],
        "state",
        "the state at a key path: `<field>`, `<record>.<field>`, `<list>[<i>]` (`<part>.<path>` in a workbench file), read as Bench text",
    ),
    arg(
        &[Verb::Expect],
        "audio",
        "`sound`, `silent`, `peak`, `rms` or `pitch`, read over the audio window below",
    ),
    arg(
        &[Verb::Expect],
        "diag",
        "`error`, `warning`, `note` or `all`: holds when no such Diagnostics row exists",
    ),
    arg(
        &[Verb::Expect],
        "value",
        "equals this: a number (see within=), else the same text or JSON; audio pitch is in Hz",
    ),
    arg(
        &[Verb::Expect],
        "within",
        "the tolerance of value=, an absolute difference in the subject's own units: dB for audio peak and rms, cents for audio pitch",
    ),
    arg(
        &[Verb::Expect],
        "above",
        "greater than this number; with below= a range, both must hold",
    ),
    arg(
        &[Verb::Expect],
        "below",
        "less than this number; with above= a range, both must hold",
    ),
    arg(
        &[Verb::Expect],
        "has",
        "contains this text; a text of several lines is joined by a newline, written `\\n` inside quotes",
    ),
    arg(&[Verb::Expect], "lacks", "does not contain this text"),
    arg(
        &[Verb::Expect],
        "changed",
        "`yes` or `no`: against what this subject read at its previous `expect` or `print` (none earlier is refused)",
    ),
];

/// What a verb does beyond its summary: windows, what holds across lines, what is refused.
pub const VERB_NOTES: &[(Verb, &str)] = &[
    (
        Verb::Open,
        "Only a package example opens; the page runs the first Program of a file.",
    ),
    (
        Verb::Set,
        "One undoable edit of the text, taken by the run in place at its time T.",
    ),
    (
        Verb::Control,
        "Goes through the form's own input, as a person's hand would. A `record` Control has no form: a bare `control name=<c>` plays it with every field's default, and each field it plays is a `<field>=<value>` argument — a field named `value`, `press`, `index` or `hold` is the record's own; a field left out takes the record's default, and a field the record lacks is refused (N012). Headless only: on the page a view sends a record Control.",
    ),
    (
        Verb::Action,
        "Pressed through the Run pane's button, as a person would.",
    ),
    (Verb::Ask, "Not run headless: it answers a note, never a failure."),
    (Verb::Play, "A single Program's; the editor takes the log's last text."),
    (
        Verb::Show,
        "A pane in either spelling, `<part>.<view>` or the dock's `<part>.view.<view>`; said the first way.",
    ),
    (Verb::Reveal, "Prints the lines it selects."),
    (
        Verb::Book,
        "Prints the page's heading and its links; needs a `book/` beside the file.",
    ),
    (
        Verb::Edit,
        "One undoable edit; it settles at once and the run's T does not move.",
    ),
    (Verb::Seek, "Pauses the run, then `resume` plays on."),
    (
        Verb::Pause,
        "While paused a `wait` still moves the display frames but not the run.",
    ),
    (Verb::Resume, "Plays on from where the run paused."),
    (
        Verb::Wait,
        "The only way the clock moves besides `@<T>`, `seek` and a gesture's `for=`. It needs a run: a page that holds none (a file that does not build, or a Program with no `ui`) fails it with WB024. Its audio row only looks: it does not consume the audio window.",
    ),
    (
        Verb::Press,
        "A tap: the pointer goes down and up at one instant. To keep it down use `hold`.",
    ),
    (
        Verb::Hold,
        "Without `for=` the pointer stays down until a `release`, however many lines pass.",
    ),
    (Verb::Release, "With no element, lets go of every held pointer."),
    (
        Verb::Drag,
        "Down, one move a frame along the points, up: a Grip commits on the up, and a record drag (`drag:`) sends its preview at each move and its commit at the up. A drop target (`over:`) is found where it paints a shape; an HTML box has no position here.",
    ),
    (
        Verb::Key,
        "The key goes through the run's key table, as the page matches it; without `for=` it is down and up at once.",
    ),
    (
        Verb::Print,
        "Each pane as the page shows it. What it prints is what a later `expect changed=` compares with.",
    ),
    (
        Verb::Diagnostics,
        "Prints the page's Diagnostics rows; fails when one has error severity.",
    ),
    (Verb::Layouts, "Findings are information: they never fail the run."),
    (
        Verb::Audio,
        "Peak and RMS in dB (floor -120) and the strongest pitch since the last consuming read: `audio` or an `expect audio=`. A `wait`'s audio row does not consume. A window under about 1024 samples has no pitch.",
    ),
    (
        Verb::Shot,
        "Writes each pane at the run's T as a file: a panel is a PNG, a view is its markup (`.svg` or `.html`), and each `image` node of a view is written as a PNG of its own, beside the markup.",
    ),
    (
        Verb::Expect,
        "Names one subject and one comparator. A failure is `WB026` and changes nothing, so the next lines run; so does an `expect` refused for its arguments. The reading in a failure joins lines with `\\n`, as `has=` writes them. `expect audio=` reads the same window as `audio`, and consumes it.",
    ),
    (
        Verb::Names,
        "Everything addressable, as ready lines: panes, Controls, params, actions, and each element that takes a gesture with its key path, point and label.",
    ),
    (
        Verb::Now,
        "Changes no state by itself; the next step reads the clock. The run logs the move, so a replay sees it. Without `now` or `--now` the clock starts at 2026-01-01T12:00:00Z; a place that denies `host.date` ignores it.",
    ),
    (
        Verb::Pick,
        "The Control's `accept` and `multiple` hold, as in the page: a file they refuse is an error and plays nothing. The run record stores the file's bytes with it.",
    ),
    (
        Verb::Drop,
        "The element must carry `drop: drop(<input>)` (or be inside one that does; the generated form's file row does). The Control's `accept` and `multiple` hold, as for `pick`.",
    ),
    (
        Verb::Record,
        "Writes the run record that `wb play --replay` and `wb bench play --replay` read.",
    ),
    (
        Verb::Respond,
        "Answers queue up per port: two `respond` lines answer the next two requests there; a request with none queued is `done`, its file written into `wb run --out <dir>` when given. A `Fetch` or an `Ask` with none queued takes a row of `wb run --responses`, else is `refused notOffered`. A write `wb run --policy` does not allow is `refused declined`, and takes no queued answer. A place told `--deny` for the port's capability answers `refused notOffered` whatever is queued.",
    ),
];

/// The meaning of `arg` for `verb`.
pub fn arg_doc(verb: Verb, arg: &str) -> Option<&'static str> {
    ARG_DOCS
        .iter()
        .find(|d| d.arg == arg && d.verbs.contains(&verb))
        .map(|d| d.doc)
}

/// The note of `verb`.
pub fn verb_note(verb: Verb) -> Option<&'static str> {
    VERB_NOTES.iter().find(|(v, _)| *v == verb).map(|(_, n)| *n)
}

const HEADER: &str = "\
wb run verbs: what each command takes, in the units it reads. Generated from the one verb table; `wb run --help` has the
rest (exit codes, the batch rule).

A line is `[@<T>] <verb> <arg>=<value>...`. Quote a value with spaces: `has=\"n = 1\"`; inside quotes `\\\"`, `\\\\` and `\\n`
(a newline) are escapes. Times (`@<T>`, `for=`, `t=`) are seconds, `1.5` or `3/4`. A pane is `<part>.<view>` in a workbench
file. Every argument is named; there are no positional ones. `wb:<verb>?<arg>=<value>&...` is the same line.
";

/// One argument's line: how it is required, then what it means.
fn arg_line(spec: &VerbSpec, name: &str) -> String {
    let how = if spec.required.contains(&name) {
        String::new()
    } else if let Some(g) = spec.groups.iter().find(|g| g.args.contains(&name)) {
        let others: Vec<String> = g.args.iter().filter(|a| **a != name).map(|a| format!("{a}=")).collect();
        match g.need {
            crate::verb::Need::ExactlyOne => format!(" (one of {}=, {})", name, others.join(", ")),
            crate::verb::Need::AtMostOne => format!(" (at most one of {}=, {})", name, others.join(", ")),
        }
    } else {
        " (optional)".to_owned()
    };
    format!(
        "    {name}={how}  {}\n",
        arg_doc(spec.verb, name).unwrap_or("(undocumented)")
    )
}

/// The page `wb help run-verbs` prints: one entry per verb.
pub fn page() -> String {
    let mut out = String::from(HEADER);
    for spec in VERBS {
        out.push_str(&format!("\n{}  {}\n", spec.name, spec.summary));
        for name in spec.arg_names() {
            out.push_str(&arg_line(spec, name));
        }
        if let Some(note) = verb_note(spec.verb) {
            out.push_str(&format!("    {note}\n"));
        }
    }
    out
}
