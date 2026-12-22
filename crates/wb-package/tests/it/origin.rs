//! A package's `origin`: what "modified" is derived from, arrival and "mine".

use crate::common::*;
use wb_base::json::{Value, parse};
use wb_package::{
    Field, MANIFEST_PATH, check_manifest, check_package, file_hashes, folder_source, is_local_path, origin_changes,
    record_arrival, remove_last_origin,
};

fn manifest(f: &wb_package::Files) -> wb_package::Manifest {
    check_manifest(std::str::from_utf8(f.get(MANIFEST_PATH).expect("manifest")).expect("text")).expect("valid")
}

fn arrived(f: &wb_package::Files, source: &str) -> wb_package::Files {
    let a = record_arrival(f, source);
    a.files.unwrap_or_else(|| panic!("refused: {:?}", a.errors))
}

#[test]
fn a_package_with_no_origin_has_no_changes_to_speak_of() {
    let f = package(None, &[]);
    assert_eq!(origin_changes(&manifest(&f), &file_hashes(&f)), None);
}

#[test]
fn arrival_keeps_every_file_and_manifest_field_and_appends_one_entry() {
    let from = package(Some("MIT"), &[("LICENSE", "the terms\n")]);
    let to = arrived(&from, "theirs");
    for (p, b) in from.iter().filter(|(p, _)| p.as_str() != MANIFEST_PATH) {
        assert_eq!(to.get(p), Some(b), "{p}");
    }
    let before = manifest_of(&from);
    let mut after = manifest_of(&to);
    assert!(after.contains_key("origin"));
    after.remove("origin");
    assert_eq!(after, before);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "keys keep their order"
    );
    let m = manifest(&to);
    assert_eq!(m.origin.len(), 1);
    let e = &m.origin[0];
    assert_eq!(
        (e.source.as_str(), e.name.as_str(), e.version.as_str()),
        ("theirs", "x", "0.1.0")
    );
    assert_eq!(e.license.as_deref(), Some("MIT"));
    assert_eq!(e.files, m.files);
    assert_eq!(check_package(&to).diagnostics, vec![]);
    assert!(!origin_changes(&m, &file_hashes(&to)).expect("an origin").modified());
}

#[test]
fn arrival_appends_nothing_when_the_package_matches_its_last_entry() {
    let once = arrived(&package(None, &[]), "first");
    let a = record_arrival(&once, "elsewhere");
    assert_eq!(a.appended, None);
    assert_eq!(a.files.expect("files").get(MANIFEST_PATH), once.get(MANIFEST_PATH));
}

