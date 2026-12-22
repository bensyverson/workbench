//! Every rule of the manifest has an accepting and a refusing test.

use wb_base::{Value, canonical, parse};
use wb_package::codes::CODES;
use wb_package::{MANIFEST_PATH, Manifest, PackageDiagnostic, check_manifest};

const H: &str = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

fn files_json(paths: &[&str]) -> String {
    let body: Vec<String> = paths.iter().map(|p| format!("\"{p}\":\"{H}\"")).collect();
    format!("{{{}}}", body.join(","))
}

/// A manifest with every field the checker reads, as a value to edit.
fn good() -> Value {
    parse(&format!(
        r#"{{"name":"tiles","version":"0.4.0","description":"A grid.",
        "modules":["tiles.bench","lib/noise.bench"],"examples":["examples/one.bench"],
        "refusals":[{{"module":"refusals/r1.bench","code":"L004"}}],
        "files":{}}}"#,
        files_json(&[
            "tiles.bench",
            "lib/noise.bench",
            "examples/one.bench",
            "refusals/r1.bench",
            "data/a.json"
        ])
    ))
    .unwrap()
}

/// `good()` with one key set (or removed when `json` is None), as manifest text.
fn with(key: &str, json: Option<&str>) -> String {
    let Value::Object(mut m) = good() else { unreachable!() };
    match json {
        Some(j) => {
            m.insert(key.to_string(), parse(j).unwrap());
        }
        None => {
            m.remove(key);
        }
    }
    canonical(&Value::Object(m))
}

fn run(text: &str) -> Result<Manifest, Vec<PackageDiagnostic>> {
    check_manifest(text)
}

fn codes(text: &str) -> Vec<&'static str> {
    match run(text) {
        Ok(_) => vec![],
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

fn refused(text: &str, code: &str, mentions: &str) {
    let d = run(text).err().unwrap_or_else(|| panic!("accepted: {text}"));
    assert!(
        d.iter().any(|d| d.code == code && d.message.contains(mentions)),
        "want {code} mentioning {mentions:?}, got {d:?}"
    );
}

#[test]
fn a_complete_manifest_passes_and_comes_back_typed() {
    let m = run(&canonical(&good())).unwrap();
    assert_eq!(m.name, "tiles");
    assert_eq!(m.version, "0.4.0");
    assert_eq!(m.description.as_deref(), Some("A grid."));
    assert_eq!(m.modules, ["tiles.bench", "lib/noise.bench"]);
    assert_eq!(m.examples, ["examples/one.bench"]);
    assert_eq!(
        (m.refusals[0].module.as_str(), m.refusals[0].code.as_str()),
        ("refusals/r1.bench", "L004")
    );
    assert_eq!(m.files.len(), 5);
    assert_eq!(m.files.get("data/a.json").map(String::as_str), Some(H));
    assert_eq!(m.license, None);
    assert!(m.origin.is_empty());
}

#[test]
fn the_smallest_manifest_passes() {
    let t = format!(
        r#"{{"name":"a","version":"1.0.0","modules":["a.bench"],"files":{}}}"#,
        files_json(&["a.bench"])
    );
    assert!(run(&t).is_ok());
}

#[test]
fn a_leading_byte_order_mark_is_ignored() {
    assert!(run(&format!("\u{feff}{}", canonical(&good()))).is_ok());
}

#[test]
fn text_that_is_not_a_json_object_is_k001() {
    for t in ["", "{", "[]", "null", "3", "\"x\""] {
        let d = run(t).err().unwrap_or_else(|| panic!("accepted {t:?}"));
        assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["K001"], "{t:?}");
        assert_eq!(d[0].file.as_deref(), Some(MANIFEST_PATH));
        assert!(!d[0].fix.is_empty());
    }
}

#[test]
fn a_repeated_key_is_k001() {
    let t = r#"{"name":"a","name":"b"}"#;
    refused(t, "K001", "duplicate");
}

#[test]
fn an_unknown_key_is_k002_naming_it() {
    refused(&with("extra", Some("1")), "K002", "unknown key \"extra\"");
    refused(&with("dependencies", Some("{}")), "K002", "depends on nothing");
    // The keys the manifest takes are not unknown.
    for k in ["description", "license"] {
        assert!(!codes(&with(k, None)).contains(&"K002"));
    }
}

