//! `wb package notices`, and the report `wb bundle` carries in the page.

use crate::pkg::*;
use std::path::Path;
use wb_base::{Value, parse};

/// An app at `<root>/app` using `sales`, added from elsewhere under MIT, and `made`, written here.
fn app(d: &Path) -> (std::path::PathBuf, String) {
    let app = d.join("app");
    let from = d.join("src/sales");
    package(
        &from,
        "sales",
        Some("MIT"),
        &[("LICENSE", "MIT License\n\nCopyright A\n")],
    );
    let o = wb(&[
        "package",
        "add",
        &s(&from),
        &s(&app.join("packages/sales")),
        "--source",
        "a friend",
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    package(&app.join("packages/made"), "made", None, &[]);
    let f = program(&app, &["sales", "made"]);
    (app, f)
}

fn notices(target: &str) -> String {
    let o = wb(&["package", "notices", target]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    out(&o)
}

/// Bundles `f` with a stand-in core; the page and the run's output.
fn bundle(d: &Path, f: &str, more: &[&str]) -> (String, std::process::Output) {
    put(&d.join("core.wasm"), [0, 97, 115, 109, 1, 0, 0, 0]);
    let (wasm, page) = (s(&d.join("core.wasm")), d.join("page.html"));
    let page_arg = s(&page);
    let o = wb(&[&["bundle", f, "--wasm", &wasm, "--out", &page_arg], more].concat());
    (std::fs::read_to_string(&page).unwrap_or_default(), o)
}

fn in_page(page: &str) -> String {
    let open = "<template id=\"wb-notices\"><pre>";
    let start = page.find(open).expect("notices in the page") + open.len();
    let text = &page[start..start + page[start..].find("</pre></template>").expect("closed")];
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[test]
fn notices_lists_each_package_the_program_uses_with_license_origin_and_text() {
    let d = root("notices");
    let (app, f) = app(&d);
    let t = notices(&f);
    assert!(t.starts_with("Notices: 2 packages\n"), "{t}");
    assert!(
        t.contains("made 1.0.0\n  license: none declared\n  origin: none recorded\n"),
        "{t}"
    );
    assert!(t.contains("sales 1.0.0\n  license: MIT\n"), "{t}");
    assert!(
        t.contains("from \"a friend\"\n  modified since it last arrived: no\n"),
        "{t}"
    );
    assert!(t.contains("\n    Copyright A\n"), "{t}");
    assert!(!t.contains("WARNING") && !t.contains(&s(&d)), "{t}");
    // an edit shows, rehashed or not
    put(&app.join("packages/sales/rows.csv"), "total\n9\n");
    assert!(notices(&f).contains("yes (changed rows.csv)"));
    rehash(&app.join("packages/sales"));
    assert!(notices(&f).contains("yes (changed rows.csv)"));
}

#[test]
fn notices_on_a_package_folder_reports_it_and_json_is_the_same_as_data() {
    let d = root("folder");
    let (app, _) = app(&d);
    let dir = s(&app.join("packages/sales"));
    let t = notices(&dir);
    assert!(
        t.starts_with("Notices: 1 package\n") && t.contains("sales 1.0.0"),
        "{t}"
    );
    let o = wb(&["package", "notices", &dir, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let Ok(Value::Object(m)) = parse(&out(&o)) else {
        panic!("JSON: {}", out(&o))
    };
    let Some(Value::Array(p)) = m.get("packages") else {
        panic!("packages")
    };
    assert_eq!(p.len(), 1);
}

#[test]
fn a_package_used_only_by_another_package_or_an_imported_file_is_in_the_report() {
    let d = root("deep");
    let app = d.join("app");
    package(
        &app.join("packages/inner"),
        "inner",
        Some("MIT"),
        &[("LICENSE", "inner terms\n")],
    );
    package(&app.join("packages/outer"), "outer", None, &[]);
    put(
        &app.join("packages/outer/outer.bench"),
        "bench 1\nuse inner\nexport record Row { total: f64 }\nexport fn total(r: Row) -> f64 { return inner.total(inner.Row(total: r.total)) }\n",
    );
    package(&app.join("packages/third"), "third", None, &[]);
    put(
        &app.join("lib/helper.bench"),
        "bench 1\nuse third\nexport fn one() -> f64 { return third.total(third.Row(total: 1.0)) }\n",
    );
    put(
        &app.join("main.bench"),
        "bench 1\nuse outer\nuse \"lib/helper.bench\" { one }\nfn f() -> f64 { return outer.total(outer.Row(total: one())) }\n",
    );
    let t = notices(&s(&app.join("main.bench")));
    for name in ["inner 1.0.0", "outer 1.0.0", "third 1.0.0"] {
        assert!(t.contains(name), "{name}: {t}");
    }
    let t = notices(&s(&app.join("packages/outer")));
    assert!(t.contains("outer 1.0.0") && t.contains("inner 1.0.0"), "{t}");
}

#[test]
fn a_report_is_whole_or_absent() {
    let d = root("whole");
    let app = d.join("app");
    package(&app.join("packages/sales"), "sales", None, &[]);
    package(&app.join("packages/broken"), "broken", None, &[]);
    put(&app.join("packages/broken/wb-package.json"), "{");
    for (name, text) in [
        ("missing.bench", "bench 1\nuse sales\nuse nowhere\n"),
        ("broken.bench", "bench 1\nuse sales\nuse broken\n"),
        ("unparsed.bench", "bench 1\nfn (\nuse sales\n"),
        ("nofile.bench", "bench 1\nuse \"gone.bench\" { x }\n"),
    ] {
        put(&app.join(name), text);
        let o = wb(&["package", "notices", &s(&app.join(name))]);
        assert_eq!(code(&o), 4, "{name}: {}", all(&o));
        assert!(out(&o).is_empty() && !err(&o).is_empty(), "{name}: {}", all(&o));
    }
    for target in ["absent.bench", "packages"] {
        let o = wb(&["package", "notices", &s(&app.join(target))]);
        assert_eq!(code(&o), 4, "{target}: {}", all(&o));
        assert!(out(&o).is_empty(), "{}", out(&o));
    }
}

#[test]
fn a_program_that_uses_only_kit_packages_has_no_notices() {
    let d = root("kit-only");
    put(&d.join("main.bench"), "bench 1\nuse units\nfn f() {}\n");
    assert!(notices(&s(&d.join("main.bench"))).starts_with("Notices: no packages\n"));
    let (page, o) = bundle(&d, &s(&d.join("main.bench")), &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!page.contains("<template id=\"wb-notices\""));
}

#[test]
fn a_bundled_page_carries_the_report_the_verb_prints() {
    let d = root("page");
    let (app, f) = app(&d);
    put(&app.join("packages/sales/rows.csv"), "total\n9\n");
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(in_page(&page), notices(&f));
    assert!(out(&o).contains("notices"), "{}", out(&o));
    assert!(!page.contains(&s(&d)), "no path of this machine");
    std::fs::create_dir(d.join("loader")).unwrap();
    let o = wb(&[
        "bundle",
        &f,
        "--wasm",
        &s(&d.join("core.wasm")),
        "--loader",
        "--out",
        &s(&d.join("loader")),
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(in_page(&read(&d.join("loader/loader.html"))), notices(&f));
}

#[test]
fn bundle_warns_on_stderr_and_never_refuses_for_a_license() {
    let d = root("warns");
    let app = d.join("app");
    let from = d.join("src/bare");
    package(&from, "bare", None, &[]);
    assert_eq!(
        code(&wb(&["package", "add", &s(&from), &s(&app.join("packages/bare"))])),
        0
    );
    package(
        &app.join("packages/gpl"),
        "gpl",
        Some("GPL-3.0-only"),
        &[("LICENSE", "gpl terms </pre></template> --> </SCRIPT>\n")],
    );
    let f = program(&app, &["bare", "gpl"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        err(&o).contains("bare") && err(&o).contains("all rights reserved"),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).contains("GPL-3.0-only") && err(&o).contains("share-alike"),
        "{}",
        err(&o)
    );
    assert!(in_page(&page).contains("gpl terms </pre></template> --> </SCRIPT>"));
}

#[test]
fn a_license_text_that_is_not_utf8_reaches_the_page_listed_or_not() {
    let d = root("latin1");
    let app = d.join("app");
    package(&app.join("packages/sales"), "sales", None, &[]);
    put(&app.join("packages/sales/LICENSE"), b"Copyright \xa9 A\n");
    let f = program(&app, &["sales"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(in_page(&page).contains("Copyright \u{fffd} A"));
    assert!(err(&o).contains("not UTF-8"), "{}", err(&o));
}

#[test]
fn a_license_file_that_is_a_link_is_said_not_silently_left_out() {
    let d = root("linked-license");
    let app = d.join("app");
    package(&app.join("packages/sales"), "sales", None, &[]);
    put(&d.join("NOTICE"), "n\n");
    std::os::unix::fs::symlink(d.join("NOTICE"), app.join("packages/sales/NOTICE")).unwrap();
    let f = program(&app, &["sales"]);
    let (_, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(all(&o).contains("NOTICE") && all(&o).contains("link"), "{}", all(&o));
    let o = wb(&["package", "notices", &f]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("NOTICE"), "{}", err(&o));
}

#[test]
fn two_packages_of_one_name_refuse_the_bundle_rather_than_merging() {
    let d = root("same-name");
    let (one, two) = (d.join("one/sales"), d.join("two/sales"));
    package(&one, "sales", Some("MIT"), &[("LICENSE", "one\n")]);
    package(&two, "sales", Some("MIT"), &[("LICENSE", "two\n")]);
    let f = program(&d.join("app"), &["sales"]);
    let (page, o) = bundle(&d, &f, &["--package", &s(&one), "--package", &s(&two)]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("two folders"), "{}", err(&o));
    assert!(page.is_empty());
    let o = wb(&["package", "notices", &f, "--package", &s(&one)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("    one\n"), "{}", out(&o));
}

#[test]
fn two_folders_found_by_use_that_hold_one_name_are_never_merged() {
    let d = root("found-same-name");
    let app = d.join("app");
    package(
        &app.join("packages/sales"),
        "sales",
        Some("MIT"),
        &[("LICENSE", "one\n")],
    );
    package(
        &app.join("packages/other"),
        "sales",
        Some("MIT"),
        &[("LICENSE", "two\n")],
    );
    put(&app.join("main.bench"), "bench 1\nuse sales\nuse other\n");
    let f = s(&app.join("main.bench"));
    let (page, o) = bundle(&d, &f, &["--allow-errors"]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("two folders") && page.is_empty(), "{}", err(&o));
    let o = wb(&["package", "notices", &f]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(out(&o).is_empty(), "{}", out(&o));
}

#[test]
fn a_skipped_files_name_cannot_move_over_a_terminals_line() {
    let d = root("skipped-name");
    let app = d.join("app");
    package(&app.join("packages/sales"), "sales", None, &[]);
    put(&app.join("packages/sales/z\u{1b}[2J\u{202e}.bin"), [0xff, 0xfe]);
    let f = program(&app, &["sales"]);
    let o = wb(&["package", "notices", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        err(&o).contains("K024") && !err(&o).chars().any(hidden),
        "{:?}",
        err(&o)
    );
    let (_, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        out(&o).contains("K024") && !all(&o).chars().any(hidden),
        "{:?}",
        all(&o)
    );
}

/// Linked folders at two depths, a broken link and a link that loops, in `packages/sales`.
fn linked_app(d: &Path) -> String {
    use std::os::unix::fs::symlink;
    let app = d.join("app");
    let sales = app.join("packages/sales");
    package(&sales, "sales", None, &[("sub/deeper/keep.txt", "k\n")]);
    put(&d.join("outside/MIT.txt"), "outside terms\n");
    symlink(d.join("outside"), sales.join("extras")).unwrap();
    symlink(d.join("outside"), sales.join("sub/deeper/vendor")).unwrap();
    symlink(d.join("nowhere"), sales.join("sub/broken")).unwrap();
    symlink("loop", sales.join("loop")).unwrap();
    symlink("..", sales.join("sub/up")).unwrap();
    program(&app, &["sales"])
}

#[test]
fn a_link_in_a_package_is_named_on_stderr_and_in_the_report_and_never_followed() {
    let d = root("links");
    let f = linked_app(&d);
    let links = ["extras", "loop", "sub/broken", "sub/deeper/vendor", "sub/up"];
    let o = wb(&["package", "notices", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let report = out(&o);
    for p in links {
        assert!(
            err(&o).contains(&format!("sales/{p}: a link, which is not read")),
            "{p}: {}",
            err(&o)
        );
        assert!(
            report.contains(&format!("WARNING: {p} is a link, which is not read")),
            "{p}: {report}"
        );
    }
    assert!(
        !report.contains("outside terms") && !report.contains(&s(&d)),
        "{report}"
    );
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    for p in links {
        assert!(
            err(&o).contains(&format!("sales/{p}: a link, which is not read")),
            "{p}: {}",
            err(&o)
        );
    }
    assert!(!out(&o).contains("a link"), "said once, on stderr: {}", out(&o));
    assert_eq!(in_page(&page), report);
    assert!(!page.contains("outside terms"));
    std::fs::create_dir(d.join("loader")).unwrap();
    let o = wb(&[
        "bundle",
        &f,
        "--wasm",
        &s(&d.join("core.wasm")),
        "--loader",
        "--out",
        &s(&d.join("loader")),
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(in_page(&read(&d.join("loader/loader.html"))), report);
}

#[test]
fn license_texts_under_other_names_reach_the_page_and_unprintable_ones_are_named() {
    let d = root("other-names");
    let app = d.join("app");
    let sales = app.join("packages/sales");
    package(
        &sales,
        "sales",
        None,
        &[("LICENSES/MIT.txt", "reuse terms\n"), ("License.HTML", "html terms\n")],
    );
    put(&sales.join("LICENSE.pdf"), [b'%', b'P', 0, 0xff]);
    let f = program(&app, &["sales"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let report = in_page(&page);
    assert!(
        report.contains("reuse terms") && report.contains("html terms"),
        "{report}"
    );
    assert!(
        report.contains("LICENSE.pdf ships with the package but is not printed"),
        "{report}"
    );
    assert!(err(&o).contains("LICENSE.pdf"), "{}", err(&o));
    assert!(page.contains("\"name\":\"LICENSE.pdf\""), "it ships");
    assert_eq!(report, notices(&f));
}

/// Every file of this test run's `wb`, for running a printed command in a shell.
fn shell(dir: &Path, command: &str) -> std::process::Output {
    let bin = Path::new(env!("CARGO_BIN_EXE_wb")).parent().expect("a folder");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").expect("PATH"));
    std::process::Command::new("sh")
        .args(["-c", command])
        .env("PATH", path)
        .current_dir(dir)
        .output()
        .expect("run sh")
}

#[test]
fn the_command_bundle_prints_for_the_report_is_whole_and_runs_in_a_shell() {
    let d = root("hint");
    package(
        &d.join("their geo's/geo"),
        "geo",
        Some("MIT"),
        &[("LICENSE", "geo terms\n")],
    );
    package(
        &d.join("ext/sales"),
        "sales",
        Some("MIT"),
        &[("LICENSE", "sales terms\n")],
    );
    program(&d, &["geo"]);
    put(
        &d.join("two words.bench"),
        "bench 1\nuse sales\nfn g() -> f64 { return sales.total(sales.Row(total: 1.0)) }\n",
    );
    put(&d.join("core.wasm"), [0, 97, 115, 109, 1, 0, 0, 0]);
    let o = wb_in(
        &d,
        &[
            "bundle",
            "main.bench",
            "two words.bench",
            "--package",
            "their geo's/geo",
            "--package",
            "ext/sales",
            "--wasm",
            "core.wasm",
            "--out",
            "page.html",
        ],
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
    let said = out(&o);
    let command = said
        .split('`')
        .find(|w| w.starts_with("wb package notices"))
        .expect("a hint");
    let r = shell(&d, command);
    assert_eq!(code(&r), 0, "{command}: {}", all(&r));
    assert_eq!(out(&r), in_page(&read(&d.join("page.html"))), "{command}");
    assert!(
        out(&r).contains("geo terms") && out(&r).contains("sales terms"),
        "{command}"
    );
}

#[test]
fn a_listed_license_file_the_folder_lost_is_warned_in_the_page_as_the_verb_warns() {
    let d = root("lost-notice");
    let dir = d.join("packages/sales");
    package(
        &dir,
        "sales",
        Some("Apache-2.0"),
        &[("LICENSE", "Apache\n"), ("NOTICE", "Portions Copyright Acme\n")],
    );
    let f = program(&d, &["sales"]);
    std::fs::remove_file(dir.join("NOTICE")).unwrap();
    let want = "NOTICE is listed in the manifest but the package does not hold it";
    let report = notices(&f);
    assert!(report.contains(want), "{report}");
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(in_page(&page), report);
    assert!(err(&o).contains(want), "{}", err(&o));
    std::fs::create_dir(d.join("loader")).unwrap();
    let o = wb(&[
        "bundle",
        &f,
        "--wasm",
        &s(&d.join("core.wasm")),
        "--loader",
        "--out",
        &s(&d.join("loader")),
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(in_page(&read(&d.join("loader/loader.html"))), report);
}

#[test]
fn a_declared_license_is_bundled_under_any_license_text_and_refused_with_none() {
    let d = root("dual");
    let from = d.join("src/sales");
    package(
        &from,
        "sales",
        Some("MIT OR Apache-2.0"),
        &[("LICENSE-MIT", "mit terms\n"), ("LICENSE-APACHE", "apache terms\n")],
    );
    let dir = d.join("app/packages/sales");
    let o = wb(&["package", "add", &s(&from), &s(&dir)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let f = program(&d.join("app"), &["sales"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let report = in_page(&page);
    assert!(
        report.contains("mit terms") && report.contains("apache terms"),
        "{report}"
    );
    assert!(!report.contains("WARNING"), "{report}");
    std::fs::remove_file(dir.join("LICENSE-MIT")).unwrap();
    std::fs::remove_file(dir.join("LICENSE-APACHE")).unwrap();
    let (_, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("K004"), "{}", err(&o));
}

#[test]
fn a_picture_named_like_a_license_stays_out_of_the_package_unless_listed() {
    let d = root("plate");
    let dir = d.join("packages/geo");
    package(&dir, "geo", None, &[]);
    for name in ["license-plate.png", "copyright.png"] {
        put(&dir.join(name), [0x89, b'P', b'N', b'G', 0xff, 0]);
    }
    let f = program(&d, &["geo"]);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!all(&o).contains("K005"), "{}", all(&o));
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        !page.contains("\"name\":\"license-plate.png\"") && !page.contains("\"name\":\"copyright.png\""),
        "stays out"
    );
    assert!(!all(&o).contains("not printed"), "{}", all(&o));
}

#[test]
fn a_changed_picture_named_for_license_plates_is_no_license_change() {
    let d = root("plate-change");
    let up = d.join("up");
    package(
        &up,
        "map",
        Some("MIT"),
        &[("LICENSE", "MIT\n"), ("license-plate.png", "one")],
    );
    let to = d.join("app/map");
    let o = wb(&["package", "add", &s(&up), &s(&to), "--source", "upstream"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    put(&to.join("license-plate.png"), "two");
    let t = notices(&s(&to));
    assert!(t.contains("changed license-plate.png"), "{t}");
    assert!(!t.contains("WARNING"), "{t}");
}

#[test]
fn a_linked_license_folder_stops_add_and_notices_and_is_named_by_bundle() {
    let d = root("linked-licenses");
    let app = d.join("app");
    let dir = app.join("packages/geo");
    package(&dir, "geo", None, &[]);
    put(&d.join("LICENSES/MIT.txt"), "MIT License\n");
    std::os::unix::fs::symlink(d.join("LICENSES"), dir.join("LICENSES")).unwrap();
    let o = wb(&["package", "add", &s(&dir), &s(&d.join("copy/geo"))]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("LICENSES") && err(&o).contains("link"), "{}", err(&o));
    assert!(!d.join("copy").exists());
    let o = wb(&["package", "notices", &s(&dir)]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("LICENSES") && out(&o).is_empty(), "{}", all(&o));
    let f = program(&app, &["geo"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(err(&o).contains("LICENSES: a link, which is not read"), "{}", err(&o));
    assert!(in_page(&page).contains("LICENSES is a link"), "{}", in_page(&page));
}

/// Declares `license` in the manifest `package` wrote and rehashes, returning `wb package hash`'s run.
fn declare(dir: &std::path::Path, license: &str) -> std::process::Output {
    let manifest = dir.join("wb-package.json");
    let text = read(&manifest).replacen('{', &format!("{{\"license\": \"{license}\", "), 1);
    put(&manifest, text);
    wb(&["package", "hash", &s(dir)])
}

#[test]
fn a_reuse_package_is_added_and_bundled_with_its_texts() {
    let d = root("reuse-only");
    let from = d.join("up/geo");
    package(&from, "geo", Some("MIT"), &[("LICENSES/MIT.txt", "the reuse terms\n")]);
    let app = d.join("app");
    let o = wb(&[
        "package",
        "add",
        &s(&from),
        &s(&app.join("packages/geo")),
        "--source",
        "upstream",
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!all(&o).contains("no license text"), "{}", all(&o));
    let t = notices(&s(&app.join("packages/geo")));
    assert!(t.contains("LICENSES/MIT.txt:\n    the reuse terms"), "{t}");
    let f = program(&app, &["geo"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(in_page(&page).contains("the reuse terms"), "{}", in_page(&page));
}

#[test]
fn a_licenses_folder_with_no_text_stops_add_and_bundle() {
    let d = root("reuse-no-text");
    let app = d.join("app");
    let dir = app.join("packages/geo");
    package(&dir, "geo", None, &[("LICENSES/MIT.pdf", "%PDF terms\n")]);
    let o = declare(&dir, "MIT");
    assert_eq!(code(&o), 1, "{}", all(&o));
    let o = wb(&["package", "add", &s(&dir), &s(&d.join("copy/geo"))]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("K004") && err(&o).contains("LICENSES/"), "{}", err(&o));
    assert!(!d.join("copy").exists());
    let f = program(&app, &["geo"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("K004") && err(&o).contains("LICENSES/"), "{}", err(&o));
    assert!(page.is_empty());
}

#[test]
fn an_unlisted_license_agreement_pdf_ships_and_is_named() {
    let d = root("agreement-pdf");
    let app = d.join("app");
    let dir = app.join("packages/geo");
    package(&dir, "geo", None, &[]);
    put(&dir.join("LicenseAgreement.pdf"), [0x25, 0x50, 0x44, 0x46, 0xff, 0xfe]);
    let t = notices(&s(&dir));
    assert!(
        t.contains("WARNING: LicenseAgreement.pdf ships with the package but is not printed"),
        "{t}"
    );
    let f = program(&app, &["geo"]);
    let (page, o) = bundle(&d, &f, &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        err(&o).contains("LicenseAgreement.pdf ships with the package but is not printed"),
        "{}",
        err(&o)
    );
    assert!(!err(&o).contains("K024"), "{}", err(&o));
    assert!(in_page(&page).contains("LicenseAgreement.pdf"), "{}", in_page(&page));
}
