//! `wb bundle`: the single-file page.

use crate::{Exit, Host, Output};
use std::collections::HashSet;
use std::path::Path;
use wb_bundle::{Doc, build};

pub(crate) const HELP: &str = "\
wb bundle <file.bench>... [--package <folder>]... --wasm <core.wasm> --out <page.html>

Writes the single-file page: the page's code, the core (the wasm, as base64) and the named
Bench files, in one HTML file that opens from disk (file://) and in a published artifact.
The first file is the one the page opens. Writes only --out.

--package <folder>  a package the first file uses: its wb-package.json and every file it lists,
                    opened beside the Program (a workbench file's parts). Repeat for each.
                    A package a file uses and no --package names is found as `wb check` finds it:
                    `packages/<name>/` in the first file's folder or the first folder above it with
                    one; the kit's own (view, units, workbench, shade) need none. One that is not
                    found is refused, with where it looked.

The core is built with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`;
the file is target/wasm32-unknown-unknown/release/wb_wasm.wasm.

example
  wb bundle optics.bench --wasm target/wasm32-unknown-unknown/release/wb_wasm.wasm --out page.html
";

pub(crate) const USAGE: &str =
    "usage: wb bundle <file.bench>... --wasm <core.wasm> --out <page.html>. See `wb bundle --help`.\n";

pub(crate) fn run(args: &[&str], host: &dyn Host) -> Output {
    let mut files: Vec<&str> = Vec::new();
    let mut packages: Vec<&str> = Vec::new();
    let (mut wasm, mut out_path) = (None, None);
    let mut it = args.iter().copied();
    while let Some(a) = it.next() {
        match a {
            "--help" | "-h" => return Output::ok(HELP),
            "--wasm" => wasm = it.next(),
            "--out" => out_path = it.next(),
            "--package" => match it.next() {
                Some(dir) => packages.push(dir),
                None => return Output::usage(format!("`--package` needs a folder. {USAGE}")),
            },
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
    let mut package_files: Vec<(String, String, String)> = Vec::new();
    for dir in &packages {
        match package_docs(dir, host) {
            Ok(mut d) => package_files.append(&mut d),
            Err(o) => return o,
        }
    }
    if let Err(o) = carry_found_packages(&files, &texts, &mut package_files, host) {
        return o;
    }
    let mut docs: Vec<Doc> = texts
        .iter()
        .map(|(name, text)| Doc {
            name,
            text,
            package: None,
        })
        .collect();
    docs.extend(package_files.iter().map(|(label, name, text)| Doc {
        name,
        text,
        package: Some(label),
    }));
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

/// Every package a bundled file or a carried package `use`s that no `--package` named and the kit does not hold:
/// found as `wb check` finds it (`packages/<name>/` in the first file's folder or the first folder above it with
/// one) and carried along, or refused with where it looked. A page opened on a lone file would otherwise say A005.
fn carry_found_packages(
    files: &[&str],
    texts: &[(String, String)],
    package_files: &mut Vec<(String, String, String)>,
    host: &dyn Host,
) -> Result<(), Output> {
    let Some(first) = files.first() else {
        return Ok(());
    };
    // the search starts at the folder of the file the page opens, which the host remembers as the last it read
    let _ = host.read_entry(first);
    let mut carried: HashSet<String> = package_files.iter().map(|(label, _, _)| label.clone()).collect();
    let mut pending: Vec<(String, String)> = texts.to_vec();
    pending.extend(
        package_files
            .iter()
            .filter(|(_, name, _)| name.ends_with(".bench"))
            .map(|(_, name, text)| (name.clone(), text.clone())),
    );
    while let Some((from, text)) = pending.pop() {
        for u in &bench_syntax::parse(&text).file.uses {
            if u.is_file || bench_check::is_builtin_package(&u.path) || carried.contains(&u.path) {
                continue;
            }
            let Some(dir) = host.package_dir(&u.path) else {
                return Err(Output::fail(
                    Exit::Target,
                    format!(
                        "`{from}` uses the package `{name}`, and no `packages/{name}/` folder is in the folder of `{first}` or above it. Make the folder, or name it with `--package <folder>`.\n",
                        name = u.path
                    ),
                ));
            };
            let mut found = package_docs(&dir, host)?;
            carried.insert(u.path.clone());
            pending.extend(
                found
                    .iter()
                    .filter(|(_, name, _)| name.ends_with(".bench"))
                    .map(|(_, name, text)| (name.clone(), text.clone())),
            );
            package_files.append(&mut found);
        }
    }
    Ok(())
}

/// The last path component, as the page names the document.
fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// A package folder's documents: its manifest, then every file the manifest lists, each as (label, path, text). The
/// label is the manifest's name, which `use "<name>"` finds.
fn package_docs(dir: &str, host: &dyn Host) -> Result<Vec<(String, String, String)>, Output> {
    let unreadable = |path: &str, e: &str| {
        Output::fail(
            Exit::Target,
            format!("cannot read `{path}`: {e}. Check that `{dir}` is a package folder, then run `wb bundle` again.\n"),
        )
    };
    let manifest_path = format!("{dir}/{}", wb_package::MANIFEST_PATH);
    let manifest = host
        .read_entry(&manifest_path)
        .map_err(|e| unreadable(&manifest_path, &e))?;
    let m = wb_package::check_manifest(&manifest).map_err(|e| unreadable(&manifest_path, &format!("{e:?}")))?;
    let mut out = vec![(m.name.clone(), wb_package::MANIFEST_PATH.to_owned(), manifest.clone())];
    for path in m.files.keys() {
        let full = format!("{dir}/{path}");
        let text = host.read_entry(&full).map_err(|e| unreadable(&full, &e))?;
        out.push((m.name.clone(), path.clone(), text));
    }
    Ok(out)
}
