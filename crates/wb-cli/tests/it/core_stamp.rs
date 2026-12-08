//! The core's source stamp (`crates/core-stamp.rs`, which wb-wasm's and wb-cli's build scripts include too): what it
//! covers, what it leaves out, and how it is read back out of a wasm module.

include!("../../../core-stamp.rs");

use std::fs;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-core-stamp-tests")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    fs::write(p, text).expect("write");
}

/// A repository with the core, one crate it links through another, a dev-dependency and a stranger.
fn repo(name: &str) -> PathBuf {
    let root = scratch(name);
    put(
        &root,
        "crates/wb-wasm/Cargo.toml",
        "[package]\nname = \"wb-wasm\"\n[dependencies]\nwb-core = { path = \"../wb-core\" }\n[dev-dependencies]\nwb-test = { path = \"../wb-test\" }\n",
    );
    put(&root, "crates/wb-wasm/src/lib.rs", "// core\n");
    put(
        &root,
        "crates/wb-core/Cargo.toml",
        "[dependencies]\nwb-base = { path = \"../wb-base\" }\n",
    );
    put(&root, "crates/wb-core/src/lib.rs", "// inner\n");
    put(&root, "crates/wb-base/Cargo.toml", "[dependencies]\n");
    put(&root, "crates/wb-base/src/deep/mod.rs", "// base\n");
    put(&root, "crates/wb-test/Cargo.toml", "[dependencies]\n");
    put(&root, "crates/wb-test/src/lib.rs", "// dev only\n");
    put(&root, "crates/wb-cli/src/main.rs", "// the binary\n");
    put(&root, "web/boot.js", "// page\n");
    put(&root, "web/test/t.mjs", "// tests\n");
    put(&root, "guide/start.md", "# start\n");
    put(&root, "kit/bench/LANGUAGE.md", "# language\n");
    put(&root, "kit/bench/OTHER.md", "# not embedded\n");
    put(&root, "kit/bench/packages/view/view.bench", "bench 1\n");
    root
}

fn stamp(root: &Path) -> String {
    source_stamp(root).hex
}

#[test]
fn the_stamp_is_sixteen_hex_digits_and_the_same_every_time() {
    let root = repo("same");
    let s = stamp(&root);
    assert_eq!(s.len(), 16);
    assert!(s.bytes().all(|b| b.is_ascii_hexdigit()), "{s}");
    assert_eq!(s, stamp(&root));
}

#[test]
fn a_change_to_any_linked_source_changes_the_stamp() {
    for (rel, text) in [
        ("crates/wb-wasm/src/lib.rs", "// core, edited\n"),
        ("crates/wb-core/src/lib.rs", "// inner, edited\n"),
        ("crates/wb-base/src/deep/mod.rs", "// base, edited\n"),
        ("crates/wb-base/Cargo.toml", "[dependencies]\n# edited\n"),
        ("crates/wb-base/src/new.rs", "// a new file\n"),
        ("web/boot.js", "// page, edited\n"),
        ("web/new.js", "// a new page file\n"),
        ("guide/start.md", "# start, edited\n"),
        ("kit/bench/LANGUAGE.md", "# language, edited\n"),
        ("kit/bench/packages/view/view.bench", "bench 2\n"),
    ] {
        let root = repo("changed");
        let before = stamp(&root);
        put(&root, rel, text);
        assert_ne!(before, stamp(&root), "an edit to {rel} left the stamp as it was");
    }
}

#[test]
fn a_change_to_what_the_core_does_not_link_leaves_the_stamp() {
    for (rel, text) in [
        ("crates/wb-cli/src/main.rs", "// the binary, edited\n"),
        ("crates/wb-test/src/lib.rs", "// dev only, edited\n"),
        ("web/test/t.mjs", "// tests, edited\n"),
        ("kit/bench/OTHER.md", "# not embedded, edited\n"),
    ] {
        let root = repo("unchanged");
        let before = stamp(&root);
        put(&root, rel, text);
        assert_eq!(before, stamp(&root), "an edit to {rel} changed the stamp");
    }
}

#[test]
fn the_stamp_does_not_depend_on_where_the_repository_is() {
    assert_eq!(stamp(&repo("here")), stamp(&repo("there")));
}

#[test]
fn the_real_repository_has_a_stamp_that_watches_the_core_crates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let s = source_stamp(&root);
    let crates = linked_crates(&root);
    for name in ["wb-wasm", "wb-core", "wb-bundle", "bench-check", "wb-base"] {
        assert!(
            crates.iter().any(|c| c == name),
            "{name} is linked by the core: {crates:?}"
        );
    }
    assert!(
        !crates.iter().any(|c| c == "wb-cli"),
        "the binary is not in the core: {crates:?}"
    );
    assert!(s.watch.iter().any(|w| w.ends_with("crates/wb-wasm/src")));
}

