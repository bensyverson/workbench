//! `pick input=<control> path=<file>[,<file>] [media=<type>]` (bench/HOST.md "`wb run`'s host verbs"): plays a `.file`
//! Control as if the person picked the file, with the page's rules: `accept` and `multiple` hold, and a file they refuse
//! plays nothing. The bytes are held by the blob store, the played record names them by hash, and the run record stores
//! them (`wb-run`'s `blobs`), so a pick replays anywhere.

use super::Status;
use super::codes::{NO_RUN, UNRESOLVED};
use super::host::Host;
use bench_rt::blob;
use wb_base::Value;
use wb_ui::controls::Kind;
use wb_ui::file_accept::{accepts, describe, media_of};
use wb_verbs::Command;

pub(crate) fn pick(host: &mut Host, cmd: &Command) -> Status {
    let refuse = |message: String, tip: &str| Status::error(UNRESOLVED, message, tip);
    let input = cmd.get("input").unwrap_or_default();
    let Some(live) = host.run.live() else {
        return Status::error(NO_RUN, "there is no run", "run `diagnostics`");
    };
    let files: Vec<&str> = live
        .controls()
        .iter()
        .filter(|c| matches!(c.kind, Kind::File { .. }))
        .map(|c| c.name.as_str())
        .collect();
    let Some((accept, multiple)) = live.controls().iter().find_map(|c| match &c.kind {
        Kind::File { accept, multiple } if c.name == input => Some((accept.clone(), *multiple)),
        _ => None,
    }) else {
        let tip = if files.is_empty() {
            "the Program has no `.file` Control; `names` lists the Controls".to_string()
        } else {
            format!("the `.file` Controls are: {}", files.join(", "))
        };
        return refuse(format!("`{input}` is not a `.file` Control of this Program"), &tip);
    };
    let paths: Vec<&str> = cmd.get("path").unwrap_or_default().split(',').collect();
    if paths.len() > 1 && !multiple {
        return refuse(
            format!("`{input}` takes one file at a pick, and `path=` names {}", paths.len()),
            "give one path, or declare the Control `.file(multiple: true)`",
        );
    }
    let mut played = Vec::new();
    for path in paths {
        let Some(bytes) = host.files.as_ref().and_then(|read| read(path)) else {
            return refuse(
                format!("cannot read `{path}`"),
                "give a path to a file `wb run` can read",
            );
        };
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
        let media = cmd
            .get("media")
            .map_or_else(|| media_of(&name).to_string(), str::to_string);
        if !accepts(&accept, &name, &media) {
            return refuse(
                format!(
                    "`{name}` is not a file `{input}` takes: it accepts {}",
                    describe(&accept)
                ),
                "a file the Control refuses is never played; pick another, or give `media=` the type it has",
            );
        }
        played.push((name, media, bytes));
    }
    for (name, media, bytes) in played {
        let (hash, size) = blob::put(bytes);
        let record = Value::object([
            ("name", Value::string(name)),
            ("media", Value::string(media)),
            (
                "blob",
                Value::object([("size", Value::Number(size as f64)), ("hash", Value::string(hash))]),
            ),
        ]);
        match host.run.live_mut().map(|l| l.play_record(input, record)) {
            Some(Ok(())) => {}
            Some(Err(why)) => return refuse(why, "play the Control by its record"),
            None => return Status::error(NO_RUN, "there is no run", "run `diagnostics`"),
        }
    }
    Status::Ok
}
