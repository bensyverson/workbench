//! `wb package add` and `wb package mine`: a package arrives from elsewhere with its origin recorded.

use crate::pkg::*;
use std::fs::Permissions;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

fn manifest(dir: &Path) -> String {
    read(&dir.join("wb-package.json"))
}

/// A licensed package to copy, at `<root>/src/sales`.
fn source(d: &Path) -> std::path::PathBuf {
    let from = d.join("src/sales");
    package(
        &from,
        "sales",
        Some("MIT"),
        &[("LICENSE", "MIT License\n\nCopyright A\n"), ("NOTICE", "Notice A\n")],
    );
    from
}

#[test]
fn add_copies_the_files_unchanged_and_appends_an_origin_entry_named_for_the_folder() {
    let d = root("add");
    let from = source(&d);
    put(&from.join(".env"), "secret");
    let to = d.join("app/packages/sales");
    let o = wb(&["package", "add", &s(&from), &s(&to)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let mut want = listing(&from);
    want.retain(|p| !p.starts_with('.'));
    assert_eq!(listing(&to), want);
    for p in want.iter().filter(|p| *p != "wb-package.json") {
        assert_eq!(
            std::fs::read(to.join(p)).unwrap(),
            std::fs::read(from.join(p)).unwrap(),
            "{p}"
        );
    }
    let m = manifest(&to);
    assert!(m.contains("\"source\": \"sales\""), "{m}");
    assert!(!m.contains(&s(&d)), "no path of this machine: {m}");
    assert!(out(&o).contains("copied sales 1.0.0"), "{}", out(&o));
    assert!(
        out(&o).contains("sales 1.0.0, license MIT, from \"sales\""),
        "{}",
        out(&o)
    );
    assert!(out(&o).contains("wb package notices"), "{}", out(&o));
    // the program that uses it checks clean, with no stale hash
    let f = program(&d.join("app"), &["sales"]);
    let c = wb(&["bench", "check", "--deny-warnings", &f]);
    assert_eq!(code(&c), 0, "{}", all(&c));
}

#[test]
fn add_again_appends_nothing_and_copies_the_manifest_byte_for_byte() {
    let d = root("twice");
    let from = source(&d);
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&d.join("one/sales"))])), 0);
    let o = wb(&[
        "package",
        "add",
        &s(&d.join("one/sales")),
        &s(&d.join("two/sales")),
        "--source",
        "elsewhere",
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(manifest(&d.join("two/sales")), manifest(&d.join("one/sales")));
    assert!(out(&o).contains("already matches its last origin entry"), "{}", out(&o));
    assert!(out(&o).contains("--source was not recorded"), "{}", out(&o));
}

#[test]
fn a_source_is_recorded_as_given_and_its_hidden_characters_are_spelled_out_when_printed() {
    let d = root("sourced");
    let from = source(&d);
    let to = d.join("sales");
    let o = wb(&[
        "package",
        "add",
        &s(&from),
        &s(&to),
        "--source",
        "theirs\u{9b}2J\u{202e}gpj",
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!out(&o).chars().any(hidden), "{:?}", out(&o));
    assert!(out(&o).contains("theirs\\u009b2J\\u202egpj"), "{}", out(&o));
    assert!(manifest(&to).contains("theirs\u{9b}2J\u{202e}gpj"));
}

#[test]
fn a_source_that_is_a_path_of_this_machine_is_a_usage_error_and_nothing_is_written() {
    let d = root("local-source");
    let from = source(&d);
    let to = d.join("to");
    let home = std::env::var("HOME").expect("HOME");
    for bad in [
        s(&from),
        "~/x".into(),
        "./x".into(),
        format!("from {home}/x"),
        " ".into(),
        "a\nb".into(),
    ] {
        let o = wb(&["package", "add", &s(&from), &s(&to), "--source", &bad]);
        assert_eq!(code(&o), 2, "{bad}: {}", all(&o));
        assert!(!to.exists(), "{bad}");
    }
}

#[test]
fn add_writes_over_nothing_exit_3() {
    let d = root("taken");
    let from = source(&d);
    put(&d.join("full/.keep"), "mine");
    put(&d.join("afile"), "mine");
    std::fs::create_dir(d.join("target")).unwrap();
    symlink(d.join("target"), d.join("alink")).unwrap();
    symlink(d.join("nowhere"), d.join("dangling")).unwrap();
    for to in ["full", "afile", "alink", "alink/", "dangling", "afile/below"] {
        let o = wb_in(&d, &["package", "add", &s(&from), to]);
        assert_eq!(code(&o), 3, "{to}: {}", all(&o));
        assert!(err(&o).contains("does not exist"), "{to}: {}", err(&o));
    }
    assert_eq!(listing(&d.join("full")), [".keep"]);
    assert_eq!(read(&d.join("afile")), "mine");
    assert_eq!(listing(&d.join("target")), Vec::<String>::new());
    assert!(!d.join("nowhere").exists());
    std::fs::create_dir(d.join("empty")).unwrap();
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&d.join("empty"))])), 0);
}

