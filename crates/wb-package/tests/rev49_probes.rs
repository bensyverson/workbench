//! Probes from the rev49-pkg review of a6b33fe2.

use wb_base::{OrderedMap, Rng};
use wb_package::paths::is_package_path;
use wb_package::{Files, ZipEntry, check_manifest, check_package, read_bundle, write_bundle, zip_stored};

fn pieces() -> Vec<&'static str> {
    vec![
        "{",
        "}",
        "[",
        "]",
        "\"",
        ":",
        ",",
        "format",
        "wb-bundle",
        "files",
        "base64",
        "name",
        "modules",
        "version",
        "a.bench",
        "\\u0000",
        "\\ud800",
        "\\",
        "/",
        "..",
        ".",
        "\u{feff}",
        "\u{2028}",
        "é",
        "😀",
        "0.1.0",
        "sha256-",
        "null",
        "true",
        "1e999",
        "-0",
        " ",
        "\n",
        "A",
        "=",
        "Zg==",
        "*",
    ]
}

#[test]
fn fuzz_never_panics() {
    let mut rng = Rng::new(49);
    let p = pieces();
    for _ in 0..30_000 {
        let n = rng.int(0, 30);
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(rng.pick(&p));
        }
        let _ = read_bundle(&s);
        let _ = check_manifest(&s);
        let _ = is_package_path(&s);
        let _ = wb_base::base64::decode(&s);
        let _ = zip_stored(&[ZipEntry { name: &s, bytes: b"x" }]);
    }
}

#[test]
fn deep_nesting_does_not_overflow() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(read_bundle(&deep).is_err());
    assert!(check_manifest(&deep).is_err());
    let deep = format!("{{\"format\":\"wb-bundle\",\"files\":{}", "{\"a\":".repeat(100_000));
    assert!(read_bundle(&deep).is_err());
    let parens = format!("{}x{}", "(".repeat(200_000), ")".repeat(200_000));
    assert!(wb_package::license::is_license_expression(&parens));
}

#[test]
fn bundles_round_trip_random_files() {
    let mut rng = Rng::new(7);
    for round in 0..400 {
        let mut files: Files = OrderedMap::new();
        for i in 0..rng.int(0, 5) {
            let len = rng.int(0, 40) as usize;
            let bytes: Vec<u8> = if rng.chance(0.5) {
                (0..len).map(|_| rng.int(0, 255) as u8).collect()
            } else {
                let alphabet = [
                    "a", "é", "\u{feff}", "\u{2028}", "\"", "\\", "\0", "\u{7f}", "😀", "\n", "/",
                ];
                (0..len / 4)
                    .flat_map(|_| rng.pick(&alphabet).bytes().collect::<Vec<_>>())
                    .collect()
            };
            files.insert(
                format!("d{}/f{i}{}", rng.int(0, 2), rng.pick(&["", ".bench", ".png"])),
                bytes,
            );
        }
        let text = write_bundle(&files);
        let back = read_bundle(&text).unwrap_or_else(|d| panic!("round {round}: {d:?}\n{text}"));
        assert_eq!(back.len(), files.len(), "round {round}");
        for (p, b) in files.iter() {
            assert_eq!(back.get(p.as_str()), Some(b), "round {round}: {p}");
        }
        assert_eq!(write_bundle(&back), text, "round {round}");
    }
}

#[test]
fn bundle_refuses_bad_paths_and_a_bom() {
    for p in [
        "../x",
        "/x",
        "a\\\\b",
        "a//b",
        "a/./b",
        "a\\u0000b",
        "",
        "a/",
        " a",
        "a /b",
        "C:x",
        "a\\u000ab",
    ] {
        let text = format!("{{\"format\":\"wb-bundle\",\"files\":{{\"{p}\":\"x\"}}}}");
        assert!(read_bundle(&text).is_err(), "{p}");
    }
    let ok = "{\"format\":\"wb-bundle\",\"files\":{}}";
    assert!(read_bundle(ok).is_ok());
    assert!(
        read_bundle(&format!("\u{feff}{ok}")).is_err(),
        "JSON.parse refuses a BOM"
    );
    assert!(read_bundle(&format!("{ok} x")).is_err());
}