fn candidate(build: &'static str, stamp: Option<&str>, age_secs: u64) -> Candidate {
    Candidate {
        path: PathBuf::from(build),
        build,
        stamp: stamp.map(str::to_owned),
        modified: std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 - age_secs),
    }
}

#[test]
fn the_newest_core_with_the_current_stamp_is_embedded() {
    let both = [
        candidate("wasm-dev", Some("now"), 50),
        candidate("release", Some("now"), 10),
    ];
    assert_eq!(pick(&both, "now"), Pick::Fresh(1));
    let release_older = [
        candidate("wasm-dev", Some("now"), 10),
        candidate("release", Some("now"), 50),
    ];
    assert_eq!(pick(&release_older, "now"), Pick::Fresh(0));
}

#[test]
fn a_newer_core_built_from_other_sources_never_wins_over_an_older_current_one() {
    let c = [
        candidate("wasm-dev", Some("old"), 1),
        candidate("release", Some("now"), 500),
    ];
    assert_eq!(pick(&c, "now"), Pick::Fresh(1));
}

#[test]
fn cores_none_of_which_is_current_are_stale_and_one_with_no_stamp_is_stale_too() {
    let c = [candidate("wasm-dev", Some("old"), 50), candidate("release", None, 10)];
    assert_eq!(
        pick(&c, "now"),
        Pick::Stale(1),
        "the newest, for a debug build to warn about"
    );
    assert_eq!(pick(&[candidate("release", Some("old"), 5)], "now"), Pick::Stale(0));
}

#[test]
fn no_candidate_is_no_core() {
    assert_eq!(pick(&[], "now"), Pick::Nothing);
}

/// A wasm module of the given custom sections, each `(name, payload)`, after a type section.
fn module(sections: &[(&str, &[u8])]) -> Vec<u8> {
    let mut m = b"\0asm\x01\0\0\0".to_vec();
    m.extend([1, 1, 0]); // a type section with zero types
    for (name, payload) in sections {
        let mut body = vec![name.len() as u8];
        body.extend(name.as_bytes());
        body.extend(*payload);
        m.push(0);
        m.push(body.len() as u8);
        m.extend(body);
    }
    m
}

#[test]
fn a_modules_stamp_is_read_from_its_custom_section() {
    let m = module(&[("name", b"xx"), (STAMP_SECTION, b"0123456789abcdef"), ("later", b"y")]);
    assert_eq!(module_stamp(&m).as_deref(), Some("0123456789abcdef"));
}

#[test]
fn a_module_with_no_stamp_or_no_module_has_none() {
    assert_eq!(module_stamp(&module(&[("name", b"xx")])), None);
    assert_eq!(module_stamp(b"not wasm at all"), None);
    assert_eq!(module_stamp(b""), None);
    let mut cut = module(&[(STAMP_SECTION, b"0123456789abcdef")]);
    cut.truncate(cut.len() - 3);
    assert_eq!(module_stamp(&cut), None, "a cut section is no stamp");
}

#[test]
fn every_way_to_write_a_path_dependency_is_followed() {
    for (name, manifest) in [
        ("inline", "[dependencies]\nfoo = { path = \"../foo\" }\n"),
        ("no spaces", "[dependencies]\nfoo = { path=\"../foo\" }\n"),
        ("single quotes", "[dependencies]\nfoo = { path = '../foo' }\n"),
        ("dotted", "[dependencies]\nfoo.path = \"../foo\"\n"),
        ("table", "[dependencies.foo]\npath = \"../foo\"\n"),
        (
            "target",
            "[target.'cfg(unix)'.dependencies]\nfoo = { path = \"../foo\" }\n",
        ),
        (
            "target table",
            "[target.'cfg(unix)'.dependencies.foo]\npath = \"../foo\"\n",
        ),
        ("build", "[build-dependencies]\nfoo = { path = \"../foo\" }\n"),
        (
            "renamed",
            "[dependencies]\nbar = { package = \"foo\", path = \"../foo\" }\n",
        ),
        ("header comment", "[dependencies] # x\nfoo = { path = \"../foo\" }\n"),
        ("trailing slash", "[dependencies]\nfoo = { path = \"../foo/\" }\n"),
        ("own line", "[dependencies]\nfoo = {\n path = \"../foo\",\n}\n"),
    ] {
        assert_eq!(path_dependencies(manifest), ["foo"], "{name}");
    }
    for (name, manifest) in [
        ("dev", "[dev-dependencies]\nfoo = { path = \"../foo\" }\n"),
        (
            "target dev",
            "[target.'cfg(unix)'.dev-dependencies]\nfoo = { path = \"../foo\" }\n",
        ),
        ("elsewhere", "[package]\nname = \"x\"\n[[bin]]\npath = \"../foo\"\n"),
        ("comment", "[dependencies]\n# foo = { path = \"../foo\" }\n"),
    ] {
        assert!(path_dependencies(manifest).is_empty(), "{name}");
    }
}