#[test]
fn add_refuses_a_destination_inside_the_source_also_through_a_link() {
    let d = root("inside");
    let from = source(&d);
    let before = listing(&from);
    symlink(&from, d.join("selflink")).unwrap();
    for to in [from.join("inner"), d.join("selflink/inner")] {
        let o = wb(&["package", "add", &s(&from), &s(&to)]);
        assert_eq!(code(&o), 2, "{}", all(&o));
        assert!(err(&o).contains("inside"), "{}", err(&o));
    }
    assert_eq!(listing(&from), before);
}

#[test]
fn a_package_that_is_a_link_is_copied_as_real_files_and_links_inside_are_never_followed() {
    let d = root("links");
    let from = source(&d);
    put(&d.join("outside/secret.txt"), "secret");
    symlink(d.join("outside/secret.txt"), from.join("leak.txt")).unwrap();
    symlink(d.join("outside"), from.join("leakdir")).unwrap();
    symlink(&from, d.join("sales")).unwrap();
    let to = d.join("to/sales");
    let o = wb(&["package", "add", &s(&d.join("sales")), &s(&to)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!listing(&to).iter().any(|p| p.contains("leak")), "{:?}", listing(&to));
    assert!(
        out(&o).contains("leak.txt") && out(&o).contains("leakdir"),
        "said: {}",
        out(&o)
    );
}

#[test]
fn a_license_file_that_is_a_link_refuses_the_add_rather_than_losing_it() {
    let d = root("license-link");
    let from = d.join("src/sales");
    package(&from, "sales", None, &[]);
    put(&d.join("LICENSE"), "terms\n");
    symlink(d.join("LICENSE"), from.join("LICENSE")).unwrap();
    let o = wb(&["package", "add", &s(&from), &s(&d.join("to"))]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("LICENSE") && err(&o).contains("link"), "{}", err(&o));
    assert!(!d.join("to").exists());
}

#[test]
fn a_source_that_is_no_package_or_does_not_describe_its_files_is_exit_4_and_nothing_is_written() {
    let d = root("refused");
    let from = source(&d);
    put(&from.join("rows.csv"), "total\n9\n");
    std::fs::create_dir(d.join("nothing")).unwrap();
    for (folder, what) in [
        (&from, "K006"),
        (&d.join("nothing"), "wb-package.json"),
        (&d.join("absent"), "absent"),
    ] {
        let o = wb(&["package", "add", &s(folder), &s(&d.join("never"))]);
        assert_eq!(code(&o), 4, "{}", all(&o));
        assert!(err(&o).contains(what), "{what}: {}", err(&o));
    }
    assert!(!d.join("never").exists());
    let locked = source(&root("locked"));
    std::fs::set_permissions(locked.join("LICENSE"), Permissions::from_mode(0o0)).unwrap();
    let o = wb(&["package", "add", &s(&locked), &s(&d.join("never"))]);
    std::fs::set_permissions(locked.join("LICENSE"), Permissions::from_mode(0o644)).unwrap();
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(!d.join("never").exists());
}

#[test]
fn a_package_with_no_license_arrives_with_a_warning_and_a_copyleft_one_is_not_refused() {
    let d = root("warned");
    package(&d.join("src/bare"), "bare", None, &[]);
    let o = wb(&["package", "add", &s(&d.join("src/bare")), &s(&d.join("to/bare"))]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("all rights reserved"), "{}", out(&o));
    package(&d.join("src/gpl"), "gpl", Some("GPL-3.0-only"), &[("LICENSE", "gpl\n")]);
    let o = wb(&["package", "add", &s(&d.join("src/gpl")), &s(&d.join("to/other"))]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        out(&o).contains("GPL-3.0-only") && out(&o).contains("share-alike"),
        "{}",
        out(&o)
    );
    assert!(out(&o).contains("use gpl"), "the folder is not the name: {}", out(&o));
}

#[test]
fn mine_removes_the_last_entry_and_rewrites_only_the_manifest() {
    let d = root("mine");
    let from = source(&d);
    let to = d.join("sales");
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&to)])), 0);
    put(&to.join("rows.csv"), "total\n9\n");
    std::fs::set_permissions(to.join("wb-package.json"), Permissions::from_mode(0o660)).unwrap();
    let names = listing(&to);
    let o = wb(&["package", "mine", &s(&to)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        out(&o).contains("removed") && out(&o).contains("from \"sales\""),
        "{}",
        out(&o)
    );
    assert!(!manifest(&to).contains("\"origin\""), "{}", manifest(&to));
    assert_eq!(manifest(&to), manifest(&from));
    assert_eq!(read(&to.join("rows.csv")), "total\n9\n");
    assert_eq!(listing(&to), names);
    assert_eq!(
        std::fs::metadata(to.join("wb-package.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o660
    );
    let again = wb(&["package", "mine", &s(&to)]);
    assert_eq!(code(&again), 1, "{}", all(&again));
    assert!(err(&again).contains("no origin"), "{}", err(&again));
}

#[test]
fn mine_on_an_unreadable_or_linked_manifest_is_exit_4_and_changes_nothing() {
    let d = root("mine-bad");
    put(&d.join("bad/wb-package.json"), "{");
    for dir in ["bad", "absent"] {
        assert_eq!(code(&wb(&["package", "mine", &s(&d.join(dir))])), 4, "{dir}");
    }
    let from = source(&d);
    let to = d.join("sales");
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&to)])), 0);
    let outside = d.join("outside.json");
    std::fs::rename(to.join("wb-package.json"), &outside).unwrap();
    symlink(&outside, to.join("wb-package.json")).unwrap();
    let before = read(&outside);
    let o = wb(&["package", "mine", &s(&to)]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("link"), "{}", err(&o));
    assert_eq!(read(&outside), before);
}

