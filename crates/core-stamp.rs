// The core's source stamp, shared by `include!` so there is one hash function and never two copies: wb-wasm's
// build.rs writes it into the module, wb-cli's build.rs compares it with the core it is about to embed, and
// wb-cli's tests cover it. Not a crate and not a module: items only, std only, no inner attributes.
//
// The stamp is FNV-1a (64 bits) over the files the core is built from: the `src/` folder, `Cargo.toml` and
// `build.rs` of `wb-wasm` and of every crate it links through a `path` dependency (found by reading the manifests), and
// the files outside the crates those crates `include_str!` (the web layer, the guide, the two reference documents the
// agent reads and the kit's packages), and the root build configuration (`BUILD_CONFIG`). A hash of the sources, not their times, so a checkout or a touch changes nothing.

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

/// Files at the root that change what the core is without being a crate's source: the compiler, its flags and the
/// profile. `Cargo.toml` is hashed without its `members`, so adding a crate to the workspace is no change to the core.
#[allow(dead_code)]
const BUILD_CONFIG: [&str; 3] = ["Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml"];

/// Whether a file under an `EMBEDDED_OUTSIDE` folder is one a crate embeds: the folders also hold documents and
/// fixtures for the people who edit them.
#[allow(dead_code)]
fn is_embedded(root: &Path, file: &Path) -> bool {
    let rel = file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/");
    !(rel.ends_with("/README.md")
        || rel.starts_with("guide/skeleton/")
        || (rel.starts_with("kit/bench/packages/") && rel.ends_with(".json")))
}

/// `manifest` without its `members = [ ... ]` list.
#[allow(dead_code)]
fn without_members(manifest: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(manifest);
    let mut out = String::new();
    let mut skipping = false;
    for line in text.lines() {
        if !skipping && line.trim_start().starts_with("members") && line.contains('=') {
            skipping = true;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
        if skipping && line.contains(']') {
            skipping = false;
        }
    }
    out.into_bytes()
}

/// Whether a manifest section lists dependencies the core is built from: `[dependencies]`, `[build-dependencies]`,
/// their `[<name>]` table forms and their `[target.<cfg>.…]` forms; never `dev-dependencies`.
#[allow(dead_code)]
fn is_dependency_section(header: &str) -> bool {
    let name = header.split('#').next().unwrap_or("").trim().trim_matches(['[', ']']).trim();
    if name.contains("dev-dependencies") || name.starts_with("workspace.") {
        return false;
    }
    ["dependencies", "build-dependencies"].iter().any(|kind| {
        name == *kind
            || name.ends_with(&format!(".{kind}"))
            || name.starts_with(&format!("{kind}."))
            || name.contains(&format!(".{kind}."))
    })
}

/// The value of a `path = "..."` on a line, either quote, any spacing.
#[allow(dead_code)]
fn line_path(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(i) = line[from..].find("path") {
        let at = from + i;
        from = at + 4;
        if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || matches!(bytes[at - 1], b'_' | b'-')) {
            continue;
        }
        let Some(rest) = line[at + 4..].trim_start().strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        if let Some((path, _)) = rest[1..].split_once(quote) {
            return Some(path);
        }
    }
    None
}

/// The crates a manifest links through a `path`. Fails loudly, because a build script may not guess, on what the stamp
/// cannot follow: a path that is not `../<crate>` (every member sits directly under `crates/`) and a `workspace = true`
/// dependency.
#[allow(dead_code)]
fn path_dependencies(manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_dependencies = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_dependencies = is_dependency_section(line);
            continue;
        }
        let line = line.split('#').next().unwrap_or("");
        if !in_dependencies {
            continue;
        }
        let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !compact.contains("workspace=true"),
            "core-stamp.rs cannot follow a `workspace = true` dependency ({line}): give its path in the crate's manifest"
        );
        if let Some(path) = line_path(line) {
            let name = path
                .strip_prefix("../")
                .map(|n| n.trim_end_matches('/'))
                .filter(|n| !n.is_empty() && !n.contains('/'));
            let Some(name) = name else {
                panic!("core-stamp.rs cannot follow the path dependency `{path}`: a crate the core links sits at ../<name>")
            };
            found.push(name.to_owned());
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
            files.extend(own.into_iter().filter(|f| is_embedded(root, f)));
        } else {
            let mut found = Vec::new();
            files_under(&path, &mut found);
            files.extend(found.into_iter().filter(|f| is_embedded(root, f)));
            watch.push(path);
        }
    }
    for rel in BUILD_CONFIG {
        let path = root.join(rel);
        watch.push(path.clone());
        files.push(path);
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
        let mut body = std::fs::read(file).unwrap_or_default();
        if rel == "Cargo.toml" {
            body = without_members(&body);
        }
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
