//! `wb package hash`: fills a package manifest's `files` with each file's hash.

use crate::{Exit, Host, Output, help};
use wb_base::json::{Value, canonical, parse};
use wb_base::{OrderedMap, Severity};
use wb_package::{FileHashes, MANIFEST_PATH, check_package, file_hashes};

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    let mut words = Vec::new();
    for a in args {
        match *a {
            "--help" | "-h" => return Output::ok(help::PACKAGE_HASH_HELP),
            f if f.starts_with("--") && f.len() > 2 => {
                return Output::usage(format!(
                    "`{f}` is not a flag of `wb package hash`. See `wb package hash --help`.\n"
                ));
            }
            w => words.push(w),
        }
    }
    let [dir] = words.as_slice() else {
        return Output::usage("usage: wb package hash <dir>. See `wb package hash --help`.\n");
    };
    let dir = if dir.len() > 1 { dir.trim_end_matches('/') } else { dir };
    let manifest_path = format!("{dir}/{MANIFEST_PATH}");
    let files = match host.read_folder(dir) {
        Ok(f) => f,
        Err(e) => {
            return Output::fail(
                Exit::Target,
                format!(
                    "cannot read the folder `{dir}`: {e}. Check the path, then run `wb package hash {dir}` again.\n"
                ),
            );
        }
    };
    let Some(old_bytes) = files.get(MANIFEST_PATH) else {
        return Output::fail(
            Exit::Target,
            format!(
                "`{dir}` has no {MANIFEST_PATH}. Write one with a \"name\" (the folder's), a \"version\" and \"modules\" (the .bench files it offers), for example {{\"name\": \"tiles\", \"version\": \"1.0.0\", \"modules\": [\"tiles.bench\"]}}, then run `wb package hash {dir}` again.\n"
            ),
        );
    };
    // A non-UTF-8 file the manifest does not list (a screenshot, say) is no part of the package: skipped and said so, not hashed.
    let (mut files, skipped) = carried_files(&files);
    let old_text = String::from_utf8_lossy(old_bytes).into_owned();
    let mut manifest = match parse(&old_text) {
        Ok(Value::Object(m)) => m,
        Ok(_) | Err(_) => {
            return Output::fail(
                Exit::Target,
                format!(
                    "`{manifest_path}` is not a JSON object, so it was left as it was. Write it as {{\"name\": ..., \"version\": ..., \"modules\": [...]}}, then run `wb package hash {dir}` again.\n"
                ),
            );
        }
    };
    let new_hashes = file_hashes(&files);
    let rows = changes(&manifest, &new_hashes);
    let mut listed: Vec<(&String, &String)> = new_hashes.iter().collect();
    listed.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let files_value = Value::Object(listed.iter().map(|(p, h)| ((*p).clone(), Value::string(*h))).collect());
    manifest.insert("files".to_string(), files_value);
    let new_text = pretty(&Value::Object(manifest));
    let count = new_hashes.len();
    let mut stdout = String::new();
    if new_text == old_text {
        stdout.push_str(&format!("unchanged {manifest_path}: {count} files\n"));
    } else {
        if let Err(e) = host.write_file(&manifest_path, new_text.as_bytes()) {
            return Output::fail(
                Exit::Target,
                format!(
                    "cannot write `{manifest_path}`: {e}. Check that it is writable, then run `wb package hash {dir}` again.\n"
                ),
            );
        }
        for r in &rows {
            stdout.push_str(r);
            stdout.push('\n');
        }
        stdout.push_str(&format!("hashed {manifest_path}: {count} files\n"));
    }
    for p in &skipped {
        stdout.push_str(&format!(
            "skipped {p}: not UTF-8 text; a package holds text files only\n"
        ));
    }
    files.insert(MANIFEST_PATH.to_string(), new_text.into_bytes());
    let problems: Vec<String> = check_package(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| match &d.file {
            Some(f) => format!("{} {} ({f})\n  tip: {}\n", d.code, d.message, d.fix),
            None => format!("{} {}\n  tip: {}\n", d.code, d.message, d.fix),
        })
        .collect();
    if problems.is_empty() {
        return Output::ok(stdout);
    }
    // The hashes are written, but the package would still be refused: say why, and exit 1.
    Output {
        stdout,
        stderr: format!(
            "The hashes are filled in, but the package is not valid yet:\n{}Fix the manifest, then run `wb package hash {dir}` again.\n",
            problems.concat()
        ),
        exit: Exit::No,
    }
}

