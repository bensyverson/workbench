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
    // A package holds text files only: a non-UTF-8 file (a screenshot, say) is skipped and said so, not hashed.
    let (mut files, skipped) = text_files(&files);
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

/// The files a package may carry: every UTF-8 file and every `.bench` module (a module that is not UTF-8 is kept so the
/// package check names it, K007), and the paths of the rest (sorted), which a package skips because a package holds text
/// files only (K024). `wb package hash` and `wb bundle` read a folder this way.
pub(crate) fn text_files(files: &wb_package::Files) -> (wb_package::Files, Vec<String>) {
    let mut kept = wb_package::Files::new();
    let mut skipped = Vec::new();
    for (p, b) in files.iter() {
        if std::str::from_utf8(b).is_ok() || wb_package::paths::is_module_path(p) {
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
/// Only text files are listed: a package holds text files only (K024).
pub fn hashed_manifest(manifest_text: &str, files: &wb_package::Files) -> Option<String> {
    let (text_files, _) = text_files(files);
    hashed_manifest_all(manifest_text, &text_files)
}

/// [`hashed_manifest`] over every file given, whatever its bytes: for a page that carries a package's files as it was
/// delivered (a file it shows no text of included), so a Download lists each one it writes back.
pub fn hashed_manifest_all(manifest_text: &str, files: &wb_package::Files) -> Option<String> {
    let Ok(Value::Object(mut manifest)) = parse(manifest_text) else {
        return None;
    };
    let hashes = file_hashes(files);
    let mut listed: Vec<(&String, &String)> = hashes.iter().collect();
    listed.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let files_value = Value::Object(listed.iter().map(|(p, h)| ((*p).clone(), Value::string(*h))).collect());
    manifest.insert("files".to_string(), files_value);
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