#[test]
fn name_is_lowercase_letters_and_digits_starting_with_a_letter() {
    for n in ["a", "tiles", "a1b2", "fm9"] {
        assert!(run(&with("name", Some(&format!("\"{n}\"")))).is_ok(), "{n}");
    }
    for n in ["", "Tiles", "1a", "a-b", "a_b", "a b", "é"] {
        refused(&with("name", Some(&format!("\"{n}\""))), "K002", "\"name\"");
    }
    refused(&with("name", Some("3")), "K002", "\"name\"");
    refused(&with("name", None), "K002", "\"name\"");
}

/// A package's name is what `use <name>` writes bare, so a reserved word cannot be one: it could be imported neither
/// bare (it does not parse) nor quoted (A090).
#[test]
fn a_reserved_word_is_not_a_package_name() {
    for word in ["record", "type", "core", "fn", "use"] {
        refused(&with("name", Some(&format!("\"{word}\""))), "K002", word);
    }
    // a name that only contains a reserved word is not one
    for name in ["records", "typed", "core2", "fnord", "usage"] {
        assert!(run(&with("name", Some(&format!("\"{name}\"")))).is_ok(), "{name}");
    }
}

#[test]
fn the_built_in_pages_name_is_taken() {
    refused(&with("name", Some("\"page\"")), "K002", "page");
    assert!(run(&with("name", Some("\"pages\""))).is_ok());
}

#[test]
fn version_is_semver() {
    for v in [
        "0.0.0",
        "1.2.3",
        "10.20.30",
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-0.3.7",
        "1.0.0+build.5",
        "1.0.0-rc.1+sha.5114f85",
        "1.0.0-x-y",
    ] {
        assert!(run(&with("version", Some(&format!("\"{v}\"")))).is_ok(), "{v}");
    }
    for v in [
        "",
        "1",
        "1.2",
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "1.2.3.4",
        "v1.2.3",
        "1.2.3-",
        "1.2.3+",
        "1.2.3-a..b",
        "1.2.3-a b",
        "1.2.3+a+b",
        "1.2.x",
        "-1.2.3",
        "1.2.3 ",
    ] {
        refused(&with("version", Some(&format!("\"{v}\""))), "K002", "\"version\"");
    }
    refused(&with("version", Some("1")), "K002", "\"version\"");
    refused(&with("version", None), "K002", "\"version\"");
}

#[test]
fn description_is_a_string_when_present() {
    assert!(run(&with("description", None)).is_ok());
    assert!(run(&with("description", Some("\"\""))).is_ok());
    for v in ["3", "null", "[]", "{}"] {
        refused(&with("description", Some(v)), "K002", "\"description\"");
    }
}