#[test]
#[should_panic(expected = "workspace = true")]
fn a_workspace_dependency_is_refused_not_skipped() {
    path_dependencies("[dependencies]\nfoo.workspace = true\n");
}

#[test]
#[should_panic(expected = "cannot follow the path dependency")]
fn a_path_that_is_no_sibling_crate_is_refused_not_guessed() {
    path_dependencies("[dependencies]\nfoo = { path = \"../../vendor/foo\" }\n");
}

#[test]
fn a_crate_linked_through_a_target_table_is_in_the_stamp() {
    let root = repo("target-table");
    put(
        &root,
        "crates/wb-core/Cargo.toml",
        "[dependencies]\nwb-base = { path = \"../wb-base\" }\n[target.'cfg(unix)'.dependencies.wb-extra]\npath = \"../wb-extra\"\n",
    );
    put(&root, "crates/wb-extra/Cargo.toml", "[dependencies]\n");
    put(&root, "crates/wb-extra/src/lib.rs", "// extra\n");
    let before = stamp(&root);
    put(&root, "crates/wb-extra/src/lib.rs", "// extra, edited\n");
    assert_ne!(before, stamp(&root));
}

const WORKSPACE: &str = "[workspace]\nmembers = [\n    \"crates/a\",\n]\n[profile.release]\nopt-level = 2\n";

#[test]
fn the_compiler_its_flags_and_the_profile_are_in_the_stamp_but_the_member_list_is_not() {
    for (rel, text) in [
        ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.0\"\n"),
        (
            ".cargo/config.toml",
            "[target.wasm32-unknown-unknown]\nrustflags = []\n",
        ),
        ("Cargo.toml", &WORKSPACE.replace("opt-level = 2", "opt-level = 3")),
    ] {
        let root = repo("config");
        put(&root, "Cargo.toml", WORKSPACE);
        let before = stamp(&root);
        put(&root, rel, text);
        assert_ne!(before, stamp(&root), "an edit to {rel} left the stamp as it was");
    }
    let root = repo("members");
    put(&root, "Cargo.toml", WORKSPACE);
    let before = stamp(&root);
    put(
        &root,
        "Cargo.toml",
        &WORKSPACE.replace("\"crates/a\",\n", "\"crates/a\",\n    \"crates/b\",\n"),
    );
    assert_eq!(before, stamp(&root), "a new workspace member is no change to the core");
}

#[test]
fn documents_beside_the_embedded_files_are_no_change_to_the_core() {
    for (rel, text) in [
        ("web/README.md", "# page notes\n"),
        ("guide/README.md", "# editors\n"),
        ("guide/skeleton/program.bench", "// skeleton\n"),
        ("kit/bench/packages/view/wb-package.json", "{}\n"),
    ] {
        let root = repo("noise");
        let before = stamp(&root);
        put(&root, rel, text);
        assert_eq!(before, stamp(&root), "an edit to {rel} changed the stamp");
    }
}

/// A file a linked crate embeds from outside the crates is covered by the stamp, so a new `include_str!` of some other
/// folder fails here, not in a stale core.
#[test]
fn every_file_a_linked_crate_embeds_from_outside_the_crates_is_covered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("root");
    let mut sources = Vec::new();
    for name in linked_crates(&root) {
        files_under(&root.join("crates").join(name).join("src"), &mut sources);
    }
    let mut checked = 0;
    for file in sources.iter().filter(|f| f.extension().is_some_and(|e| e == "rs")) {
        let text = fs::read_to_string(file).expect("read");
        for call in ["include_str!(\"", "include_bytes!(\""] {
            for part in text.split(call).skip(1) {
                let rel = part.split('"').next().expect("literal");
                let mut clean = PathBuf::new();
                for c in file.parent().expect("dir").join(rel).components() {
                    match c {
                        std::path::Component::ParentDir => {
                            clean.pop();
                        }
                        c => clean.push(c),
                    }
                }
                let Ok(under) = clean.strip_prefix(&root) else { continue };
                if under.starts_with("crates") {
                    continue;
                }
                checked += 1;
                let under = under.to_string_lossy().replace('\\', "/");
                let covered = EMBEDDED_OUTSIDE
                    .iter()
                    .any(|c| under == *c || under.starts_with(&format!("{c}/")));
                assert!(
                    covered,
                    "{} embeds {under}, which the stamp does not cover",
                    file.display()
                );
            }
        }
    }
    assert!(checked >= 5, "the scan found the embeds ({checked})");
}
