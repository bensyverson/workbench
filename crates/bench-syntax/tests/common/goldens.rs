//! Reads the frozen goldens the retired JS parser module wrote (2026-12-04); see the README.

use std::path::{Path, PathBuf};
use wb_base::{Value, parse, sha256_sri};

pub fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn repo_root() -> PathBuf {
    crate_dir().join("../..")
}

fn read(name: &str) -> Value {
    let path = crate_dir().join("tests/golden").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; the goldens are frozen files, restore them from git",
            path.display()
        )
    });
    parse(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("golden entry lacks a string {key}"))
}

fn entries(v: &Value) -> &[Value] {
    v.as_array().expect("an array of entries")
}

pub struct CorpusFile {
    pub path: String,
    pub source: String,
    /// The SRI hash of the canonical JS dump.
    pub dump_hash: String,
}

/// The corpus: every `.bench` file under `scripts/bench-lang-trial/legs`, as the golden lists them.
/// A file whose bytes no longer match the golden's hash means the golden is stale.
pub fn corpus() -> Vec<CorpusFile> {
    entries(&read("corpus.json"))
        .iter()
        .map(|e| {
            let path = text(e, "path");
            let full = repo_root().join(path);
            let source = std::fs::read_to_string(&full).unwrap_or_else(|err| panic!("{path}: {err}"));
            assert_eq!(
                sha256_sri(source.as_bytes()),
                text(e, "source"),
                "{path} changed since the frozen golden was written; restore the file, or update the golden by hand with a written reason"
            );
            CorpusFile {
                path: path.to_string(),
                source,
                dump_hash: text(e, "dump").to_string(),
            }
        })
        .collect()
}

/// `(source, canonical JS dump)` for each string the retired JS parser module's tests parsed.
pub fn test_strings() -> Vec<(String, String)> {
    entries(&read("test-strings.json"))
        .iter()
        .map(|e| (text(e, "source").to_string(), text(e, "dump").to_string()))
        .collect()
}

pub struct Mutants {
    pub seed: u32,
    pub count: usize,
    /// One per mutant: the SRI hash of the JS dump, or `None` for a mutant the JS parser answers
    /// in a way a Rust string cannot (a lone surrogate, a range past the end).
    pub hashes: Vec<Option<String>>,
}

pub fn mutants() -> Mutants {
    let v = read("mutants.json");
    let hashes = v
        .get("hashes")
        .and_then(Value::as_array)
        .expect("hashes")
        .iter()
        .map(|h| h.as_str().map(str::to_string))
        .collect();
    Mutants {
        seed: v.get("seed").and_then(Value::as_f64).expect("seed") as u32,
        count: v.get("count").and_then(Value::as_f64).expect("count") as usize,
        hashes,
    }
}

/// Corpus sources, then the test strings: what the mutants are drawn from.
pub fn pool(corpus: &[CorpusFile], strings: &[(String, String)]) -> Vec<String> {
    corpus
        .iter()
        .map(|c| c.source.clone())
        .chain(strings.iter().map(|(s, _)| s.clone()))
        .collect()
}

/// Where a failing comparison writes the Rust dump, indented, for diffing with the JS one.
pub fn scratch(name: &str) -> PathBuf {
    let dir = repo_root().join("target/bench-syntax-parity");
    std::fs::create_dir_all(&dir).expect("create target/bench-syntax-parity");
    Path::new(&dir).join(name)
}
