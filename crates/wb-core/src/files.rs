//! A file a person gives a run (bench/HOST.md `[host.file-control]`): what the page hands over from a pick or a drop,
//! and what `wb run`'s `pick` and `drop` read. The bytes go to the blob store; the record played names them by hash.

use bench_rt::blob;
use wb_base::Value;
use wb_ui::controls::{Control, Kind};
use wb_ui::file_accept::{media_for, refusal};

/// One file: its name without its folder, its media type as the place reports it (`""` when unknown) and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenFile {
    pub name: String,
    pub media: String,
    pub bytes: Vec<u8>,
}

/// What a `.file` Control's form names: the file picked, by its name and its bytes' hash.
pub(crate) struct Picked {
    pub name: String,
    hash: String,
}

impl Picked {
    /// The file of a `File` record the Control played.
    pub(crate) fn of(record: &Value) -> Picked {
        let text = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or_default().to_owned();
        Picked {
            name: text(record.get("name")),
            hash: text(record.get("blob").and_then(|b| b.get("hash"))),
        }
    }

    /// Whether `state` still holds the file: its bytes (a `Blob` anywhere in it) or its name.
    pub(crate) fn held_by(&self, state: &Value) -> bool {
        match state {
            Value::String(s) => *s == self.name || *s == self.hash,
            Value::Array(items) => items.iter().any(|v| self.held_by(v)),
            Value::Object(all) => all.iter().any(|(_, v)| self.held_by(v)),
            _ => false,
        }
    }
}

impl GivenFile {
    /// The `File` record the Control plays, its bytes held in the blob store.
    pub(crate) fn record(self) -> Value {
        let media = media_for(&self.name, &self.media);
        let (hash, size) = blob::put(self.bytes);
        Value::object([
            ("name", Value::string(self.name)),
            ("media", Value::string(media)),
            (
                "blob",
                Value::object([("size", Value::Number(size as f64)), ("hash", Value::string(hash))]),
            ),
        ])
    }
}

/// Why the `.file` Control `name` of `controls` may not take `files`, all of one pick or drop; `None` when it may.
pub(crate) fn refused(controls: &[Control], name: &str, files: &[GivenFile]) -> Option<String> {
    let Some((accept, multiple)) = controls.iter().find(|c| c.name == name).and_then(|c| match &c.kind {
        Kind::File { accept, multiple } => Some((accept, *multiple)),
        _ => None,
    }) else {
        return Some(format!("`{name}` is not a `.file` Control of this Program"));
    };
    let listed: Vec<(&str, &str)> = files.iter().map(|f| (f.name.as_str(), f.media.as_str())).collect();
    refusal(name, accept, multiple, &listed)
}
