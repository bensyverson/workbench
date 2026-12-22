//! A package held as a files map: the manifest, that the files and `files` list the same set,
//! each file's hash and that every module is text.

use wb_package::codes::CODES;
use wb_package::{
    Checked, Files, MANIFEST_PATH, PackageSource, check_package, check_package_from, file_hashes, hash_bytes,
};

const MODULE: &str = "pub fn f() {}\n";

fn manifest_for(files: &[(&str, &[u8])], extra: &str) -> String {
    let hashes: Vec<String> = files
        .iter()
        .filter(|(p, _)| *p != MANIFEST_PATH)
        .map(|(p, b)| format!("\"{p}\":\"{}\"", hash_bytes(b)))
        .collect();
    format!(
        r#"{{"name":"a","version":"1.0.0","modules":["a.bench"],"files":{{{}}}{extra}}}"#,
        hashes.join(",")
    )
}

fn files(list: &[(&str, &[u8])], manifest: &str) -> Files {
    let mut f: Files = Files::new();
    f.insert(MANIFEST_PATH.to_string(), manifest.as_bytes().to_vec());
    for (p, b) in list {
        f.insert(p.to_string(), b.to_vec());
    }
    f
}

fn codes(c: &Checked) -> Vec<&'static str> {
    c.diagnostics.iter().map(|d| d.code).collect()
}

fn good() -> Files {
    let list: [(&str, &[u8]); 2] = [("a.bench", MODULE.as_bytes()), ("data/x.json", b"{}")];
    files(&list, &manifest_for(&list, ""))
}

#[test]
fn a_package_that_matches_its_manifest_is_clean() {
    let c = check_package(&good());
    assert_eq!(c.diagnostics, vec![]);
    assert_eq!(c.manifest.unwrap().name, "a");
}

#[test]
fn no_manifest_is_k001() {
    let mut f = good();
    f.remove(MANIFEST_PATH);
    let c = check_package(&f);
    assert_eq!(codes(&c), ["K001"]);
    assert!(c.manifest.is_none());
    assert!(c.diagnostics[0].message.contains(MANIFEST_PATH));
}

#[test]
fn a_manifest_that_is_not_utf8_is_k001() {
    let mut f = good();
    f.insert(MANIFEST_PATH.to_string(), vec![0xff, 0xfe]);
    assert_eq!(codes(&check_package(&f)), ["K001"]);
}

#[test]
fn a_manifest_the_manifest_rules_refuse_comes_back_with_their_diagnostics_alone() {
    let f = files(&[("a.bench", MODULE.as_bytes())], r#"{"name":"A"}"#);
    let c = check_package(&f);
    assert!(c.manifest.is_none());
    assert!(codes(&c).iter().all(|c| *c == "K002"));
}

#[test]
fn a_listed_file_the_package_lacks_is_k004() {
    let mut f = good();
    f.remove("data/x.json");
    let c = check_package(&f);
    assert_eq!(codes(&c), ["K004"]);
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("data/x.json"));
    assert!(c.manifest.is_some(), "the manifest is read even so");
}

#[test]
fn a_file_the_manifest_does_not_list_is_k005() {
    let mut f = good();
    f.insert("extra.txt".to_string(), b"x".to_vec());
    let c = check_package(&f);
    assert_eq!(codes(&c), ["K005"]);
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("extra.txt"));
}

#[test]
fn a_file_changed_after_hashing_is_k006_naming_both_hashes() {
    let mut f = good();
    f.insert("data/x.json".to_string(), b"{ }".to_vec());
    let c = check_package(&f);
    assert_eq!(codes(&c), ["K006"]);
    let m = &c.diagnostics[0].message;
    assert!(m.contains(&hash_bytes(b"{ }")) && m.contains(&hash_bytes(b"{}")), "{m}");
    // The hash is over bytes: the same text in another place is not a change.
    assert_eq!(codes(&check_package(&good())), Vec::<&str>::new());
}

#[test]
fn dotfiles_are_ignored_like_an_upload_s_ds_store() {
    let mut f = good();
    f.insert(".DS_Store".to_string(), b"junk".to_vec());
    f.insert("a/.git/config".to_string(), b"junk".to_vec());
    assert_eq!(check_package(&f).diagnostics, vec![]);
}