#[test]
fn modules_are_exact_bench_file_paths() {
    let ok = r#"["a.bench","dir/b.bench"]"#;
    let paths = ["a.bench", "dir/b.bench"];
    let t = |modules: &str| {
        let Value::Object(mut m) = good() else { unreachable!() };
        m.insert("modules".to_string(), parse(modules).unwrap());
        m.insert(
            "files".to_string(),
            parse(&files_json(&[
                "a.bench",
                "dir/b.bench",
                "refusals/r1.bench",
                "examples/one.bench",
            ]))
            .unwrap(),
        );
        m.remove("examples");
        m.remove("refusals");
        canonical(&Value::Object(m))
    };
    assert!(run(&t(ok)).is_ok());
    assert_eq!(paths.len(), 2);
    refused(&t(r#"["lib/*.bench"]"#), "K002", "glob");
    refused(&t(r#"["a?.bench"]"#), "K002", "glob");
    refused(&t(r#"["/a.bench"]"#), "K002", "normalized relative path");
    refused(&t(r#"["../a.bench"]"#), "K002", "normalized relative path");
    refused(&t(r#"["a\\b.bench"]"#), "K002", "normalized relative path");
    refused(&t(r#"["a.js"]"#), "K002", ".bench");
    refused(&t(r#"["a.BENCH"]"#), "K002", ".bench");
    refused(&t(r#"[3]"#), "K002", "path string");
    refused(&t(r#""a.bench""#), "K002", "array of file paths");
}

#[test]
fn modules_are_required_and_not_empty() {
    refused(&with("modules", None), "K002", "\"modules\"");
    refused(&with("modules", Some("[]")), "K002", "\"modules\"");
}

#[test]
fn examples_are_bench_file_paths() {
    assert!(run(&with("examples", None)).is_ok());
    assert!(run(&with("examples", Some("[]"))).is_ok());
    refused(&with("examples", Some(r#"["x.js"]"#)), "K002", ".bench");
    refused(&with("examples", Some(r#""examples/one.bench""#)), "K002", "array");
}

#[test]
fn targets_are_profile_names_the_kit_checks_later() {
    assert!(run(&with("targets", None)).unwrap().targets.is_empty());
    assert!(run(&with("targets", Some("[]"))).is_ok());
    let m = run(&with("targets", Some(r#"["full","gpu"]"#))).unwrap();
    assert_eq!(m.targets, ["full", "gpu"]);
    // the name's own spelling is checked here, whether a profile has it is `wb check`'s
    assert!(run(&with("targets", Some(r#"["esp32-c3"]"#))).is_ok());
    refused(&with("targets", Some(r#""gpu""#)), "K002", "array");
    refused(&with("targets", Some("[1]")), "K002", "targets[0]");
    refused(&with("targets", Some(r#"["GPU"]"#)), "K002", "targets[0]");
    refused(&with("targets", Some(r#"[""]"#)), "K002", "targets[0]");
    refused(&with("targets", Some(r#"["gpu","gpu"]"#)), "K002", "twice");
}

#[test]
fn a_target_the_kit_has_no_profile_of_is_k026_naming_the_known_ones() {
    let d = wb_package::unknown_target("logger", "esp32", &["full", "gpu"]);
    assert_eq!(d.code, "K026");
    assert_eq!(d.severity, wb_base::Severity::Error);
    assert_eq!(d.file.as_deref(), Some(MANIFEST_PATH));
    assert!(
        d.message.contains("logger") && d.message.contains("esp32"),
        "{}",
        d.message
    );
    assert!(d.fix.contains("full, gpu"), "{}", d.fix);
    assert!(CODES.iter().any(|c| c.code == "K026"));
}

#[test]
fn refusals_are_a_module_and_a_code() {
    assert!(run(&with("refusals", None)).is_ok());
    assert!(
        run(&with(
            "refusals",
            Some(r#"[{"module":"refusals/r1.bench","code":"E0042"}]"#)
        ))
        .is_ok(),
        "letters then three or more digits"
    );
    refused(
        &with("refusals", Some(r#"{"module":"x"}"#)),
        "K002",
        "array of { module, code }",
    );
    refused(&with("refusals", Some("[3]")), "K002", "{ module, code }");
    refused(
        &with(
            "refusals",
            Some(r#"[{"module":"refusals/r1.bench","code":"L004","extra":1}]"#),
        ),
        "K002",
        "unknown key \"extra\"",
    );
    refused(
        &with("refusals", Some(r#"[{"module":"refusals/r1.js","code":"L004"}]"#)),
        "K002",
        ".bench",
    );
    // a language's own problem code is its `check` case's name (MODULES.md `[check.code]`): an identifier, lower first
    for code in ["noStop", "tooManySurfaces", "l004", "bad_glass2"] {
        assert!(
            run(&with(
                "refusals",
                Some(&format!(r#"[{{"module":"refusals/r1.bench","code":"{code}"}}]"#)),
            ))
            .is_ok(),
            "{code} is a problem code"
        );
    }
    for code in [
        "L04", "004", "L", "", "L00x4", "L004 ", "no stop", "1abc", "noStop!", "NoStop",
    ] {
        refused(
            &with(
                "refusals",
                Some(&format!(r#"[{{"module":"refusals/r1.bench","code":"{code}"}}]"#)),
            ),
            "K002",
            "diagnostic code",
        );
    }
    refused(
        &with("refusals", Some(r#"[{"module":"refusals/r1.bench"}]"#)),
        "K002",
        "diagnostic code",
    );
}

#[test]
fn a_module_is_not_both_an_example_and_a_refusal() {
    refused(
        &with("refusals", Some(r#"[{"module":"examples/one.bench","code":"L004"}]"#)),
        "K002",
        "also in \"examples\"",
    );
    assert!(
        run(&with(
            "refusals",
            Some(r#"[{"module":"refusals/r1.bench","code":"L004"}]"#)
        ))
        .is_ok()
    );
}

#[test]
fn license_is_an_spdx_expression_when_present() {
    let with_license = |l: &str| {
        let Value::Object(mut m) = good() else { unreachable!() };
        m.insert("license".to_string(), parse(&format!("{l:?}")).unwrap());
        m.insert(
            "files".to_string(),
            parse(&files_json(&[
                "tiles.bench",
                "lib/noise.bench",
                "examples/one.bench",
                "refusals/r1.bench",
                "LICENSE",
            ]))
            .unwrap(),
        );
        canonical(&Value::Object(m))
    };
    for l in [
        "MIT",
        "Apache-2.0",
        "0BSD",
        "GPL-2.0+",
        "LicenseRef-acme",
        "MIT OR Apache-2.0",
        "MIT AND CC-BY-4.0",
        "Apache-2.0 WITH LLVM-exception",
        "(MIT OR Apache-2.0) AND CC0-1.0",
        "((MIT))",
    ] {
        let m = run(&with_license(l)).unwrap_or_else(|d| panic!("{l}: {d:?}"));
        assert_eq!(m.license.as_deref(), Some(l));
    }
    let deep = format!("{}MIT{}", "(".repeat(20000), ")".repeat(20000));
    assert!(run(&with_license(&deep)).is_ok(), "a loop, not a descent");
    for l in [
        "",
        " ",
        "Apache 2.0",
        "MIT/Apache-2.0",
        "MIT, ISC",
        "MIT or Apache-2.0",
        "MIT OR",
        "OR MIT",
        "(MIT",
        "MIT)",
        "()",
        "MIT (ISC)",
        "(MIT) WITH LLVM-exception",
        "MIT WITH",
        "MIT WITH LicenseRef-x",
        "LicenseRef-",
        "LicenseRef-x+",
        "MIT++",
        "MIT +",
        "SEE LICENSE IN LICENSE.md",
        "MIT\nOR ISC",
    ] {
        let d = run(&with_license(l)).err().unwrap_or_else(|| panic!("accepted {l:?}"));
        assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["K002"], "{l:?}");
        assert!(d[0].message.contains("\"license\"") && d[0].fix.contains("SPDX"));
    }
    for v in ["3", "null", r#"["MIT"]"#, "{}"] {
        refused(&with("license", Some(v)), "K002", "\"license\"");
    }
}

#[test]
fn a_declared_license_needs_a_license_text_at_the_root_in_files_k004() {
    let m = |license: &str, paths: &[&str]| {
        let Value::Object(mut m) = good() else { unreachable!() };
        m.insert("license".to_string(), Value::string(license));
        let mut all = vec![
            "tiles.bench",
            "lib/noise.bench",
            "examples/one.bench",
            "refusals/r1.bench",
        ];
        all.extend_from_slice(paths);
        m.insert("files".to_string(), parse(&files_json(&all)).unwrap());
        canonical(&Value::Object(m))
    };
    assert!(run(&m("MIT", &["LICENSE"])).is_ok());
    // any license text at the root carries it
    for paths in [
        &["LICENSE-MIT", "LICENSE-APACHE"][..],
        &["LICENSE.md"],
        &["COPYING"],
        &["license"],
        &["MIT.txt"],
    ] {
        assert!(run(&m("MIT OR Apache-2.0", paths)).is_ok(), "{paths:?}");
    }
    for paths in [
        &[][..],
        &["docs/LICENSE"],
        &["NOTICE"],
        &["COPYRIGHT"],
        &["REUSE.toml"],
        &["LICENSE.pdf"],
        &["license.bench"],
        &["rows.csv"],
    ] {
        let d = run(&m("MIT", paths)).err().unwrap();
        assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["K004"], "{paths:?}");
    }
    // No license declared, no LICENSE needed.
    assert!(run(&canonical(&good())).is_ok());
}

#[test]
fn files_is_a_map_of_normalized_paths_to_sri_hashes() {
    let all = [
        "tiles.bench",
        "lib/noise.bench",
        "examples/one.bench",
        "refusals/r1.bench",
    ];
    assert!(run(&with("files", Some(&files_json(&all)))).is_ok());
    refused(&with("files", None), "K002", "\"files\"");
    for v in ["[]", "3", "\"x\"", "null"] {
        refused(&with("files", Some(v)), "K002", "\"files\"");
    }
    for p in ["/a", "a//b", "../a", "a\\\\b"] {
        let mut v = all.to_vec();
        v.push(p);
        refused(
            &with("files", Some(&files_json(&v))),
            "K002",
            "normalized relative path",
        );
    }
    for p in [".DS_Store", "a/.git/config"] {
        let mut v = all.to_vec();
        v.push(p);
        refused(&with("files", Some(&files_json(&v))), "K002", "dotfile");
    }
    for h in [
        "",
        "sha256-",
        "sha1-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA!=",
    ] {
        let t = with(
            "files",
            Some(&format!(
                r#"{{"tiles.bench":"{h}","lib/noise.bench":"{H}","examples/one.bench":"{H}","refusals/r1.bench":"{H}"}}"#
            )),
        );
        refused(&t, "K002", "sha256-<base64>");
    }
    refused(
        &with(
            "files",
            Some(&format!(
                r#"{{"tiles.bench":3,"lib/noise.bench":"{H}","examples/one.bench":"{H}","refusals/r1.bench":"{H}"}}"#
            )),
        ),
        "K002",
        "sha256-<base64>",
    );
}

#[test]
fn every_name_the_manifest_gives_is_in_files_k004() {
    let d = run(&with(
        "files",
        Some(&files_json(&["tiles.bench", "examples/one.bench", "refusals/r1.bench"])),
    ))
    .err()
    .unwrap();
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["K004"]);
    assert!(d[0].message.contains("lib/noise.bench"));
    for (key, v, missing) in [
        ("examples", r#"["x/missing.bench"]"#, "x/missing.bench"),
        (
            "refusals",
            r#"[{"module":"x/gone.bench","code":"L004"}]"#,
            "x/gone.bench",
        ),
    ] {
        let d = run(&with(key, Some(v))).err().unwrap();
        assert!(
            d.iter().all(|d| d.code == "K004") && d[0].message.contains(missing),
            "{key}: {d:?}"
        );
    }
    // Each is reported once even when named twice, and only when nothing else is wrong.
    let t = with("modules", Some(r#"["tiles.bench","tiles.bench"]"#));
    assert_eq!(codes(&t), Vec::<&str>::new());
    let t = with("name", Some("\"Bad\""));
    assert!(codes(&with("files", Some("{}"))).iter().all(|c| *c == "K004"));
    assert_eq!(codes(&t), ["K002"], "a shape error hides the missing-file check");
}

#[test]
fn origin_is_a_non_empty_list_of_full_entries() {
    let entry = |extra: &str| {
        format!(
            r#"[{{"source":"a folder","name":"fm","version":"1.0.0","license":"MIT","files":{{"fm.bench":"{H}"}}{extra}}}]"#
        )
    };
    let m = run(&with("origin", Some(&entry("")))).unwrap();
    assert_eq!(m.origin.len(), 1);
    assert_eq!(m.origin[0].license.as_deref(), Some("MIT"));
    assert_eq!(m.origin[0].files.len(), 1);
    let null_license = entry("").replace("\"license\":\"MIT\"", "\"license\":null");
    assert_eq!(
        run(&with("origin", Some(&null_license))).unwrap().origin[0].license,
        None
    );
    refused(&with("origin", Some("[]")), "K002", "\"origin\"");
    refused(&with("origin", Some("{}")), "K002", "\"origin\"");
    refused(&with("origin", Some("3")), "K002", "\"origin\"");
    refused(&with("origin", Some("[3]")), "K002", "origin[0]");
    refused(
        &with("origin", Some(&entry(r#","extra":1"#))),
        "K002",
        "unknown key \"extra\"",
    );
    for (from, to, mentions) in [
        ("\"source\":\"a folder\"", "\"source\":\"\"", "source"),
        ("\"source\":\"a folder\"", "\"source\":\"a\\nb\"", "source"),
        ("\"name\":\"fm\"", "\"name\":\"Fm\"", "name"),
        ("\"version\":\"1.0.0\"", "\"version\":\"1\"", "version"),
        ("\"license\":\"MIT\"", "\"license\":\"not a license\"", "license"),
        ("\"license\":\"MIT\"", "\"license\":3", "license"),
        (&format!("\"fm.bench\":\"{H}\""), "\"fm.bench\":\"nope\"", "hash"),
        (
            &format!("\"fm.bench\":\"{H}\""),
            &format!("\".hidden\":\"{H}\""),
            "path of a package's file",
        ),
    ] {
        refused(&with("origin", Some(&entry("").replace(from, to))), "K002", mentions);
    }
    refused(
        &with(
            "origin",
            Some(&entry("").replace(&format!("{{\"fm.bench\":\"{H}\"}}"), "[]")),
        ),
        "K002",
        "files",
    );
}

#[test]
fn every_diagnostic_has_a_message_a_fix_and_a_registered_code() {
    let Value::Object(mut m) = good() else { unreachable!() };
    m.insert("name".into(), Value::string("Bad"));
    m.insert("dependencies".into(), Value::Array(vec![]));
    let d = run(&canonical(&Value::Object(m))).err().unwrap();
    assert!(d.len() >= 2);
    for d in d {
        assert!(!d.message.is_empty() && !d.fix.is_empty());
        assert_eq!(d.file.as_deref(), Some(MANIFEST_PATH));
        assert!(CODES.iter().any(|c| c.code == d.code), "{} is not registered", d.code);
    }
}

#[test]
fn the_registered_codes_are_distinct_and_well_formed() {
    let mut seen = std::collections::HashSet::new();
    for c in CODES {
        assert!(seen.insert(c.code), "{} twice", c.code);
        assert!(
            c.code.len() == 4 && c.code.starts_with('K') && c.code[1..].bytes().all(|b| b.is_ascii_digit()),
            "{}",
            c.code
        );
        assert!(!c.title.is_empty());
    }
    for code in ["K001", "K002", "K004", "K005", "K006", "K007", "K010"] {
        assert!(seen.contains(code), "{code}");
    }
}

/// A manifest declaring MIT whose only other listed file is `path`.
fn licensed_by(path: &str) -> String {
    format!(
        "{{\"name\": \"x\", \"version\": \"1.0.0\", \"license\": \"MIT\", \"modules\": [\"x.bench\"], \"files\": {{\"x.bench\": \"{h}\", \"{path}\": \"{h}\"}}}}",
        h = wb_package::hash_bytes(b"x")
    )
}

#[test]
fn a_text_in_the_root_licenses_folder_carries_a_declared_license() {
    for p in [
        "LICENSES/MIT.txt",
        "LICENSES/CC-BY-SA-3.0.txt",
        "LICENSES/LicenseRef-ours.txt",
        "licenses/Apache-2.0",
        "LICENSES/EUPL-1.2.md",
    ] {
        assert!(wb_package::is_license_text(p), "{p}");
        assert!(wb_package::check_manifest(&licensed_by(p)).is_ok(), "{p}");
    }
}

#[test]
fn a_licenses_folder_with_no_license_text_is_still_refused() {
    for p in [
        "LICENSES/MIT.pdf",
        "LICENSES/plate.png",
        "LICENSES/index.bench",
        "LICENSES/ids.json",
        "LICENSES/README.md",
        "LICENSES/NOTICE",
        "LICENSES/REUSE.toml",
        "LICENSES/old/MIT.txt",
        "vendor/LICENSES/MIT.txt",
        "docs/MIT.txt",
    ] {
        assert!(!wb_package::is_license_text(p), "{p}");
        let found = wb_package::check_manifest(&licensed_by(p)).expect_err(p);
        assert_eq!(found[0].code, "K004", "{p}");
        assert!(found[0].message.contains("LICENSES/"), "{}", found[0].message);
        assert!(found[0].fix.contains("LICENSES/"), "{}", found[0].fix);
    }
}