#[test]
fn a_modified_package_that_arrives_again_gets_a_second_entry() {
    let mut once = arrived(&package(None, &[]), "first");
    put(&mut once, "data/noise.txt", "more\n");
    rehash(&mut once);
    let twice = arrived(&once, "second");
    let m = manifest(&twice);
    assert_eq!(
        m.origin.iter().map(|e| e.source.as_str()).collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert_eq!(m.origin[1].files, m.files);
}

#[test]
fn modified_is_derived_and_reverting_unmakes_it() {
    let mut f = arrived(&package(None, &[]), "theirs");
    put(&mut f, "data/noise.txt", "more\n");
    // seen whether or not it was rehashed
    let c = origin_changes(&manifest(&f), &file_hashes(&f)).expect("an origin");
    assert!(c.modified());
    assert_eq!(c.changed, ["data/noise.txt"]);
    assert!(c.fields.is_empty() && c.added.is_empty() && c.removed.is_empty());
    put(&mut f, "data/noise.txt", "noise\n");
    rehash(&mut f);
    assert!(
        !origin_changes(&manifest(&f), &file_hashes(&f))
            .expect("an origin")
            .modified()
    );
}

#[test]
fn modified_looks_at_name_version_license_and_files_and_no_other_field() {
    let base = arrived(&package(None, &[]), "theirs");
    let of = |key: &str, value: Value| {
        let mut f = base.clone();
        set(&mut f, key, value);
        origin_changes(&manifest_read(&f), &file_hashes(&f)).expect("an origin")
    };
    assert_eq!(of("name", Value::string("y")).fields, [Field::Name]);
    assert_eq!(of("version", Value::string("9.0.0")).fields, [Field::Version]);
    assert_eq!(of("description", Value::string("other")).fields, []);
    assert!(!of("description", Value::string("other")).modified());
    let mut f = base.clone();
    put(&mut f, "new.txt", "n");
    f.remove("data/noise.txt");
    rehash(&mut f);
    let c = origin_changes(&manifest_read(&f), &file_hashes(&f)).expect("an origin");
    assert_eq!(
        (c.added, c.removed),
        (vec!["new.txt".to_string()], vec!["data/noise.txt".to_string()])
    );
}

fn manifest_read(f: &wb_package::Files) -> wb_package::Manifest {
    let text = std::str::from_utf8(f.get(MANIFEST_PATH).expect("manifest")).expect("text");
    wb_package::manifest_from(text, wb_package::PackageSource::Authored)
        .expect("readable")
        .0
}

#[test]
fn arrival_refuses_a_package_whose_manifest_does_not_describe_its_files() {
    let good = package(None, &[]);
    let mut stale = good.clone();
    put(&mut stale, "data/noise.txt", "changed\n");
    let mut extra = good.clone();
    put(&mut extra, "extra.txt", "extra");
    let mut gone = good.clone();
    gone.remove("data/noise.txt");
    let mut none = wb_package::Files::new();
    put(&mut none, "x.bench", MODULE);
    let mut unknown = good.clone();
    set(&mut unknown, "colour", Value::Null);
    for (code, bad) in [
        ("K006", stale),
        ("K005", extra),
        ("K004", gone),
        ("K001", none),
        ("K002", unknown),
    ] {
        let a = record_arrival(&bad, "theirs");
        assert!(a.files.is_none(), "{code}");
        assert_eq!(a.appended, None);
        assert!(
            a.errors.iter().any(|d| d.code == code && !d.fix.is_empty()),
            "{code}: {:?}",
            a.errors
        );
    }
}

#[test]
fn arrival_takes_a_package_with_a_module_that_is_not_text_and_warns() {
    let mut f = package(None, &[]);
    f.insert("x.bench".to_string(), vec![0xff, 0x00]);
    rehash(&mut f);
    let a = record_arrival(&f, "theirs");
    assert!(a.files.is_some(), "{:?}", a.errors);
    assert_eq!(a.warnings.iter().map(|d| d.code).collect::<Vec<_>>(), ["K007"]);
}

#[test]
fn arrival_leaves_dotfiles_behind_and_refuses_a_source_that_is_no_line() {
    let mut f = package(None, &[]);
    put(&mut f, ".env", "secret");
    assert!(arrived(&f, "theirs").get(".env").is_none());
    for source in ["", "  ", "a\nb"] {
        assert!(record_arrival(&f, source).files.is_none(), "{source:?}");
    }
}

#[test]
fn removing_the_last_entry_keeps_the_earlier_ones_and_every_other_field() {
    let mut once = arrived(&package(None, &[]), "first");
    put(&mut once, "data/noise.txt", "more\n");
    rehash(&mut once);
    let twice = arrived(&once, "second");
    let text = String::from_utf8(twice.get(MANIFEST_PATH).expect("m").clone()).expect("text");
    let r = remove_last_origin(&text).expect("readable");
    assert_eq!(r.removed.expect("removed").source, "second");
    assert_eq!(r.remaining, 1);
    let one = r.text.expect("text");
    assert_eq!(check_manifest(&one).expect("valid").origin.len(), 1);
    let last = remove_last_origin(&one).expect("readable");
    assert_eq!(last.remaining, 0);
    let none = last.text.expect("text");
    assert!(!none.contains("\"origin\""), "an empty list is no list");
    check_manifest(&none).expect("valid");
    let again = remove_last_origin(&none).expect("readable");
    assert_eq!((again.text, again.removed), (None, None));
    assert_eq!(remove_last_origin("{").expect_err("bad")[0].code, "K001");
    assert!(matches!(parse(&none), Ok(Value::Object(_))));
}

#[test]
fn a_manifests_byte_order_mark_survives_a_rewrite() {
    let mut f = package(None, &[]);
    let text = format!("\u{feff}{}", String::from_utf8_lossy(f.get(MANIFEST_PATH).expect("m")));
    put(&mut f, MANIFEST_PATH, &text);
    let to = arrived(&f, "theirs");
    let written = String::from_utf8(to.get(MANIFEST_PATH).expect("m").clone()).expect("text");
    assert!(written.starts_with('\u{feff}'));
    let r = remove_last_origin(&written).expect("readable");
    assert!(r.text.expect("text").starts_with('\u{feff}'));
}

#[test]
fn the_default_source_is_a_folders_own_name_never_a_path_or_a_user_name() {
    let home = Some("/Users/someone");
    assert_eq!(folder_source("/Users/someone/work/grotesk/", home), "grotesk");
    for folder in [
        "/Users/someone",
        "/users/SomeOne/",
        "/",
        "/Users/someone/two\nlines",
        "/Users/someone/ ",
        "/Users/other",
        "/home/other",
        "/srv/someone",
        "/tmp/someone-geo",
        "C:\\Users\\other",
    ] {
        assert_eq!(folder_source(folder, home), "a local folder", "{folder}");
    }
}

#[test]
fn a_source_that_is_a_path_of_this_machine_is_told_from_one_that_is_not() {
    let home = Some("/Users/someone");
    for s in [
        "/Users/someone/x",
        "/opt/x",
        "~/x",
        "./x",
        "../x",
        "..",
        "file:///x",
        "C:\\x",
        "\\\\host\\x",
        "copied from /users/SOMEONE/x",
        "from /Volumes/Alice Backup/code/geo",
        "copied (/opt/theirs/geo)",
        "a zip [~/Downloads/geo.zip]",
        "from ~alice/geo",
        "the copy at C:\\code\\geo",
        "see file:///srv/geo",
        "from \"/srv/geo\"",
        "my ../geo folder",
    ] {
        assert!(is_local_path(s, home), "{s}");
    }
    for s in [
        "https://github.com/someone/geo",
        "a friend",
        "github.com/a/b",
        "v1.2: the archive",
        "https://example.org/a/b.tar.gz",
        "the mirror (https://example.org/a/b)",
        "Alice and/or Bob",
        "MIT/Apache-2.0",
        "MIT / Apache-2.0",
        "circa ~ 2019, about ~5 files",
        "the profile:fast build",
        "one file: the archive",
        "v2 ... and more",
    ] {
        assert!(!is_local_path(s, home), "{s}");
    }
}
