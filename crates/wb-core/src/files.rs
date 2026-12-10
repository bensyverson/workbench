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
