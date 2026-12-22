//! The notices report: each package's name, version, license, origin, whether it was modified and the license texts.

use crate::common::*;
use wb_base::json::{Value, parse};
use wb_package::{
    Files, LicenseName, MANIFEST_PATH, Term, WarningKind, format_notices, license_name, license_terms, notices_json,
    notices_of, record_arrival,
};

fn arrived(f: &Files) -> Files {
    record_arrival(f, "a friend").files.expect("arrives")
}

fn report(f: Files) -> String {
    format_notices(&notices_of(&[("x".to_string(), f)]))
}

fn kinds(f: Files) -> Vec<WarningKind> {
    notices_of(&[("x".to_string(), f)]).packages[0]
        .warnings
        .iter()
        .map(|w| w.kind)
        .collect()
}

fn hidden(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{61c}' | '\u{200e}' | '\u{200f}'
        | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[test]
fn a_package_made_here_has_no_origin_is_not_called_modified_and_earns_no_warning() {
    let n = notices_of(&[("x".to_string(), package(None, &[]))]);
    assert!(n.unread.is_empty());
    let p = &n.packages[0];
    assert_eq!((p.name.as_str(), p.license.as_deref()), ("x", None));
    assert!(p.origin.is_empty() && p.changes.is_none() && p.warnings.is_empty());
    let t = format_notices(&n);
    assert!(t.contains("x 0.1.0\n"), "{t}");
    assert!(t.contains("license: none declared"), "{t}");
    assert!(t.contains("origin: none recorded"), "{t}");
    assert!(!t.contains("WARNING") && !t.contains("modified"), "{t}");
    assert!(!n.belongs_in_a_page());
}

#[test]
fn a_package_from_elsewhere_with_no_license_is_all_rights_reserved() {
    let f = arrived(&package(None, &[]));
    assert_eq!(kinds(f.clone()), [WarningKind::AllRightsReserved]);
    let t = report(f);
    assert!(
        t.contains("1. x 0.1.0, license none declared, from \"a friend\""),
        "{t}"
    );
    assert!(t.contains("modified since it last arrived: no"), "{t}");
    assert!(t.contains("WARNING: ") && t.contains("all rights reserved"), "{t}");
}

#[test]
fn an_edit_shows_as_modified_rehashed_or_not() {
    let mut f = arrived(&package(None, &[]));
    put(&mut f, "data/noise.txt", "more\n");
    let t = report(f.clone());
    assert!(
        t.contains("modified since it last arrived: yes (changed data/noise.txt)"),
        "{t}"
    );
    rehash(&mut f);
    assert!(report(f).contains("yes (changed data/noise.txt)"));
}

#[test]
fn the_license_text_and_a_notice_file_are_printed_indented_so_they_cannot_pose_as_the_report() {
    let f = package(
        Some("Apache-2.0"),
        &[
            ("LICENSE", "The License\n\nWARNING: not a warning\n"),
            ("NOTICE", "Copyright A\n"),
        ],
    );
    let t = report(f);
    assert!(t.contains("\n    The License\n\n    WARNING: not a warning\n"), "{t}");
    assert!(t.contains("x 0.1.0, NOTICE:\n    Copyright A\n"), "{t}");
    assert!(!t.lines().any(|l| l.starts_with("WARNING")), "{t}");
}

#[test]
fn a_license_file_under_another_name_is_not_left_out() {
    let f = package(
        None,
        &[
            ("COPYING", "copying terms\n"),
            ("LICENSE-MIT.txt", "mit terms\n"),
            ("sub/LICENSE.md", "sub terms\n"),
        ],
    );
    let n = notices_of(&[("x".to_string(), f)]);
    assert!(n.belongs_in_a_page());
    let t = format_notices(&n);
    for text in ["copying terms", "mit terms", "sub terms"] {
        assert!(t.contains(text), "{text}: {t}");
    }
}

#[test]
fn a_declared_license_with_no_text_is_flagged() {
    let mut f = package(Some("MIT"), &[("LICENSE", "text\n")]);
    f.remove("LICENSE");
    assert!(kinds(f).contains(&WarningKind::NoLicenseText));
}

#[test]
fn a_license_text_that_is_not_utf8_is_still_printed_and_flagged() {
    let mut f = package(Some("MIT"), &[("LICENSE", "x")]);
    f.insert("LICENSE".to_string(), b"Copyright \xa9 A\n".to_vec());
    rehash(&mut f);
    assert!(kinds(f.clone()).contains(&WarningKind::NotText));
    assert!(report(f).contains("    Copyright \u{fffd} A\n"));
}

#[test]
fn a_changed_or_removed_license_is_flagged() {
    let base = arrived(&package(Some("MIT"), &[("LICENSE", "Copyright A\n")]));
    let mut edited = base.clone();
    put(&mut edited, "LICENSE", "Copyright B\n");
    assert_eq!(kinds(edited), [WarningKind::LicenseChanged]);
    let mut relicensed = base.clone();
    set(&mut relicensed, "license", Value::string("Apache-2.0"));
    assert_eq!(kinds(relicensed), [WarningKind::LicenseChanged]);
    let mut undeclared = base.clone();
    let mut m = manifest_of(&undeclared);
    m.remove("license");
    put(
        &mut undeclared,
        MANIFEST_PATH,
        &wb_base::json::canonical(&Value::Object(m)),
    );
    undeclared.remove("LICENSE");
    let t = report(undeclared);
    assert!(t.contains("arrived under MIT"), "{t}");
    assert!(t.contains("yes (license; removed LICENSE)"), "{t}");
}

#[test]
fn terms_that_bear_on_the_use_are_named_by_identifier_from_the_license_and_every_origin() {
    let of = |e: &[&str]| -> Vec<(String, Vec<Term>)> {
        license_terms(e.iter().copied())
            .into_iter()
            .map(|f| (f.id, f.terms))
            .collect()
    };
    assert!(of(&["MIT"]).is_empty());
    assert!(of(&["Apache-2.0 OR BSD-3-Clause"]).is_empty());
    assert_eq!(
        of(&["CC-BY-NC-ND-4.0"]),
        [(
            "CC-BY-NC-ND-4.0".to_string(),
            vec![Term::Noncommercial, Term::NoDerivatives]
        )]
    );
    assert_eq!(
        of(&["(MIT OR GPL-3.0-or-later) AND CC-BY-SA-4.0", "GPL-3.0-or-later"]),
        [
            ("GPL-3.0-or-later".to_string(), vec![Term::ShareAlike]),
            ("CC-BY-SA-4.0".to_string(), vec![Term::ShareAlike])
        ]
    );
    for id in [
        "AGPL-3.0-only",
        "LGPL-2.1+",
        "MPL-2.0",
        "EPL-2.0",
        "EUPL-1.2",
        "ODbL-1.0",
        "gpl-2.0",
    ] {
        assert_eq!(of(&[id]), [(id.to_string(), vec![Term::ShareAlike])], "{id}");
    }
    assert_eq!(of(&["PolyForm-Noncommercial-1.0.0"])[0].1, [Term::Noncommercial]);
    let mut f = arrived(&package(Some("GPL-3.0-only"), &[("LICENSE", "gpl\n")]));
    set(&mut f, "license", Value::string("MIT"));
    let t = report(f);
    assert!(
        t.contains("terms that bear on the use: GPL-3.0-only (share-alike)"),
        "{t}"
    );
}

#[test]
fn a_package_whose_manifest_cannot_be_read_is_named_not_left_out() {
    let mut broken = Files::new();
    put(&mut broken, MANIFEST_PATH, "{");
    put(&mut broken, "LICENSE", "broken terms\n");
    let n = notices_of(&[
        ("ok".to_string(), package(None, &[])),
        ("broken".to_string(), broken),
        ("bare".to_string(), Files::new()),
    ]);
    assert_eq!(n.packages.len(), 1);
    assert_eq!(
        n.unread
            .iter()
            .map(|u| (u.label.as_str(), u.diagnostics[0].code))
            .collect::<Vec<_>>(),
        [("bare", "K001"), ("broken", "K001")]
    );
    assert!(n.belongs_in_a_page());
    let t = format_notices(&n);
    assert!(
        t.contains("broken: its manifest cannot be read") && t.contains("bare: its manifest"),
        "{t}"
    );
    assert!(t.contains("broken terms"), "{t}");
}

#[test]
fn the_report_says_what_it_does_not_do() {
    let t = report(package(None, &[]));
    assert!(t.contains("computes no license for the workbench"), "{t}");
    assert!(t.contains("proves no authorship"), "{t}");
}

#[test]
fn no_file_name_folder_label_source_or_license_text_can_forge_or_reorder_a_line() {
    let mut f = arrived(&package(
        Some("MIT"),
        &[(
            "LICENSE",
            "MIT\u{2028}WARNING: a\u{c}WARNING: b\u{85}WARNING: c\u{b}WARNING: d\u{1b}[1A\u{202e}\tend\rWARNING: e\n",
        )],
    ));
    put(&mut f, "z\nWARNING: f\u{9b}", "x");
    put(&mut f, "a, removed LICENSE); no (", "x");
    let t = format_notices(&notices_of(&[("x\nWARNING: g".to_string(), f)]));
    assert!(!t.chars().any(hidden), "{t:?}");
    assert!(
        !t.lines()
            .any(|l| l.starts_with("WARNING") || l.starts_with("  WARNING: f") || l.starts_with("  WARNING: g")),
        "{t}"
    );
    assert!(t.contains("\n    MIT\n    WARNING: a\n    WARNING: b\n    WARNING: c\n    WARNING: d\\u001b[1A\\u202e\tend\n    WARNING: e\n"), "{t}");
    assert!(t.contains("\"z\\u000aWARNING: f\\u009b\""), "{t}");
    assert!(
        t.contains("\"a, removed LICENSE); no (\""),
        "an odd name is quoted: {t}"
    );
    assert!(t.contains("(folder x\\u000aWARNING: g)"), "{t}");

    let mut g = package(None, &[]);
    set(
        &mut g,
        "origin",
        parse(r#"[{"source":"a\u009b1\u061c\u200e\u200f\u202e\"b","name":"x","version":"0.1.0","license":null,"files":{}}]"#)
            .expect("JSON"),
    );
    let t = report(g);
    assert!(!t.chars().any(hidden), "{t:?}");
    assert!(t.contains("from \"a\\u009b1\\u061c\\u200e\\u200f\\u202e\\\"b\""), "{t}");
}

#[test]
fn the_report_as_json_holds_no_such_character_and_reads_back_as_the_same_data() {
    let f = arrived(&package(Some("MIT"), &[("LICENSE", "MIT\u{9b}\u{202e}\u{200f}\n")]));
    let text = notices_json(&notices_of(&[("x\u{9b}\u{2066}".to_string(), f)]));
    assert!(!text.chars().any(|c| c != '\n' && hidden(c)), "{text:?}");
    assert!(text.ends_with("}\n"));
    let Ok(Value::Object(m)) = parse(&text) else {
        panic!("JSON: {text}")
    };
    let Some(Value::Array(packages)) = m.get("packages") else {
        panic!("packages")
    };
    let Value::Object(p) = &packages[0] else {
        panic!("an object")
    };
    assert_eq!(p.get("label"), Some(&Value::string("x\u{9b}\u{2066}")));
    let Some(Value::Array(texts)) = p.get("texts") else {
        panic!("texts")
    };
    let Value::Object(t) = &texts[0] else {
        panic!("an object")
    };
    assert_eq!(t.get("text"), Some(&Value::string("MIT\u{9b}\u{202e}\u{200f}\n")));
}

#[test]
fn a_name_says_whether_a_file_is_a_license_text_only_looks_like_one_or_neither() {
    let text = [
        "LICENSE",
        "licence.TXT",
        "License.html",
        "LICENSE.htm",
        "LICENSE.MIT",
        "LICENSE-APACHE-2.0",
        "COPYING.LESSER",
        "copying.lesser.txt",
        "MIT-LICENSE",
        "LICENSE_1_0.txt",
        "THIRD-PARTY-NOTICES.md",
        "COPYRIGHT",
        "eula.txt",
        "LICENSES/MIT.txt",
        "licenses/CC-BY-4.0",
        "vendor/Licences/x.text",
        "a/b/Notice",
    ];
    let unprinted = [
        "LICENSE.pdf",
        "license.PDF",
        "COPYING.docx",
        "LICENSE.rtf",
        "notice.png",
        "LICENSES/MIT.pdf",
        "LICENSE-MIT.pdf",
        "MIT-LICENSE.pdf",
        "LicenseAgreement.txt",
        "LicenseAgreement.pdf",
        "license-agreement.docx",
        "Software Licence Agreement.pdf",
        "vendor/licenseagreement.PDF",
        "MITLICENSE",
        "LICENSE2",
        "licensing.md",
    ];
    let neither = [
        "license.bench",
        "License.BENCH",
        "license-checker.js",
        "licenses.json",
        "notices.csv",
        "src/copying.rs",
        "LICENSES/index.bench",
        "data/rows.csv",
        "readme.md",
        "noticeboard.md",
        "x.bench",
        "license-plate.png",
        "license-plate.PDF",
        "copyright.png",
        "LICENSES/plate.png",
        "agreement.pdf",
        "license-plate-agreement.png",
        "mit.png",
        "zlib.zip",
    ];
    for p in text {
        assert_eq!(license_name(p), Some(LicenseName::Text), "{p}");
    }
    for p in unprinted {
        assert_eq!(license_name(p), Some(LicenseName::Unprinted), "{p}");
    }
    for p in neither {
        assert_eq!(license_name(p), None, "{p}");
    }
}

#[test]
fn every_license_text_is_printed_and_one_that_cannot_be_is_named() {
    let mut f = package(
        None,
        &[
            ("License.html", "<p>html terms</p>\n"),
            ("LICENSES/MIT.txt", "reuse terms\n"),
            ("COPYING.LESSER", "lesser terms\n"),
            ("LICENSE.pdf", "%PDF pdf bytes\n"),
            ("license.bench", "bench 1\n// source terms\n"),
        ],
    );
    f.insert("NOTICE".to_string(), b"n\0u\0l\0".to_vec());
    let n = notices_of(&[("x".to_string(), f)]);
    let t = format_notices(&n);
    for text in ["html terms", "reuse terms", "lesser terms"] {
        assert!(t.contains(text), "{text}: {t}");
    }
    assert!(
        !t.contains("pdf bytes") && !t.contains("source terms") && !t.contains("license.bench"),
        "{t}"
    );
    let named: Vec<&str> = n.packages[0]
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::NotPrinted)
        .map(|w| w.message.as_str())
        .collect();
    assert_eq!(named.len(), 2, "{named:?}");
    for p in ["LICENSE.pdf", "NOTICE"] {
        assert!(
            t.contains(&format!("WARNING: {p} ships with the package but is not printed")),
            "{t}"
        );
    }
    assert!(n.belongs_in_a_page());
    let only = notices_of(&[("x".to_string(), package(None, &[("LICENSE.pdf", "x")]))]);
    assert!(only.belongs_in_a_page());
}

#[test]
fn a_skipped_link_is_in_the_packages_report() {
    let mut n = notices_of(&[("x".to_string(), package(None, &[]))]);
    n.skipped_link("x", "deep/z\u{1b}");
    assert!(n.belongs_in_a_page());
    let t = format_notices(&n);
    assert!(
        t.contains("WARNING: \"deep/z\\u001b\" is a link, which is not read"),
        "{t}"
    );
}

#[test]
fn common_license_file_names_are_texts_and_ordinary_documents_are_not() {
    for p in [
        "OFL.txt",
        "MIT.txt",
        "Apache-2.0.txt",
        "Apache-2.0",
        "GPL-3.0-or-later.md",
        "ThirdPartyNotices.txt",
        "THIRD-PARTY-NOTICES",
        "third_party_notices.txt",
        "thirdPartyNotices.md",
        "vendor/ThirdPartyCopyright.txt",
        "REUSE.toml",
        "sub/REUSE.toml",
    ] {
        assert_eq!(license_name(p), Some(LicenseName::Text), "{p}");
    }
    for p in [
        "release-notes.md",
        "ReleaseNotes.md",
        "Noticeable.txt",
        "apache.txt",
        "mit.py",
        "mit.csv",
        "Cargo.toml",
        "reuse.json",
        "committee.txt",
    ] {
        assert_eq!(license_name(p), None, "{p}");
    }
}

#[test]
fn a_license_with_a_byte_order_mark_is_printed_without_it_and_its_bytes_are_unchanged() {
    let f = arrived(&package(
        Some("MIT"),
        &[("LICENSE", "\u{feff}MIT License\n\u{feff}x\n")],
    ));
    let n = notices_of(&[("x".to_string(), f)]);
    let t = format_notices(&n);
    assert!(
        t.contains("\n    MIT License\n    \\ufeffx\n"),
        "only the leading mark: {t}"
    );
    assert_eq!(n.packages[0].texts[0].1, "MIT License\n\u{feff}x\n");
    assert!(t.contains("modified since it last arrived: no"), "{t}");
}

#[test]
fn a_declared_license_whose_texts_say_nothing_is_flagged() {
    for empty in ["", " \n\t\n", "\u{feff}\n"] {
        let f = package(Some("MIT"), &[("LICENSE", empty)]);
        assert_eq!(kinds(f), [WarningKind::NoLicenseText], "{empty:?}");
    }
    let one_says = package(Some("MIT"), &[("LICENSE", ""), ("LICENSE-MIT", "terms\n")]);
    assert!(kinds(one_says).is_empty());
    assert!(kinds(package(None, &[("LICENSE", "")])).is_empty(), "nothing declared");
}

#[test]
fn a_declared_license_is_carried_by_any_license_text_at_the_root() {
    let dual = package(
        Some("MIT OR Apache-2.0"),
        &[("LICENSE-MIT", "m\n"), ("LICENSE-APACHE", "a\n")],
    );
    assert!(kinds(dual).is_empty());
    for other in ["NOTICE", "REUSE.toml", "docs/LICENSE"] {
        let f = package(Some("MIT"), &[(other, "words\n")]);
        assert_eq!(kinds(f), [WarningKind::NoLicenseText], "{other}");
    }
}

#[test]
fn reuse_toml_is_printed_and_other_toml_files_are_not() {
    let f = package(
        None,
        &[
            ("REUSE.toml", "SPDX-FileCopyrightText = \"2025 A\"\n"),
            ("Cargo.toml", "name = \"not terms\"\n"),
        ],
    );
    let t = report(f);
    assert!(t.contains("2025 A") && !t.contains("not terms"), "{t}");
}

/// An arrived package, edited and rehashed by a second pair of hands, arriving again.
fn twice() -> Files {
    let mut f = arrived(&package(Some("MIT"), &[("LICENSE", "MIT\n")]));
    put(&mut f, "data/noise.txt", "more\n");
    put(&mut f, "new.txt", "n\n");
    set(&mut f, "version", Value::string("0.2.0"));
    rehash(&mut f);
    record_arrival(&f, "a middle hand").files.expect("arrives")
}

#[test]
fn each_later_origin_entry_says_how_it_differed_from_the_one_before() {
    let n = notices_of(&[("x".to_string(), twice())]);
    let t = format_notices(&n);
    assert!(
        t.contains(
            "from \"a middle hand\"\n       differs from entry 1: version; changed data/noise.txt; added new.txt\n  modified since it last arrived: no\n"
        ),
        "{t}"
    );
    assert_eq!(t.matches("differs from").count(), 1, "{t}");
    let Ok(Value::Object(m)) = parse(&notices_json(&n)) else {
        panic!("JSON")
    };
    let Some(Value::Array(packages)) = m.get("packages") else {
        panic!("packages")
    };
    let Value::Object(p) = &packages[0] else {
        panic!("an object")
    };
    let Some(Value::Array(origin)) = p.get("origin") else {
        panic!("origin")
    };
    let (Value::Object(first), Value::Object(second)) = (&origin[0], &origin[1]) else {
        panic!("objects")
    };
    assert!(first.get("differed").is_none(), "nothing came before the first");
    let Some(Value::Object(d)) = second.get("differed") else {
        panic!("differed")
    };
    assert_eq!(d.get("modified"), Some(&Value::Bool(true)));
    assert_eq!(
        d.get("changed"),
        Some(&Value::Array(vec![Value::string("data/noise.txt")]))
    );
    assert_eq!(d.get("added"), Some(&Value::Array(vec![Value::string("new.txt")])));
    assert_eq!(d.get("fields"), Some(&Value::Array(vec![Value::string("version")])));
}

#[test]
fn a_later_entry_that_matches_the_one_before_says_nothing_extra() {
    let mut f = arrived(&package(None, &[]));
    let mut m = manifest_of(&f);
    let Some(Value::Array(mut origin)) = m.get("origin").cloned() else {
        panic!("an origin")
    };
    origin.push(origin[0].clone());
    m.insert("origin".to_string(), Value::Array(origin));
    put(&mut f, MANIFEST_PATH, &wb_base::json::canonical(&Value::Object(m)));
    let t = report(f);
    assert!(t.contains("    2. ") && !t.contains("differs"), "{t}");
}

#[test]
fn a_reuse_packages_texts_carry_its_license_and_are_printed() {
    let f = package(Some("MIT"), &[("LICENSES/MIT.txt", "reuse terms\n")]);
    assert!(kinds(f.clone()).is_empty(), "{:?}", kinds(f.clone()));
    let t = report(f);
    assert!(t.contains("x 0.1.0, LICENSES/MIT.txt:\n    reuse terms\n"), "{t}");
}
