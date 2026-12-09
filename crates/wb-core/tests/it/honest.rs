//! Fixtures whose manifests hash what the package holds: the page refuses a delivered package whose files differ from
//! their hashes (K006), so a hand-written manifest with a made-up hash is a refused package, not a fixture.

use wb_core::texts::PackageDoc;
use wb_package::{MANIFEST_PATH, hash_bytes};

/// The package with each hash its manifest lists for a file it holds replaced by that file's. A listed file the package
/// does not hold keeps the hash it had (it stays a missing file, K004, which the page does not refuse).
pub(crate) fn honest(mut p: PackageDoc) -> PackageDoc {
    let held: Vec<(String, String)> = p
        .files
        .iter()
        .filter(|d| d.path != MANIFEST_PATH)
        .map(|d| (d.path.clone(), hash_bytes(&d.bytes)))
        .collect();
    let Some(m) = p.files.iter_mut().find(|d| d.path == MANIFEST_PATH) else {
        return p;
    };
    let Ok(mut text) = String::from_utf8(m.bytes.clone()) else {
        return p;
    };
    for (path, hash) in held {
        let key = format!("\"{path}\": \"");
        if let Some(at) = text.find(&key) {
            let from = at + key.len();
            if let Some(len) = text[from..].find('"') {
                text.replace_range(from..from + len, &hash);
            }
        }
    }
    m.bytes = text.into_bytes();
    p
}
