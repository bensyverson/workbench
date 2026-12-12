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
/// at most. `None` when it cannot be opened or read (a missing file, a folder, no permission), or when it is a FIFO
/// planted under its name: the open carries O_NONBLOCK, so a FIFO answers at once instead of blocking until a writer
/// appears, and is then refused by its type, never held (the C platform's `wb_cli_file` does the same). A stream with
/// no end is still read, as before: only the FIFO, the one kind of file whose open blocks, is refused.
pub fn read_up_to(path: &str, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    let file = open_input(path).ok()?;
    #[cfg(unix)]
    if is_fifo(&file) {
        return None;
    }
    file.take(limit.saturating_add(1)).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Opens `path` for reading. On Linux and macOS the open carries O_NONBLOCK, so a FIFO planted under
/// the name answers at once instead of blocking until a writer appears (`read_up_to` then refuses it);
/// on any other target the plain open, as before.
#[cfg(unix)]
fn open_input(path: &str) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    // O_NONBLOCK's raw value, this crate holding no libc dependency: 0o4000 on Linux, 0x4 on macOS.
    #[cfg(target_os = "linux")]
    const O_NONBLOCK: i32 = 0o4000;
    #[cfg(target_os = "macos")]
    const O_NONBLOCK: i32 = 0x4;
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    const O_NONBLOCK: i32 = 0;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
}

/// On a target that is not unix, the plain open, as before (a FIFO planted under a name is not a
/// thing there).
#[cfg(not(unix))]
fn open_input(path: &str) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

/// Whether the opened file is a FIFO (S_IFIFO): the one kind of file whose open blocks. Judged on
/// the open file itself (`File::metadata` is an fstat), so a swap between the open and the check
/// cannot slip one in. A file whose metadata cannot be read is refused, as the read would fail.
#[cfg(unix)]
fn is_fifo(file: &std::fs::File) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().map(|m| m.mode() & 0o170000 == 0o010000).unwrap_or(true)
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

    /// Makes a FIFO at `path` (the test's hostile file), as the C platform's probes do.
    #[cfg(unix)]
    fn mkfifo(path: &std::path::Path) {
        let st = std::process::Command::new("mkfifo")
            .arg(path)
            .status()
            .unwrap_or_else(|e| panic!("mkfifo runs: {e}"));
        assert!(st.success(), "mkfifo {} succeeds", path.display());
    }

    /// A FIFO planted as the input file: `File::open` on it blocks until a writer appears, so the
    /// read hung and the run never answered. The open now carries O_NONBLOCK and a FIFO is refused,
    /// so the read answers within the bound instead of hanging the suite (the C platform's probes'
    /// right answer, rev_cli_probes.rs's `a_fifo_named_as_the_file_is_refused_not_held`). Bounded by
    /// a thread and a channel timeout: a hang fails the test instead of hanging the suite.
    #[cfg(unix)]
    #[test]
    fn a_fifo_named_as_the_input_file_is_refused_not_held() {
        let dir = std::env::temp_dir().join(format!("wb-core-files-fifo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("pipe.bin");
        mkfifo(&fifo);
        let path = fifo.to_str().unwrap().to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_capped(&path));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(5));
        assert!(
            matches!(got, Ok(None)),
            "a FIFO planted as the input file is refused, not held: {got:?}"
        );
        std::fs::remove_file(&fifo).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A symlink AS the input file, to a regular file: the read follows the link today
    /// (`File::open` does), and must keep working after the non-blocking open (which follows links
    /// too, and refuses only a FIFO at the name itself).
    #[cfg(unix)]
    #[test]
    fn a_symlink_to_a_regular_file_reads_through() {
        let dir = std::env::temp_dir().join(format!("wb-core-files-link-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("real.bin");
        std::fs::write(&real, [1u8, 2, 3]).unwrap();
        let link = dir.join("link.bin");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(
            read_up_to(link.to_str().unwrap(), 10),
            Some(vec![1, 2, 3]),
            "a link to a regular file reads through"
        );
        std::fs::remove_file(&link).unwrap();
        std::fs::remove_file(&real).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
