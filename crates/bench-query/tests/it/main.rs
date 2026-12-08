//! One integration-test binary for the crate: each file beside this one is a module.

mod examples;
mod rev71_probes;
mod small;
mod sweep;

use bench_check::{Checked, FileId, MemorySources, check};
use bench_query::{Answer, Miss, Place, query};
use std::path::{Path, PathBuf};

pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// An example's entry file checked with every package of its `packages/` folder, each in its manifest's module order.
pub(crate) fn example(dir: &str, entry: &str) -> Checked {
    let base = root().join("examples").join(dir);
    let text = std::fs::read_to_string(base.join(entry)).expect("the entry file");
    let mut sources = MemorySources::new();
    for e in std::fs::read_dir(base.join("packages")).expect("the packages folder") {
        let pkg = e.expect("a package").path();
        let name = pkg.file_name().expect("a name").to_string_lossy().into_owned();
        let manifest = std::fs::read_to_string(pkg.join("wb-package.json")).expect("a manifest");
        let manifest = wb_base::parse(&manifest).expect("JSON");
        let modules: Vec<String> = match manifest.get("modules") {
            Some(wb_base::Value::Array(m)) => m.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => panic!("{name} lists no modules"),
        };
        let files: Vec<(String, String)> = modules
            .iter()
            .map(|m| (m.clone(), std::fs::read_to_string(pkg.join(m)).expect("a module")))
            .collect();
        let list: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        sources = sources.with_package_files(&name, &list);
        for (path, bytes) in data_files(&pkg, "") {
            sources = sources.with_package_data_file(&name, &path, &bytes);
        }
    }
    check(entry, &text, &sources)
}

/// Every file under a package folder that is not Bench or the manifest, by its path in the package.
fn data_files(dir: &Path, prefix: &str) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).expect("a folder") {
        let path = e.expect("an entry").path();
        let name = format!("{prefix}{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            out.extend(data_files(&path, &format!("{name}/")));
        } else if !name.ends_with(".bench") && name != "wb-package.json" {
            out.push((name, std::fs::read(&path).expect("a data file")));
        }
    }
    out
}

/// The byte offset of `needle`'s `nth` occurrence (from 0) in `file`, plus `into` bytes.
pub(crate) fn offset(c: &Checked, file: FileId, needle: &str, nth: usize, into: usize) -> usize {
    let text = &c.file(file).text;
    let at = text
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("`{needle}` #{nth} is not in {}", c.file(file).path))
        .0;
    at + into
}

pub(crate) fn at(c: &Checked, file: FileId, needle: &str, nth: usize, into: usize) -> Answer {
    let byte = offset(c, file, needle, nth, into);
    query(c, Place::Offset { file, byte }).unwrap_or_else(|m| panic!("nothing at `{needle}`: {m:?}"))
}

pub(crate) fn named(c: &Checked, name: &str) -> Result<Answer, Miss> {
    query(c, Place::Name { file: None, name })
}

/// The text of a span of a file.
pub(crate) fn text_at(c: &Checked, file: FileId, span: wb_base::Span) -> String {
    c.file(file).text[span.start..span.end].to_owned()
}

/// The file of a package's module.
pub(crate) fn package_file(c: &Checked, pkg: &str, path: &str) -> FileId {
    (0..c.files.len())
        .map(|i| FileId(i as u32))
        .find(|&f| c.file(f).pkg.as_deref() == Some(pkg) && c.file(f).path == path)
        .unwrap_or_else(|| panic!("no file {path} of {pkg}"))
}

pub(crate) const ENTRY: FileId = FileId(0);
