// The core's source stamp, shared by `include!` so there is one hash function and never two copies: wb-wasm's
// build.rs writes it into the module, wb-cli's build.rs compares it with the core it is about to embed, and
// wb-cli's tests cover it. Not a crate and not a module: items only, std only, no inner attributes.
//
// The stamp is FNV-1a (64 bits) over the files the core is built from: the `src/` folder, `Cargo.toml` and
// `build.rs` of `wb-wasm` and of every crate it links through a `path` dependency (found by reading the manifests), and
// the files outside the crates those crates `include_str!` (the web layer, the guide, the two reference documents the
// agent reads and the kit's packages). A hash of the sources, not their times, so a checkout or a touch changes nothing.

use std::path::{Path, PathBuf};

/// The custom section of the wasm module that holds the stamp, as 16 lowercase hex digits.
#[allow(dead_code)]
const STAMP_SECTION: &str = "wb_core_stamp";

/// The crate the core is.
#[allow(dead_code)]
const CORE_CRATE: &str = "wb-wasm";

/// What the stamp covers beyond the crates: files and folders under the repository root that a crate embeds.
#[allow(dead_code)]
const EMBEDDED_OUTSIDE: [&str; 5] = [
    "web",
    "guide",
    "kit/bench/LANGUAGE.md",
    "kit/bench/WORKBENCH.md",
    "kit/bench/packages",
];

/// The stamp of the sources and the paths to watch for a change to them.
#[allow(dead_code)]
struct SourceStamp {
    hex: String,
    watch: Vec<PathBuf>,
}

#[allow(dead_code)]
fn path_dependencies(manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_dependencies = line == "[dependencies]";
        } else if in_dependencies
            && let Some((_, rest)) = line.split_once("path = \"")
            && let Some((path, _)) = rest.split_once('"')
        {
            // `../name`: every member sits directly under `crates/`
            found.push(path.rsplit('/').next().unwrap_or(path).to_owned());
        }
    }
    found
}

/// The crate names `CORE_CRATE` links, itself included, in name order.
#[allow(dead_code)]
fn linked_crates(root: &Path) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![CORE_CRATE.to_owned()];
    while let Some(name) = todo.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let manifest = std::fs::read_to_string(root.join("crates").join(&name).join("Cargo.toml")).unwrap_or_default();
        todo.extend(path_dependencies(&manifest));
    }
    seen.into_iter().collect()
}

#[allow(dead_code)]
fn files_under(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        out.push(path.to_path_buf());
    } else if let Ok(entries) = std::fs::read_dir(path) {
        let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        entries.sort();
        for e in entries {
            files_under(&e, out);
        }
    }
}

/// The stamp of the sources under `root` (the repository root).
#[allow(dead_code)]
fn source_stamp(root: &Path) -> SourceStamp {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut watch: Vec<PathBuf> = Vec::new();
    for name in linked_crates(root) {
        let dir = root.join("crates").join(&name);
        for part in ["Cargo.toml", "build.rs"] {
            if dir.join(part).is_file() {
                files.push(dir.join(part));
                watch.push(dir.join(part));
            }
        }
        files_under(&dir.join("src"), &mut files);
        watch.push(dir.join("src"));
    }
    for rel in EMBEDDED_OUTSIDE {
        let path = root.join(rel);
        if rel == "web" {
            // the page's own files, not web/test or the fixtures: only a file directly in web/ is embedded
            let mut own: Vec<PathBuf> = std::fs::read_dir(&path)
                .map(|d| {
                    d.filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| p.is_file())
                        .collect()
                })
                .unwrap_or_default();
            own.sort();
            watch.extend(own.iter().cloned());
            files.extend(own);
        } else {
            files_under(&path, &mut files);
            watch.push(path);
        }
    }
    files.sort();
    files.dedup();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for file in &files {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let body = std::fs::read(file).unwrap_or_default();
        feed(rel.as_bytes());
        feed(&[0]);
        feed(&(body.len() as u64).to_le_bytes());
        feed(&body);
    }
    SourceStamp {
        hex: format!("{hash:016x}"),
        watch,
    }
}

#[allow(dead_code)]
fn leb128(bytes: &[u8], at: &mut usize) -> Option<usize> {
    let (mut value, mut shift) = (0usize, 0u32);
    loop {
        let b = *bytes.get(*at)?;
        *at += 1;
        value |= usize::from(b & 0x7f).checked_shl(shift)?;
        if b & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > 28 {
            return None;
        }
    }
}

/// A core `wb-cli` may embed: where it is, which build it is, the stamp it carries and when it was written.
#[allow(dead_code)]
struct Candidate {
    path: PathBuf,
    build: &'static str,
    stamp: Option<String>,
    modified: std::time::SystemTime,
}

/// Which candidate to embed.
#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
enum Pick {
    /// The newest core whose stamp is `current`: built from these sources.
    Fresh(usize),
    /// Cores exist but none carries the current stamp (or any): the newest, which a debug build embeds with a warning
    /// and a release build refuses.
    Stale(usize),
    /// No candidate.
    Nothing,
}

#[allow(dead_code)]
fn pick(candidates: &[Candidate], current: &str) -> Pick {
    let newest = |fresh: bool| {
        candidates
            .iter()
            .enumerate()
            .filter(|(_, c)| !fresh || c.stamp.as_deref() == Some(current))
            .max_by_key(|(_, c)| c.modified)
            .map(|(i, _)| i)
    };
    match (newest(true), newest(false)) {
        (Some(i), _) => Pick::Fresh(i),
        (None, Some(i)) => Pick::Stale(i),
        (None, None) => Pick::Nothing,
    }
}

/// The stamp a wasm module carries in its `STAMP_SECTION` custom section: `None` for a module with none, or that is not
/// one.
#[allow(dead_code)]
fn module_stamp(wasm: &[u8]) -> Option<String> {
    if !wasm.starts_with(b"\0asm") || wasm.len() < 8 {
        return None;
    }
    let mut at = 8;
    while at < wasm.len() {
        let id = wasm[at];
        at += 1;
        let size = leb128(wasm, &mut at)?;
        let end = at.checked_add(size)?;
        if end > wasm.len() {
            return None;
        }
        if id == 0 {
            let mut p = at;
            let name_len = leb128(wasm, &mut p)?;
            let name_end = p.checked_add(name_len)?;
            if name_end <= end && &wasm[p..name_end] == STAMP_SECTION.as_bytes() {
                return String::from_utf8(wasm[name_end..end].to_vec()).ok();
            }
        }
        at = end;
    }
    None
}
