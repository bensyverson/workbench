//! A small package for the origin and notices tests.

use wb_base::json::{Value, canonical, parse};
use wb_package::{Files, MANIFEST_PATH, hash_bytes};

pub const MODULE: &str = "pub fn f() {}\n";

pub fn put(f: &mut Files, path: &str, text: &str) {
    f.insert(path.to_string(), text.as_bytes().to_vec());
}

/// The manifest's object.
pub fn manifest_of(f: &Files) -> wb_base::OrderedMap<String, Value> {
    let text = std::str::from_utf8(f.get(MANIFEST_PATH).expect("a manifest")).expect("text");
    match parse(text.trim_start_matches('\u{feff}')).expect("JSON") {
        Value::Object(m) => m,
        _ => panic!("an object"),
    }
}

pub fn set(f: &mut Files, key: &str, value: Value) {
    let mut m = manifest_of(f);
    m.insert(key.to_string(), value);
    put(f, MANIFEST_PATH, &canonical(&Value::Object(m)));
}

/// Writes the manifest's `files` from the files, as `wb package hash` does.
pub fn rehash(f: &mut Files) {
    let list = wb_package::file_hashes(f);
    set(
        f,
        "files",
        Value::Object(list.iter().map(|(p, h)| (p.clone(), Value::string(h))).collect()),
    );
}

/// The package `x`: a module and a data file, plus `extra` files and `license`.
pub fn package(license: Option<&str>, extra: &[(&str, &str)]) -> Files {
    let mut f = Files::new();
    put(
        &mut f,
        MANIFEST_PATH,
        r#"{"name":"x","version":"0.1.0","description":"d","modules":["x.bench"],"files":{}}"#,
    );
    put(&mut f, "x.bench", MODULE);
    put(&mut f, "data/noise.txt", "noise\n");
    for (p, t) in extra {
        put(&mut f, p, t);
    }
    if let Some(l) = license {
        set(&mut f, "license", Value::string(l));
    }
    rehash(&mut f);
    let _ = hash_bytes;
    f
}
