//! Content hashes in the Subresource Integrity spelling, `sha256-<base64>`, over wb-base's sha256.

use crate::manifest::MANIFEST_PATH;
use wb_base::{OrderedMap, sha256_sri};

/// A manifest's `files`: path to hash, in the order written.
pub type FileHashes = OrderedMap<String, String>;

/// The hash of a file's bytes: `sha256-<base64>`. Text hashes as its UTF-8 bytes, so a file hashes the
/// same whichever way a host holds it; a byte order mark is part of the bytes.
pub fn hash_bytes(bytes: &[u8]) -> String {
    sha256_sri(bytes)
}

/// The package's content key: the hash over its files' `path\0hash\n` lines in path order (by UTF-16 code
/// unit, as JavaScript sorts), then one more line for the manifest, `wb-package.json\0<the hash of the
/// manifest's text>\n`, so a changed manifest (a different module list, say) is a different key. The hashes
/// catch accidental change; they do not make a package trusted.
pub fn content_key(files: &FileHashes, manifest_text: &str) -> String {
    let mut entries: Vec<(&String, &String)> = files.iter().collect();
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut text = String::new();
    for (path, hash) in entries {
        text.push_str(&format!("{path}\0{hash}\n"));
    }
    text.push_str(&format!("{MANIFEST_PATH}\0{}\n", hash_bytes(manifest_text.as_bytes())));
    hash_bytes(text.as_bytes())
}
