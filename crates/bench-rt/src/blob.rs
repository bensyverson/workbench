//! The blob store: the bytes behind a `Blob` (bench/HOST.md `[host.blob]`, `[host.blob-read]`).
//!
//! A `Blob` is the record `{ size, hash }` in every engine; the bytes it names live here, found by their sha256, and
//! never change. This is the whole host interface the reads need: `put` (the host holds a file's bytes), `read` and
//! `text` (a window of them, or all as UTF-8). A C build replaces this module with a platform function; the
//! primitives that call it (`core.rs`) know no more than these three. One store for the process, shared by every
//! thread, because a native call runs on a thread of its own.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The name of the primitive that reads a window of a blob: `(hash: String, from: i64, count: i64) -> Bytes`.
pub const READ: &str = "hostBlobRead";
/// The name of the primitive that reads a blob as text: `(hash: String) -> String?`.
pub const TEXT: &str = "hostBlobText";

type Store = Mutex<HashMap<String, Arc<Vec<u8>>>>;

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// Holds `bytes` and gives their identity: the sha256 as 64 hex digits (what `Blob.hash` is) and the length.
pub fn put(bytes: Vec<u8>) -> (String, i64) {
    let hash = wb_base::sha256_hex(&bytes);
    let size = bytes.len() as i64;
    store()
        .lock()
        .unwrap()
        .entry(hash.clone())
        .or_insert_with(|| Arc::new(bytes));
    (hash, size)
}

/// The bytes held under `hash`, if any.
pub fn get(hash: &str) -> Option<Arc<Vec<u8>>> {
    store().lock().unwrap().get(hash).cloned()
}

/// Whether `hash` names a blob held now.
pub fn holds(hash: &str) -> bool {
    store().lock().unwrap().contains_key(hash)
}

/// `count` bytes from byte `from` of the blob: fewer at the end, none past it or for a negative `from` or `count`;
/// `None` when no blob has `hash`.
pub fn read(hash: &str, from: i64, count: i64) -> Option<Vec<u8>> {
    let b = get(hash)?;
    if from < 0 || count <= 0 || from as u64 >= b.len() as u64 {
        return Some(Vec::new());
    }
    // A plain `as usize` truncates on wasm32 (the page's target), where a `count` past `u32::MAX`
    // would wrap to a short read; `usize::MAX` past the end reads to the blob's end instead. The
    // guard above already keeps `from` below `b.len()`, so its conversion cannot fail; the cast is
    // written the same way so no reader has to re-derive that.
    let from = usize::try_from(from).unwrap_or(usize::MAX);
    let end = from
        .saturating_add(usize::try_from(count).unwrap_or(usize::MAX))
        .min(b.len());
    Some(b[from..end].to_vec())
}

/// The blob as UTF-8 text, without a leading byte-order mark: `Some(None)` when it is not UTF-8, `None` when no blob
/// has `hash`.
pub fn text(hash: &str) -> Option<Option<String>> {
    let b = get(hash)?;
    let body = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
    Some(std::str::from_utf8(body).ok().map(str::to_string))
}

/// The length of the blob, without reading it.
pub fn size(hash: &str) -> Option<usize> {
    get(hash).map(|b| b.len())
}

/// Forgets every blob: a test standing for another machine.
pub fn clear() {
    store().lock().unwrap().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_names_bytes_by_their_sha256_and_read_windows_them() {
        let (hash, size) = put(b"abcdef".to_vec());
        assert_eq!(size, 6);
        assert_eq!(hash, wb_base::sha256_hex(b"abcdef"));
        assert_eq!(read(&hash, 0, 100).unwrap(), b"abcdef");
        assert_eq!(read(&hash, 2, 3).unwrap(), b"cde");
        assert_eq!(read(&hash, 4, 10).unwrap(), b"ef", "fewer at the end");
        assert!(read(&hash, 6, 1).unwrap().is_empty(), "none past it");
        assert!(read(&hash, -1, 2).unwrap().is_empty());
        assert!(read(&hash, 0, -2).unwrap().is_empty());
        assert!(read(&hash, i64::MAX, i64::MAX).unwrap().is_empty());
        assert_eq!(read("nope", 0, 1), None);
    }

    #[test]
    fn text_drops_a_byte_order_mark_and_is_none_for_bytes_that_are_not_utf8() {
        let (bom, _) = put(b"\xEF\xBB\xBFhi".to_vec());
        assert_eq!(text(&bom), Some(Some("hi".to_string())));
        let (bad, _) = put(vec![0xFF, 0xFE, 0x41]);
        assert_eq!(text(&bad), Some(None));
        assert_eq!(text("nope"), None);
    }
}