#[test]
fn a_module_that_is_not_utf8_is_k007() {
    let list: [(&str, &[u8]); 1] = [("a.bench", &[0x70, 0xff, 0xfe])];
    let f = files(&list, &manifest_for(&list, ""));
    let c = check_package(&f);
    assert_eq!(codes(&c), ["K007"]);
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("a.bench"));
    // A data file may be any bytes, and a module with a byte order mark is text.
    let list: [(&str, &[u8]); 2] = [("a.bench", b"\xef\xbb\xbfpub fn f() {}"), ("logo.png", &[0x89, 0xff])];
    assert_eq!(
        check_package(&files(&list, &manifest_for(&list, ""))).diagnostics,
        vec![]
    );
}

#[test]
fn an_unlisted_module_is_found_too() {
    // An unlisted .bench file is still read as text (K007) and is also warned of (K023): the package is the
    // files the manifest lists (modules, examples, refusals), so a file in no list is held but not offered.
    // Changed with 6jPW2b, which added K023.
    let list: [(&str, &[u8]); 2] = [("a.bench", MODULE.as_bytes()), ("b.bench", &[0xff])];
    let c = check_package(&files(&list, &manifest_for(&list, "")));
    assert_eq!(codes(&c), ["K007", "K023"]);
}

#[test]
fn file_hashes_are_every_file_but_the_manifest_and_dotfiles() {
    let mut f = good();
    f.insert(".DS_Store".to_string(), b"junk".to_vec());
    let h = file_hashes(&f);
    assert_eq!(
        h.keys().map(String::as_str).collect::<Vec<_>>(),
        ["a.bench", "data/x.json"]
    );
    assert_eq!(h.get("a.bench"), Some(&hash_bytes(MODULE.as_bytes())));
}

#[test]
fn every_code_check_package_gives_is_registered() {
    for c in ["K001", "K004", "K005", "K006", "K007", "K023", "K024"] {
        assert!(CODES.iter().any(|k| k.code == c), "{c}");
    }
}

fn severities(c: &Checked) -> Vec<(&'static str, wb_base::Severity)> {
    c.diagnostics.iter().map(|d| (d.code, d.severity)).collect()
}

#[test]
fn an_authored_package_with_a_stale_hash_is_a_k006_warning_naming_the_fix() {
    let mut f = good();
    f.insert("data/x.json".to_string(), b"{ }".to_vec());
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K006", wb_base::Severity::Warning)]);
    assert!(
        c.diagnostics[0].fix.contains("wb package hash"),
        "{}",
        c.diagnostics[0].fix
    );
    assert!(c.manifest.is_some());
}

#[test]
fn an_authored_package_with_a_missing_or_extra_hash_warns_k005_and_k004() {
    let mut f = good();
    f.insert("extra.txt".to_string(), b"x".to_vec());
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K005", wb_base::Severity::Warning)]);
    assert!(c.diagnostics[0].fix.contains("wb package hash"));
    let mut f = good();
    f.remove("data/x.json");
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K004", wb_base::Severity::Warning)]);
    assert!(c.diagnostics[0].fix.contains("wb package hash"));
}

#[test]
fn a_delivered_package_keeps_the_errors_and_a_clean_one_is_clean_either_way() {
    let mut f = good();
    f.insert("data/x.json".to_string(), b"{ }".to_vec());
    f.insert("extra.txt".to_string(), b"x".to_vec());
    let c = check_package_from(&f, PackageSource::Delivered);
    assert_eq!(
        severities(&c),
        [("K006", wb_base::Severity::Error), ("K005", wb_base::Severity::Error)]
    );
    assert_eq!(
        codes(&check_package_from(&good(), PackageSource::Authored)),
        Vec::<&str>::new()
    );
}