#[test]
fn zip_refuses_a_name_that_leaves_the_folder() {
    for name in ["../x", "/x", "a/../x", "a\\x", "a\0b", "", "a//b", "./x", "a/"] {
        assert!(zip_stored(&[ZipEntry { name, bytes: b"" }]).is_err(), "{name:?}");
    }
}

#[test]
fn zip_many_entries_is_refused_not_panicked() {
    let names: Vec<String> = (0..0xffff).map(|i| format!("f{i}")).collect();
    let entries: Vec<ZipEntry<'_>> = names.iter().map(|n| ZipEntry { name: n, bytes: b"" }).collect();
    assert!(zip_stored(&entries).is_err());
    let names: Vec<String> = (0..0xfffe).map(|i| format!("f{i}")).collect();
    let entries: Vec<ZipEntry<'_>> = names.iter().map(|n| ZipEntry { name: n, bytes: b"" }).collect();
    assert!(zip_stored(&entries).is_ok());
}

#[test]
fn check_package_on_odd_files_does_not_panic() {
    let mut files: Files = OrderedMap::new();
    files.insert("wb-package.json".into(), vec![0xff, 0xfe]);
    let _ = check_package(&files);
    files.insert("wb-package.json".into(), b"\xef\xbb\xbf{}".to_vec());
    let _ = check_package(&files);
}

fn package_with(extra_bench: bool) -> Files {
    let mut list: Vec<(&str, Vec<u8>)> = vec![("a.bench", b"x\n".to_vec())];
    if extra_bench {
        list.push(("hidden.bench", b"y\n".to_vec()));
    }
    let hashes: Vec<String> = list
        .iter()
        .map(|(p, b)| format!("\"{p}\":\"{}\"", wb_package::hash_bytes(b)))
        .collect();
    let manifest = format!(
        r#"{{"name":"a","version":"1.0.0","modules":["a.bench"],"files":{{{}}}}}"#,
        hashes.join(",")
    );
    let mut f: Files = OrderedMap::new();
    f.insert("wb-package.json".into(), manifest.into_bytes());
    for (p, b) in list {
        f.insert(p.into(), b);
    }
    f
}

#[test]
fn a_bundle_sorts_paths_by_code_unit_where_javascript_puts_integer_names_first() {
    // JS's Object.fromEntries orders "2" before "10"; this crate writes "10" first. Documented divergence.
    let mut files: Files = OrderedMap::new();
    files.insert("2".into(), b"b".to_vec());
    files.insert("10".into(), b"a".to_vec());
    let text = write_bundle(&files);
    assert!(text.find("\"10\"").unwrap() < text.find("\"2\"").unwrap());
}

/// The package is the files `modules` lists ([decide.package-exports]): a held .bench file it does not list
/// is a warning.
#[test]
fn a_bench_file_that_modules_does_not_list() {
    assert!(package_with(false).len() == 2);
    let c = check_package(&package_with(true));
    assert!(
        !c.diagnostics.is_empty(),
        "hidden.bench is a .bench file the manifest does not list in modules"
    );
}

#[test]
fn bidi_override_in_a_path() {
    assert!(
        !is_package_path("a\u{202e}b.bench"),
        "a right-to-left override spoofs a name in every listing"
    );
}

#[test]
fn a_file_and_a_folder_of_one_name() {
    let r = zip_stored(&[
        ZipEntry { name: "a", bytes: b"x" },
        ZipEntry {
            name: "a/b",
            bytes: b"y",
        },
    ]);
    assert!(r.is_err(), "no folder can hold both: an unzip fails or drops one");
    let text = r#"{"format":"wb-bundle","files":{"a":"x","a/b":"y"}}"#;
    assert!(read_bundle(text).is_err());
}

#[test]
fn the_unlisted_bench_warning_is_a_registered_warning_naming_the_file() {
    let c = check_package(&package_with(true));
    assert_eq!(c.diagnostics.len(), 1);
    let d = &c.diagnostics[0];
    assert_eq!(d.code, "K023");
    assert_eq!(d.severity, wb_base::Severity::Warning);
    assert_eq!(d.file.as_deref(), Some("hidden.bench"));
    assert!(d.message.contains("hidden.bench") && !d.fix.is_empty());
    let k = wb_package::CODES.iter().find(|k| k.code == "K023").expect("registered");
    assert_eq!(k.severity, wb_base::Severity::Warning);
    assert_eq!(check_package(&package_with(false)).diagnostics, vec![]);
}

