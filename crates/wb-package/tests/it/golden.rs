//! Reads the goldens the retired JS parity job writes from the retired JS package module and the retired JS zip module.

use std::path::PathBuf;
use wb_base::{OrderedMap, Value, base64, parse};
use wb_package::{FileHashes, Files, ZipEntry, content_key, crc32, hash_bytes, read_bundle, write_bundle, zip_stored};

fn golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; the golden is a frozen fixture of a retired JS reference",
            path.display()
        )
    });
    parse(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("golden case lacks {key}"))
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    field(v, key)
        .as_str()
        .unwrap_or_else(|| panic!("{key} is not a string"))
}

fn cases<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key)
        .as_array()
        .unwrap_or_else(|| panic!("{key} is not an array"))
}

/// The golden's `{ text }` or `{ base64 }` as bytes.
fn content(v: &Value) -> Vec<u8> {
    match v.get("text") {
        Some(t) => t.as_str().unwrap().as_bytes().to_vec(),
        None => base64::decode(str_of(v, "base64")).expect("base64"),
    }
}

#[test]
fn hash_matches_kit_package() {
    let g = golden("hash.json");
    let hashes = cases(&g, "hashes");
    assert!(hashes.len() >= 6, "the corpus shrank");
    for case in hashes {
        let name = str_of(case, "name");
        assert_eq!(
            hash_bytes(&content(field(case, "content"))),
            str_of(case, "hash"),
            "{name}"
        );
    }
}

#[test]
fn content_key_matches_kit_package() {
    let g = golden("hash.json");
    let keys = cases(&g, "keys");
    assert!(keys.len() >= 5, "the corpus shrank");
    for case in keys {
        let name = str_of(case, "name");
        let Value::Object(files) = field(case, "files") else {
            panic!("{name}: files")
        };
        let hashes: FileHashes = files
            .iter()
            .map(|(p, h)| (p.clone(), h.as_str().unwrap().to_string()))
            .collect();
        assert_eq!(
            content_key(&hashes, str_of(case, "manifest")),
            str_of(case, "key"),
            "{name}"
        );
    }
}

fn entries(case: &Value) -> Vec<(String, Vec<u8>)> {
    cases(case, "entries")
        .iter()
        .map(|e| {
            (
                str_of(e, "name").to_string(),
                base64::decode(str_of(e, "base64")).unwrap(),
            )
        })
        .collect()
}

fn zip_of(list: &[(String, Vec<u8>)]) -> Result<Vec<u8>, wb_package::ZipError> {
    let entries: Vec<ZipEntry<'_>> = list.iter().map(|(n, b)| ZipEntry { name: n, bytes: b }).collect();
    zip_stored(&entries)
}

#[test]
fn crc32_matches_kit_zip() {
    let g = golden("zip.json");
    for case in cases(&g, "crc32") {
        let want = field(case, "crc32").as_f64().unwrap() as u32;
        assert_eq!(
            crc32(&base64::decode(str_of(case, "base64")).unwrap()),
            want,
            "{}",
            str_of(case, "name")
        );
    }
}

#[test]
fn zip_bytes_equal_kit_zip() {
    let g = golden("zip.json");
    let zips = cases(&g, "zips");
    assert!(zips.len() >= 7, "the corpus shrank");
    for case in zips {
        let name = str_of(case, "name");
        let want = base64::decode(str_of(case, "zip")).unwrap();
        let got = zip_of(&entries(case)).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(got == want, "{name}: {} bytes, want {}", got.len(), want.len());
    }
}

#[test]
fn zip_refuses_what_kit_zip_refuses() {
    let g = golden("zip.json");
    let refused = cases(&g, "refused");
    assert!(refused.len() >= 11, "the corpus shrank");
    for case in refused {
        let name = str_of(case, "name");
        assert!(zip_of(&entries(case)).is_err(), "{name} was not refused");
    }
}

fn files_of(case: &Value) -> Files {
    let Value::Object(m) = field(case, "files") else {
        panic!("files")
    };
    let mut out: Files = OrderedMap::new();
    for (p, c) in m.iter() {
        out.insert(p.clone(), content(c));
    }
    out
}

#[test]
fn bundle_text_equals_kit_package() {
    let g = golden("bundle.json");
    let all = g.as_array().unwrap();
    assert!(all.len() >= 5, "the corpus shrank");
    for case in all {
        let name = str_of(case, "name");
        let files = files_of(case);
        let want = str_of(case, "bundle");
        assert_eq!(write_bundle(&files), want, "{name}");
        // And it reads back to the same bytes.
        let back = read_bundle(want).unwrap_or_else(|d| panic!("{name}: {d:?}"));
        assert_eq!(back.len(), files.len(), "{name}");
        for (p, bytes) in files.iter() {
            assert_eq!(back.get(p.as_str()), Some(bytes), "{name}: {p}");
        }
    }
}