fn naming_a_file_the_list_lacks() -> Files {
    let list: [(&str, &[u8]); 2] = [("a.bench", MODULE.as_bytes()), ("data/x.json", b"{}")];
    let m = manifest_for(&list, "").replace(r#""modules":["a.bench"]"#, r#""modules":["a.bench","b.bench"]"#);
    files(&list, &m)
}

#[test]
fn a_name_in_modules_that_files_does_not_list_is_a_k004_warning_when_authored_and_an_error_when_delivered() {
    let authored = check_package_from(&naming_a_file_the_list_lacks(), PackageSource::Authored);
    assert_eq!(severities(&authored), [("K004", wb_base::Severity::Warning)]);
    assert!(
        authored.diagnostics[0].fix.contains("wb package hash"),
        "{}",
        authored.diagnostics[0].fix
    );
    assert!(
        authored.manifest.is_some(),
        "the file checks still ran on an authored package"
    );
    let delivered = check_package_from(&naming_a_file_the_list_lacks(), PackageSource::Delivered);
    assert_eq!(severities(&delivered), [("K004", wb_base::Severity::Error)]);
    assert!(delivered.manifest.is_none());
}

#[test]
fn an_authored_package_with_a_manifest_k004_still_gets_its_file_checks() {
    let mut f = naming_a_file_the_list_lacks();
    f.insert("data/x.json".to_string(), b"{ }".to_vec());
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(
        severities(&c),
        [
            ("K004", wb_base::Severity::Warning),
            ("K006", wb_base::Severity::Warning)
        ]
    );
}

#[test]
fn an_authored_package_holding_a_non_text_file_the_manifest_does_not_list_warns_k024_naming_the_file() {
    let list: [(&str, &[u8]); 3] = [
        ("a.bench", MODULE.as_bytes()),
        ("data/x.json", b"{}"),
        ("shot.png", &[0x89, 0xff]),
    ];
    // the manifest lists the two text files and not the screenshot
    let mut f = files(&list[..2], &manifest_for(&list[..2], ""));
    f.insert("shot.png".to_string(), vec![0x89, 0xff]);
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K024", wb_base::Severity::Warning)]);
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("shot.png"));
    assert!(
        c.diagnostics[0].message.contains("shot.png"),
        "{}",
        c.diagnostics[0].message
    );
    // A Delivered package has no K024 (a bundle may carry base64 bytes): an unlisted file is its K005, as any file is.
    assert_eq!(codes(&check_package(&f)), ["K005"]);
}

#[test]
fn a_non_text_file_the_manifest_lists_is_the_packages_own_and_draws_no_k024() {
    // a picture the package ships: listed with its hash, it is hashed and checked as any file is
    let list: [(&str, &[u8]); 3] = [
        ("a.bench", MODULE.as_bytes()),
        ("data/x.json", b"{}"),
        ("cat.png", &[0x89, 0xff]),
    ];
    let f = files(&list, &manifest_for(&list, ""));
    assert!(check_package_from(&f, PackageSource::Authored).diagnostics.is_empty());
    assert!(check_package(&f).diagnostics.is_empty());
    // its hash is held to, as a text file's is: a changed picture is K006
    let mut changed = f.clone();
    changed.insert("cat.png".to_string(), vec![0x89, 0xfe]);
    assert_eq!(codes(&check_package(&changed)), ["K006"]);
}

#[test]
fn an_unlisted_non_text_file_of_an_authored_package_is_k024_alone() {
    // K005's fix ("list it with its hash") is no fix: `wb package hash` skips a non-text file, so the
    // K024 finding stands in for the K005 one.
    let list: [(&str, &[u8]); 2] = [("a.bench", MODULE.as_bytes()), ("data/x.json", b"{}")];
    let mut f = files(&list, &manifest_for(&list, ""));
    f.insert("shot.png".to_string(), vec![0x89, 0xff]);
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K024", wb_base::Severity::Warning)]);
}

#[test]
fn a_license_whose_text_is_not_listed_is_a_k004_warning_when_authored() {
    let list: [(&str, &[u8]); 1] = [("a.bench", MODULE.as_bytes())];
    let f = files(&list, &manifest_for(&list, r#","license":"MIT""#));
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&c), [("K004", wb_base::Severity::Warning)]);
    assert!(c.manifest.is_some());
    assert_eq!(
        severities(&check_package_from(&f, PackageSource::Delivered)),
        [("K004", wb_base::Severity::Error)]
    );
}

// ---- leaf nvmGdo: a path held twice (a package's doc list, before it becomes a Files map)

