//! `wb bundle`: the single-file page.

use crate::{Exit, Host, Output};
use std::path::Path;
use wb_bundle::{Doc, build};

pub(crate) const HELP: &str = "\
wb bundle <file.bench>... --wasm <core.wasm> --out <page.html>

Writes the single-file page: the page's code, the core (the wasm, as base64) and the named
Bench files, in one HTML file that opens from disk (file://) and in a published artifact.
The first file is the one the page opens. Writes only --out.

The core is built with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`;
the file is target/wasm32-unknown-unknown/release/wb_wasm.wasm.

example
  wb bundle optics.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out page.html
";

pub(crate) const USAGE: &str =
    "usage: wb bundle <file.bench>... --wasm <core.wasm> --out <page.html>. See `wb bundle --help`.\n";

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    let mut files: Vec<&str> = Vec::new();
    let (mut wasm, mut out_path) = (None, None);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--help" | "-h" => return Output::ok(HELP),
            "--wasm" => wasm = it.next(),
            "--out" => out_path = it.next(),
            f if f.starts_with("--") => {
                return Output::usage(format!("`{f}` is not a flag of `wb bundle`. See `wb bundle --help`.\n"));
            }
            w => files.push(w),
        }
    }
    let (Some(wasm), Some(out_path)) = (wasm, out_path) else {
        return Output::usage(format!("`wb bundle` needs --wasm and --out. {USAGE}"));
    };
    if files.is_empty() {
        return Output::usage(USAGE);
    }
    let bytes = match host.read_bytes(wasm) {
        Ok(b) => b,
        Err(e) => {
            return Output::fail(
                Exit::Target,
                format!(
                    "cannot read `{wasm}`: {e}. Build it with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`.\n"
                ),
            );
        }
    };
    let mut texts = Vec::new();
    for f in &files {
        match host.read_entry(f) {
            Ok(t) => texts.push((file_name(f), t)),
            Err(e) => {
                return Output::fail(
                    Exit::Target,
                    format!("cannot read `{f}`: {e}. Check the path, then run `wb bundle` again.\n"),
                );
            }
        }
    }
    let docs: Vec<Doc> = texts.iter().map(|(name, text)| Doc { name, text }).collect();
    let page = build(&bytes, &docs);
    match host.write_file(out_path, page.as_bytes()) {
        Ok(()) => Output::ok(format!(
            "wrote {out_path} ({} bytes: core {} bytes, {} file{})\n",
            page.len(),
            bytes.len(),
            docs.len(),
            if docs.len() == 1 { "" } else { "s" }
        )),
        Err(e) => Output::fail(
            Exit::Target,
            format!("cannot write `{out_path}`: {e}. Check the folder exists and is writable.\n"),
        ),
    }
}

/// The last path component, as the page names the document.
fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}