/// The files a package carries: every UTF-8 file, every `.bench` module (a module that is not UTF-8 is kept so the
/// package check names it, K007) and every file the folder's manifest lists (a picture or a ROM the package ships, which
/// travels as bytes), and the paths of the rest (sorted), which a package skips (K024: a non-text file nobody listed is
/// no part of the package). `wb package hash` and `wb bundle` read a folder this way.
pub(crate) fn carried_files(files: &wb_package::Files) -> (wb_package::Files, Vec<String>) {
    let listed: Vec<String> = match files
        .get(MANIFEST_PATH)
        .and_then(|m| std::str::from_utf8(m).ok())
        .map(parse)
    {
        Some(Ok(Value::Object(m))) => match m.get("files") {
            Some(Value::Object(f)) => f.iter().map(|(p, _)| p.clone()).collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let mut kept = wb_package::Files::new();
    let mut skipped = Vec::new();
    for (p, b) in files.iter() {
        if std::str::from_utf8(b).is_ok() || wb_package::paths::is_module_path(p) || listed.contains(p) {
            kept.insert(p.clone(), b.clone());
        } else {
            skipped.push(p.clone());
        }
    }
    skipped.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    (kept, skipped)
}

/// `manifest_text` with its `files` rewritten from `files`' hashes, as `wb package hash` writes it; `None` when the
/// text is not a JSON object. `wb bundle` carries a package's manifest this way, so a bundle is always hashed.
/// Only the files a package carries are listed ([`carried_files`]: text, modules and what the manifest lists).
pub fn hashed_manifest(manifest_text: &str, files: &wb_package::Files) -> Option<String> {
    let (carried, _) = carried_files(files);
    hashed_manifest_all(manifest_text, &carried)
}

/// [`hashed_manifest`] over every file given, whatever its bytes: for a page that carries a package's files as it was
/// delivered (a file it shows no text of included), so a Download lists each one it writes back.
pub fn hashed_manifest_all(manifest_text: &str, files: &wb_package::Files) -> Option<String> {
    rewrite(manifest_text, files, MissingFiles::Drop)
}

/// [`hashed_manifest_all`] with the manifest's own listing kept for a file the given set does not hold: a path the
/// manifest's `files` lists and `files` does not carry keeps the entry it was delivered with, and `modules`, `examples`
/// and `refusals` naming it stay, so a package the page hands on while missing such a file reopens as the delivered one
/// did, with its K004 warning, not refused. The page's Download uses this (leaf KEZvUr).
pub fn hashed_manifest_all_missing_kept(manifest_text: &str, files: &wb_package::Files) -> Option<String> {
    rewrite(manifest_text, files, MissingFiles::Keep)
}

/// What a rewrite does with a path the manifest's `files` lists and the given set does not hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MissingFiles {
    /// Not listed: the manifest names what the set holds.
    Drop,
    /// Listed as delivered, hash included.
    Keep,
}

fn rewrite(manifest_text: &str, files: &wb_package::Files, missing: MissingFiles) -> Option<String> {
    let Ok(Value::Object(mut manifest)) = parse(manifest_text) else {
        return None;
    };
    let hashes = file_hashes(files);
    let mut listed: Vec<(String, Value)> = hashes.iter().map(|(p, h)| (p.clone(), Value::string(h))).collect();
    if missing == MissingFiles::Keep
        && let Some(Value::Object(old)) = manifest.get("files")
    {
        for (p, v) in old.iter() {
            if !hashes.contains_key(p) {
                listed.push((p.clone(), v.clone()));
            }
        }
    }
    listed.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    manifest.insert("files".to_string(), Value::Object(listed.into_iter().collect()));
    Some(pretty(&Value::Object(manifest)))
}

/// One row per file the new hashes add, change or drop, by path, against the manifest's own `files`.
fn changes(manifest: &OrderedMap<String, Value>, new: &FileHashes) -> Vec<String> {
    let old: Vec<(&str, &str)> = match manifest.get("files") {
        Some(Value::Object(m)) => m
            .iter()
            .filter_map(|(p, h)| h.as_str().map(|h| (p.as_str(), h)))
            .collect(),
        _ => Vec::new(),
    };
    let mut paths: Vec<&str> = new
        .keys()
        .map(String::as_str)
        .chain(old.iter().map(|(p, _)| *p))
        .collect();
    paths.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    paths.dedup();
    let mut rows = Vec::new();
    for p in paths {
        let was = old.iter().find(|(q, _)| *q == p).map(|(_, h)| *h);
        match (was, new.get(p)) {
            (None, Some(h)) => rows.push(format!("added {p} {h}")),
            (Some(a), Some(h)) if a != h => rows.push(format!("changed {p} {h}")),
            (Some(_), None) => rows.push(format!("removed {p}")),
            _ => {}
        }
    }
    rows
}

/// The manifest as text: an object a key to a line, a list of plain values on one line, two spaces
/// of indent, a final newline.
fn pretty(v: &Value) -> String {
    let mut out = String::new();
    write(v, 0, &mut out);
    out.push('\n');
    out
}

fn write(v: &Value, depth: usize, out: &mut String) {
    let pad = |n: usize| "  ".repeat(n);
    match v {
        Value::Object(m) if !m.is_empty() => {
            out.push_str("{\n");
            let last = m.len() - 1;
            for (i, (k, item)) in m.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&canonical(&Value::string(k.as_str())));
                out.push_str(": ");
                write(item, depth + 1, out);
                out.push_str(if i == last { "\n" } else { ",\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        Value::Array(items) if items.iter().any(|i| matches!(i, Value::Object(_) | Value::Array(_))) => {
            out.push_str("[\n");
            let last = items.len() - 1;
            for (i, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                write(item, depth + 1, out);
                out.push_str(if i == last { "\n" } else { ",\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&canonical(item));
            }
            out.push(']');
        }
        other => out.push_str(&canonical(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "{\"name\":\"tiles\",\"version\":\"1.0.0\",\"modules\":[\"tiles.bench\",\"gone.bench\"],\"files\":{\"tiles.bench\":\"sha256-old=\",\"gone.bench\":\"sha256-gone=\"}}";

    fn files() -> wb_package::Files {
        let mut f = wb_package::Files::new();
        f.insert("tiles.bench".into(), b"new bytes".to_vec());
        f
    }

    /// A file the manifest lists and the given set does not hold keeps its delivered `files` entry, so the
    /// package handed on still names it; the given files are rehashed, the manifest's other keys kept.
    #[test]
    fn missing_keeps_its_delivered_entry_and_present_files_are_rehashed() {
        let out = hashed_manifest_all_missing_kept(OLD, &files()).unwrap();
        let Ok(Value::Object(m)) = parse(&out) else {
            panic!("the manifest is an object")
        };
        let Some(Value::Object(listed)) = m.get("files") else {
            panic!("files is an object")
        };
        assert_eq!(
            listed.get("tiles.bench"),
            Some(&Value::string(wb_package::hash_bytes(b"new bytes")))
        );
        assert_eq!(listed.get("gone.bench"), Some(&Value::string("sha256-gone=")));
        let Some(Value::Array(modules)) = m.get("modules") else {
            panic!("modules is an array")
        };
        assert_eq!(modules.len(), 2, "modules are unchanged");
    }

    /// With every listed file given, the result is [`hashed_manifest_all`]'s: nothing kept, everything rehashed.
    #[test]
    fn all_present_matches_hashed_manifest_all() {
        let mut all = files();
        all.insert("gone.bench".into(), b"still here".to_vec());
        assert_eq!(
            hashed_manifest_all_missing_kept(OLD, &all),
            hashed_manifest_all(OLD, &all)
        );
    }

    /// A manifest that is not a JSON object is not rewritten.
    #[test]
    fn a_manifest_that_is_not_an_object_is_none() {
        assert_eq!(hashed_manifest_all_missing_kept("[1]", &files()), None);
    }
}