#[test]
fn duplicate_paths_gives_one_k025_per_duplicated_path_naming_it() {
    let ds = wb_package::duplicate_paths(["a.bench", "b.bench", "a.bench", "a.bench"]);
    assert_eq!(ds.len(), 1, "one finding, not one per extra copy: {ds:?}");
    let d = &ds[0];
    assert_eq!(d.code, "K025");
    assert_eq!(d.severity, wb_base::Severity::Error);
    assert_eq!(d.file.as_deref(), Some("a.bench"));
    assert!(d.message.contains("a.bench"), "{}", d.message);
    assert!(!d.fix.is_empty());
    assert!(CODES.iter().any(|k| k.code == "K025"), "K025 is registered");
}

#[test]
fn duplicate_paths_keeps_first_seen_order() {
    let ds = wb_package::duplicate_paths(["b.bench", "a.bench", "b.bench", "a.bench"]);
    assert_eq!(
        ds.iter().map(|d| d.file.as_deref()).collect::<Vec<_>>(),
        [Some("b.bench"), Some("a.bench")]
    );
}

#[test]
fn a_bench_file_listed_in_examples_or_refusals_is_offered() {
    // K023 asks whether the package offers the file: a `.bench` the manifest lists in `modules`,
    // `examples` or `refusals` is offered, so it does not warn; one in no list still does.
    let list: [(&str, &[u8]); 3] = [
        ("a.bench", MODULE.as_bytes()),
        ("examples/e.bench", MODULE.as_bytes()),
        ("refusals/r.bench", MODULE.as_bytes()),
    ];
    let extra = r#","examples":["examples/e.bench"],"refusals":[{"module":"refusals/r.bench","code":"L004"}]"#;
    let c = check_package(&files(&list, &manifest_for(&list, extra)));
    assert_eq!(c.diagnostics, vec![]);

    // A `.bench` file in no list still warns (K023).
    let list: [(&str, &[u8]); 4] = [
        ("a.bench", MODULE.as_bytes()),
        ("examples/e.bench", MODULE.as_bytes()),
        ("refusals/r.bench", MODULE.as_bytes()),
        ("stray.bench", MODULE.as_bytes()),
    ];
    let c = check_package(&files(&list, &manifest_for(&list, extra)));
    assert_eq!(codes(&c), ["K023"]);
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("stray.bench"));
}

#[test]
fn duplicate_paths_gives_nothing_when_every_path_is_unique() {
    assert!(wb_package::duplicate_paths(["a.bench", "b.bench", "data/x.json"]).is_empty());
    assert!(wb_package::duplicate_paths([] as [&str; 0]).is_empty());
}

#[test]
fn several_stale_hashes_on_disk_are_one_warning_naming_the_command_and_delivered_keeps_one_each() {
    let list: [(&str, &[u8]); 3] = [
        ("a.bench", MODULE.as_bytes()),
        ("data/x.json", b"{}"),
        ("data/y.json", b"[]"),
    ];
    let mut f = files(&list, &manifest_for(&list, ""));
    f.insert("data/x.json".to_string(), b"[1]".to_vec());
    f.insert("data/y.json".to_string(), b"[2]".to_vec());
    let authored = check_package_from(&f, PackageSource::Authored);
    assert_eq!(severities(&authored), [("K006", wb_base::Severity::Warning)]);
    let d = &authored.diagnostics[0];
    assert!(
        d.message.contains("data/x.json") && d.message.contains("data/y.json"),
        "{}",
        d.message
    );
    assert!(d.message.starts_with("2 files"), "{}", d.message);
    assert!(d.fix.contains("wb package hash"), "{}", d.fix);
    assert!(!d.message.contains('\n') && !d.fix.contains('\n'));
    assert_eq!(codes(&check_package(&f)), ["K006", "K006"]);
}

#[test]
fn an_unlisted_license_file_that_is_not_text_is_part_of_the_package() {
    let mut f = good();
    f.insert("LICENSE".to_string(), b"Copyright \xa9\n".to_vec());
    let c = check_package_from(&f, PackageSource::Authored);
    assert_eq!(codes(&c), ["K005"]);
}
