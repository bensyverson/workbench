//! A file a person gives a run (bench/HOST.md `[host.file-control]`): what the page hands over from a pick or a drop,
//! and what `wb run`'s `pick` and `drop` read. The bytes go to the blob store; the record played names them by hash.

use bench_rt::blob;
use wb_base::Value;
use wb_run::blobs::{self, BlobCaps};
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
/// `held` is the bytes of blobs the run's record already carries (`wb_run::blobs::recorded_bytes`).
pub(crate) fn refused(controls: &[Control], name: &str, files: &[GivenFile], held: u64) -> Option<String> {
    refused_within(controls, name, files, held, BlobCaps::DEFAULT)
}

/// [`refused`] under `caps`: a file over the blob cap, or all of them past the record's with what it holds (N028).
pub(crate) fn refused_within(
    controls: &[Control],
    name: &str,
    files: &[GivenFile],
    held: u64,
    caps: BlobCaps,
) -> Option<String> {
    let Some((accept, multiple)) = controls.iter().find(|c| c.name == name).and_then(|c| match &c.kind {
        Kind::File { accept, multiple } => Some((accept, *multiple)),
        _ => None,
    }) else {
        return Some(format!("`{name}` is not a `.file` Control of this Program"));
    };
    let listed: Vec<(&str, &str)> = files.iter().map(|f| (f.name.as_str(), f.media.as_str())).collect();
    if let Some(why) = refusal(name, accept, multiple, &listed) {
        return Some(why);
    }
    let sizes: Vec<u64> = files.iter().map(|f| f.bytes.len() as u64).collect();
    blobs::refusal_with(held, &sizes, caps).map(|why| format!("{CAP_CODE} {why}"))
}

/// The code a file refused for its size is given: its text starts with it ([`cap_refusal`]).
pub const CAP_CODE: &str = "N028";

/// The refusal a file's size drew (N028), without its code; `None` for any other.
pub fn cap_refusal(why: &str) -> Option<&str> {
    why.strip_prefix(CAP_CODE)?.strip_prefix(' ')
}

/// The file at `path`, read up to `limit` bytes and one more, so a caller can tell a file that fits from one that does
/// not without holding the rest: a file that grows while it is read, or a stream with no end, costs `limit + 1` bytes
/// at most. `None` when it cannot be opened or read (a missing file, a folder, no permission).
pub fn read_up_to(path: &str, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit.saturating_add(1))
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

/// What `wb run`'s `pick` reads a file with: at most one byte past the blob cap, so a file over it is refused by its
/// size (N028) without being held whole.
pub fn read_capped(path: &str) -> Option<Vec<u8>> {
    read_up_to(path, BlobCaps::DEFAULT.blob)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_ui::controls::{Kind, Schema};

    const CAPS: BlobCaps = BlobCaps { blob: 10, record: 25 };

    fn controls() -> Vec<Control> {
        let kind = Kind::File {
            accept: Vec::new(),
            multiple: true,
        };
        vec![Control::new("f", kind, Schema::default())]
    }

    fn file(n: usize) -> GivenFile {
        GivenFile {
            name: "a.bin".into(),
            media: String::new(),
            bytes: vec![0; n],
        }
    }

    fn judged(files: &[GivenFile], held: u64) -> Option<String> {
        refused_within(&controls(), "f", files, held, CAPS)
    }

    #[test]
    fn a_file_at_the_cap_and_an_empty_one_are_taken() {
        assert_eq!(judged(&[file(10), file(0)], 0), None);
    }

    #[test]
    fn a_file_one_byte_over_the_cap_is_refused_with_its_size_and_the_cap() {
        let why = judged(&[file(3), file(11)], 0).unwrap();
        assert_eq!(
            cap_refusal(&why).map(|w| w.contains("11") && w.contains("10")),
            Some(true),
            "{why}"
        );
    }

    #[test]
    fn files_that_together_with_the_held_bytes_pass_the_record_cap_are_all_refused() {
        assert_eq!(judged(&[file(10), file(5)], 10), None, "exactly at the cap");
        assert!(judged(&[file(10), file(6)], 10).is_some(), "one byte over");
        assert!(judged(&[file(1)], 25).is_some(), "the record is full already");
    }

    #[test]
    fn only_a_size_refusal_is_a_cap_refusal() {
        assert_eq!(cap_refusal("N028 a blob"), Some("a blob"));
        assert_eq!(cap_refusal("N015 a trap"), None);
        assert_eq!(cap_refusal("N0281"), None);
    }

    #[test]
    fn a_read_stops_one_byte_past_the_limit_however_long_the_file_is() {
        let dir = std::env::temp_dir().join(format!("wb-core-read-up-to-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("f.bin");
        let path = path.to_str().unwrap();
        std::fs::write(path, [7u8; 50]).unwrap();
        assert_eq!(read_up_to(path, 50).unwrap().len(), 50, "a file at the limit is whole");
        assert_eq!(
            read_up_to(path, 49).unwrap().len(),
            50,
            "one over shows as one past the limit"
        );
        assert_eq!(read_up_to(path, 10).unwrap().len(), 11, "the rest is never read");
        std::fs::write(path, []).unwrap();
        assert_eq!(read_up_to(path, 10), Some(Vec::new()), "an empty file reads empty");
        assert_eq!(read_up_to(dir.to_str().unwrap(), 10), None, "a folder cannot be read");
        assert_eq!(read_up_to(&format!("{path}.missing"), 10), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_stream_with_no_end_costs_the_limit_and_one_byte() {
        assert_eq!(read_up_to("/dev/zero", 1000).unwrap().len(), 1001);
    }
}
