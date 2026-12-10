//! `pick input=<control> path=<file>[,<file>] [media=<type>]` and `drop <element> path=<file> [media=<type>]`
//! (bench/HOST.md "`wb run`'s host verbs"): play a `.file` Control as if the person picked the file, or dropped it on an
//! element, through the call the page makes (`SessionRun::give_files`): `accept` and `multiple` hold, and a file they
//! refuse plays nothing. The bytes are held by the blob store, the played record names them by hash, and the run record
//! stores them (`wb-run`'s `blobs`), so a pick replays anywhere.

use super::Status;
use super::codes::UNRESOLVED;
use super::host::Host;
use super::resolve::resolve;
use crate::files::GivenFile;
use wb_ui::controls::Kind;
use wb_ui::file_accept::media_of;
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
    for path in cmd.get("path").unwrap_or_default().split(',') {
        let Some(bytes) = host.files.as_ref().and_then(|read| read(path)) else {
            return refuse(
                format!("cannot read `{path}`"),
                "give a path to a file `wb run` can read",
            );
        };
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
        // a browser reports the type the extension names, so `media=` says one only where the extension names none
        let media = cmd.get("media").unwrap_or_default().to_string();
        let own = media_of(&name);
        if !media.is_empty() && !own.is_empty() && media != own {
            return refuse(
                format!("`media={media}` contradicts the extension of `{name}`, which names {own}"),
                "leave `media=` out: a browser reports the extension's type",
            );
        }
        files.push(GivenFile { name, media, bytes });
    }
    let (frame, why) = host.run.give_files(node, input, files);
    host.carry_run(frame);
    match why {
        None => Status::Ok,
        Some(why) => refuse(why, "a file the Control refuses is never played; give one it accepts"),
    }
}