#[test]
fn format_controls_are_refused_in_a_path_everywhere() {
    for c in [
        '\u{ad}',
        '\u{61c}',
        '\u{200b}',
        '\u{200c}',
        '\u{200f}',
        '\u{202a}',
        '\u{202e}',
        '\u{2060}',
        '\u{2064}',
        '\u{2066}',
        '\u{2069}',
        '\u{feff}',
        '\u{fff9}',
        '\u{e0001}',
        '\u{e007f}',
    ] {
        let name = format!("a{c}b.bench");
        assert!(!is_package_path(&name), "{c:?}");
        assert!(wb_package::paths::is_format_control(c), "{c:?}");
        assert!(matches!(
            zip_stored(&[ZipEntry {
                name: &name,
                bytes: b""
            }]),
            Err(wb_package::ZipError::BadName(_))
        ));
        let mut esc = String::new();
        for u in name.encode_utf16() {
            esc.push_str(&format!("\\u{u:04x}"));
        }
        let text = format!("{{\"format\":\"wb-bundle\",\"files\":{{\"{esc}\":\"x\"}}}}");
        assert!(read_bundle(&text).is_err(), "{c:?}");
        let manifest = format!(
            r#"{{"name":"a","version":"1.0.0","modules":["a.bench"],"files":{{"a.bench":"{h}","{esc}":"{h}"}}}}"#,
            h = wb_package::hash_bytes(b"x")
        );
        assert!(check_manifest(&manifest).is_err(), "{c:?}");
    }
    for c in [
        'a',
        'é',
        '😀',
        '\u{200a}',
        '\u{2065}',
        '\u{e0000}',
        '\u{e0080}',
        '\u{2028}',
    ] {
        assert!(!wb_package::paths::is_format_control(c), "{c:?}");
    }
    assert!(is_package_path("é😀/a.bench"));
}

#[test]
fn a_file_and_a_folder_of_one_name_is_refused_in_a_manifest_and_a_zip() {
    let h = wb_package::hash_bytes(b"x");
    let manifest =
        format!(r#"{{"name":"a","version":"1.0.0","modules":["a/b.bench"],"files":{{"a":"{h}","a/b.bench":"{h}"}}}}"#);
    let d = check_manifest(&manifest).unwrap_err();
    assert!(
        d.iter().all(|d| d.code == "K002") && d.iter().any(|d| d.message.contains("\"a\"")),
        "{d:?}"
    );
    let ok = format!(
        r#"{{"name":"a","version":"1.0.0","modules":["a/b.bench"],"files":{{"a.txt":"{h}","a/b.bench":"{h}","a/c/d":"{h}"}}}}"#
    );
    assert!(check_manifest(&ok).is_ok());
    let r = zip_stored(&[
        ZipEntry {
            name: "a/b",
            bytes: b"y",
        },
        ZipEntry { name: "a", bytes: b"x" },
    ]);
    assert!(matches!(r, Err(wb_package::ZipError::FileAndFolder { .. })), "{r:?}");
    let r = zip_stored(&[
        ZipEntry {
            name: "a/b/c",
            bytes: b"y",
        },
        ZipEntry {
            name: "a/b",
            bytes: b"x",
        },
    ]);
    assert!(matches!(r, Err(wb_package::ZipError::FileAndFolder { .. })), "{r:?}");
    assert!(
        zip_stored(&[
            ZipEntry { name: "a", bytes: b"x" },
            ZipEntry {
                name: "ab/c",
                bytes: b"y"
            },
            ZipEntry {
                name: "a.b",
                bytes: b"y"
            },
        ])
        .is_ok()
    );
    let text = r#"{"format":"wb-bundle","files":{"a/b":"y","a":"x"}}"#;
    let d = read_bundle(text).unwrap_err();
    assert_eq!(d[0].code, "K010");
}
