//! `pick input=<control> path=<file>[,<file>] [media=<type>]` and `drop <element> path=<file> [media=<type>]`
//! (bench/HOST.md "`wb run`'s host verbs"): play a `.file` Control as if the person picked the file, or dropped it on an
//! element, through the call the page makes (`SessionRun::give_files`): `accept` and `multiple` hold, and a file they
//! refuse plays nothing. A comma in a name is written `\,`. The bytes are held by the blob store, the played record
//! names them by hash, and the run record stores them (`wb-run`'s `blobs`), so a pick replays anywhere.

use super::Status;
use super::codes::UNRESOLVED;
use super::host::Host;
use super::resolve::resolve;
use crate::files::GivenFile;
use wb_ui::controls::Kind;
use wb_verbs::Command;

fn refuse(message: String, tip: &str) -> Status {
    Status::error(UNRESOLVED, message, tip)
}

pub(crate) fn pick(host: &mut Host, cmd: &Command) -> Status {
    let input = cmd.get("input").unwrap_or_default().to_owned();
    // a single Program's Controls say early what the call would: a workbench's are judged when the files are given
    if let Some(live) = host.run.live() {
        let files: Vec<&str> = live
            .controls()
            .iter()
            .filter(|c| matches!(c.kind, Kind::File { .. }))
            .map(|c| c.name.as_str())
            .collect();
        if !files.contains(&input.as_str()) {
            let tip = if files.is_empty() {
                "the Program has no `.file` Control; `names` lists the Controls".to_string()
            } else {
                format!("the `.file` Controls are: {}", files.join(", "))
            };
            return refuse(format!("`{input}` is not a `.file` Control of this Program"), &tip);
        }
    }
    give(host, cmd, 0, &input)
}

pub(crate) fn drop(host: &mut Host, cmd: &Command) -> Status {
    let target = match resolve(host, cmd) {
        Ok(t) => t,
        Err(e) => return e,
    };
    let Some(input) = target.entry.drop.clone() else {
        return refuse(
            format!("`{}` takes no dropped file", target.entry.path),
            "an element takes one when it carries `drop: drop(<control>)`; `names` lists them",
        );
    };
    give(host, cmd, target.entry.id, &input)
}

/// The files `path=` names, given to `input` as the element at `node` would.
fn give(host: &mut Host, cmd: &Command, node: u32, input: &str) -> Status {
    let mut files = Vec::new();
    for path in split_paths(cmd.get("path").unwrap_or_default()) {
        let Some(bytes) = host.files.as_ref().and_then(|read| read(&path)) else {
            return refuse(
                format!("cannot read `{path}`"),
                "give a path to a file `wb run` can read; a relative one is read from the folder `wb run` was started in, not the Program's",
            );
        };
        // a name's folder is what precedes its last separator: `/` everywhere, and `\` too where a `\` is
        // one (windows); on unix a `\` is a character of the name
        let seps: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
        let name = path.rsplit(seps).next().unwrap_or(&path).to_string();
        // what the place reports of the type; without one the extension names it
        let media = cmd.get("media").unwrap_or_default().to_string();
        files.push(GivenFile { name, media, bytes });
    }
    let (frame, why) = host.run.give_files(node, input, files);
    host.carry_run(frame);
    match why {
        None => Status::Ok,
        Some(why) => match crate::files::cap_refusal(&why) {
            Some(size) => Status::error(
                crate::files::CAP_CODE,
                size.to_owned(),
                "hold a smaller file (a CSV or a picture is read in slices, so it rarely needs more); nothing was played",
            ),
            None => refuse(why, "a file the Control refuses is never played; give one it accepts"),
        },
    }
}

/// The files `path=` names: `,` separates them, and `\,` is one file's own comma (a file whose name holds
/// a comma cannot be named any other way). A `\` before anything else is itself.
fn split_paths(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ',' => out.push(std::mem::take(&mut current)),
            '\\' if chars.peek() == Some(&',') => {
                chars.next();
                current.push(',');
            }
            c => current.push(c),
        }
    }
    out.push(current);
    out
}