#[test]
fn hash_keeps_the_license_and_the_origin_and_a_byte_order_mark() {
    let d = root("hash-keeps");
    let from = source(&d);
    let to = d.join("sales");
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&to)])), 0);
    let bom = format!("\u{feff}{}", manifest(&to));
    put(&to.join("wb-package.json"), &bom);
    put(&to.join("rows.csv"), "total\n9\n");
    put(&to.join("LICENSE"), b"Copyright \xa9 A\n");
    let origin = |m: &str| m[m.find("\"origin\"").expect("an origin")..].to_owned();
    let o = wb(&["package", "hash", &s(&to)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let after = manifest(&to);
    assert!(after.starts_with('\u{feff}'));
    assert!(after.contains("\"LICENSE\": \"sha256-"), "{after}");
    let entry = origin(&bom);
    assert!(
        after.contains(&entry[..entry.find(']').unwrap_or(entry.len())]),
        "{after}"
    );
    assert_eq!(std::fs::read(to.join("LICENSE")).unwrap(), b"Copyright \xa9 A\n");
}

#[test]
fn the_verbs_say_how_they_are_used() {
    for verb in ["add", "mine", "notices"] {
        let o = wb(&["package", verb, "--help"]);
        assert_eq!(code(&o), 0, "{verb}");
        assert!(
            out(&o).contains(&format!("wb package {verb}")) && out(&o).contains("example"),
            "{}",
            out(&o)
        );
        assert!(out(&wb(&["package"])).contains(&format!("wb package {verb}")));
    }
    for args in [
        &["add"][..],
        &["add", "a"],
        &["add", "a", "b", "c"],
        &["add", "a", "b", "--source"],
        &["add", "a", "b", "--wat"],
        &["add", "a", "b", "--source", "1", "--source", "2"],
        &["add", "", "b"],
        &["add", "a", ""],
        &["mine"],
        &["mine", ""],
        &["mine", "a", "b"],
        &["notices"],
        &["notices", "a", "--wat"],
    ] {
        let o = wb(&[&["package"], args].concat());
        assert_eq!(code(&o), 2, "{args:?}: {}", all(&o));
    }
}

#[test]
fn a_destination_through_a_missing_folder_and_back_writes_into_no_taken_folder() {
    let d = root("dotdot");
    let from = source(&d);
    put(&d.join("out/mine.txt"), "mine");
    let o = wb_in(&d, &["package", "add", &s(&from), "out/missing/.."]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert_eq!(listing(&d.join("out")), ["mine.txt"]);
    // `..` after a folder that exists is judged where it is written
    std::fs::create_dir_all(d.join("elsewhere/dir")).unwrap();
    symlink(d.join("elsewhere/dir"), d.join("link")).unwrap();
    let o = wb_in(&d, &["package", "add", &s(&from), "link/../free"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(d.join("elsewhere/free/wb-package.json").exists(), "{}", all(&o));
}

#[test]
fn hash_does_not_drop_a_license_that_is_a_link() {
    let d = root("hash-link");
    let dir = d.join("sales");
    package(&dir, "sales", Some("MIT"), &[("LICENSE", "terms\n")]);
    std::fs::rename(dir.join("LICENSE"), d.join("LICENSE")).unwrap();
    symlink(d.join("LICENSE"), dir.join("LICENSE")).unwrap();
    let before = manifest(&dir);
    let o = wb(&["package", "hash", &s(&dir)]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("LICENSE") && err(&o).contains("link"), "{}", err(&o));
    assert_eq!(manifest(&dir), before);
}

#[test]
fn hash_does_not_drop_license_texts_behind_a_linked_folder() {
    let d = root("hash-linked-folder");
    let dir = d.join("sales");
    package(&dir, "sales", None, &[("LICENSES/MIT.txt", "terms\n")]);
    std::fs::rename(dir.join("LICENSES"), d.join("LICENSES")).unwrap();
    symlink(d.join("LICENSES"), dir.join("LICENSES")).unwrap();
    let before = manifest(&dir);
    let o = wb(&["package", "hash", &s(&dir)]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("LICENSES") && err(&o).contains("link"), "{}", err(&o));
    assert_eq!(manifest(&dir), before);
}

#[test]
fn a_second_arrival_names_what_the_hand_between_changed() {
    let d = root("second-arrival");
    let from = source(&d);
    let mid = d.join("mid/sales");
    let o = wb(&["package", "add", &s(&from), &s(&mid), "--source", "upstream"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    put(&mid.join("rows.csv"), "total\n9\n");
    rehash(&mid);
    let end = d.join("end/sales");
    let o = wb(&["package", "add", &s(&mid), &s(&end), "--source", "a friend"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let t = out(&wb(&["package", "notices", &s(&end)]));
    assert!(t.contains("differs from entry 1: changed rows.csv\n"), "{t}");
    assert!(t.contains("modified since it last arrived: no\n"), "{t}");
}

#[test]
fn a_source_that_holds_a_path_of_this_machine_inside_a_sentence_is_a_usage_error() {
    let d = root("source-sentence");
    let from = source(&d);
    let to = d.join("to");
    for bad in [
        "from /Volumes/Alice Backup/code/geo",
        "got it (~/code/geo)",
        "it was at C:\\code\\geo then",
        "see [file:///srv/geo]",
    ] {
        let o = wb(&["package", "add", &s(&from), &s(&to), "--source", bad]);
        assert_eq!(code(&o), 2, "{bad}: {}", all(&o));
        assert!(!to.exists(), "{bad}");
    }
    let good = "https://example.org/a/b (MIT/Apache-2.0, and/or later)";
    let o = wb(&["package", "add", &s(&from), &s(&to), "--source", good]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}

#[test]
fn an_add_leaves_nothing_beside_its_copy_and_fills_an_empty_folder_in_place() {
    let d = root("staging");
    let from = source(&d);
    let o = wb(&["package", "add", &s(&from), &s(&d.join("new/deeper/sales"))]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(
        listing(&d.join("new/deeper")).len(),
        listing(&d.join("new/deeper/sales")).len() + 1
    );
    // the folder a shell stands in stays that folder
    let here = d.join("here/sales");
    std::fs::create_dir_all(&here).unwrap();
    std::fs::set_permissions(&here, Permissions::from_mode(0o750)).unwrap();
    let inode = |p: &Path| std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(p).unwrap());
    let before = inode(&here);
    let o = wb_in(&here, &["package", "add", &s(&from), "."]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(inode(&here), before);
    assert_eq!(listing(&here), listing(&from));
    assert_eq!(std::fs::metadata(&here).unwrap().permissions().mode() & 0o777, 0o750);
    assert_eq!(listing(&d.join("here")).len(), listing(&here).len() + 1);
}

/// A path too long for the system stops the copy part way: macOS holds 1024 bytes, so only there.
#[cfg(target_os = "macos")]
#[test]
fn an_add_that_fails_part_way_leaves_nothing_of_its_own() {
    let d = root("cut-short");
    let long = "n".repeat(200);
    let deep = format!("{long}/{long}/{long}/f.txt");
    let from = d.join("src/sales");
    package(&from, "sales", Some("MIT"), &[("LICENSE", "MIT\n"), (&deep, "deep\n")]);
    let far = d.join(&long).join(&long);
    let to = far.join("sales");
    let o = wb(&["package", "add", &s(&from), &s(&to)]);
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(!d.join(&long).exists(), "the folders this run made are gone");
    // a folder that was there stays, empty as it was
    std::fs::create_dir_all(&to).unwrap();
    let o = wb(&["package", "add", &s(&from), &s(&to)]);
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert_eq!(listing(&far), ["sales"]);
}

#[test]
fn an_add_that_cannot_make_its_temporary_folder_says_so() {
    let d = root("no-sibling");
    let from = source(&d);
    let held = d.join("held");
    std::fs::create_dir_all(held.join("sales")).unwrap();
    std::fs::set_permissions(&held, Permissions::from_mode(0o555)).unwrap();
    let o = wb(&["package", "add", &s(&from), &s(&held.join("sales"))]);
    std::fs::set_permissions(&held, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code(&o), 5, "{}", all(&o));
    assert!(err(&o).contains("temporary folder"), "{}", err(&o));
    assert!(listing(&held.join("sales")).is_empty());
}

#[test]
fn mine_through_a_linked_folder_says_which_folder_it_changed() {
    let d = root("mine-linked");
    let from = source(&d);
    let real = d.join("real/sales");
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&real)])), 0);
    let link = d.join("sales");
    symlink(&real, &link).unwrap();
    let o = wb(&["package", "mine", &format!("{}/", s(&link))]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        out(&o).contains(&format!("is a link: the folder it names was changed, {}", s(&real))),
        "{}",
        out(&o)
    );
    assert!(!manifest(&real).contains("\"origin\""));
    assert_eq!(code(&wb(&["package", "add", &s(&from), &s(&d.join("plain/sales"))])), 0);
    let o = wb(&["package", "mine", &s(&d.join("plain/sales"))]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!out(&o).contains("a link"), "{}", out(&o));
}
