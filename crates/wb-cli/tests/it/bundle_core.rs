//! `wb bundle` and the wasm core the binary holds: no `--wasm` needed, the version, and the size tripwire.
//!
//! These need a `wb` built after the core: `cargo build --release --target wasm32-unknown-unknown -p wb-wasm` (the
//! pre-commit hook builds the `wasm-dev` one first), then `cargo build -p wb-cli`. A `wb` with no core fails here
//! with that instruction; nothing skips.

use std::path::Path;
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn scratch(name: &str, bytes: &[u8]) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-bundle-core-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, bytes).expect("write");
    p.to_string_lossy().into_owned()
}

/// The text of the inlined core: the page holds it in `<script id="wb-wasm">`.
fn inlined_core(html: &str) -> &str {
    let start = html.find("id=\"wb-wasm\"").expect("the core is inlined");
    let start = start + html[start..].find('>').expect("tag end") + 1;
    &html[start..start + html[start..].find("</script>").expect("closed")]
}

const NO_CORE: &str = "this `wb` was built without the wasm core: build it first with `cargo build --release --target wasm32-unknown-unknown -p wb-wasm` (or the hook's `--profile wasm-dev`), then rebuild wb-cli";

fn require_core() {
    let text = out(&wb(&["--version"]));
    assert!(
        text.contains("core: ") && !text.contains("core: none"),
        "{NO_CORE}; `wb --version` said {text:?}"
    );
}

#[test]
fn bundle_needs_no_wasm_flag_because_the_binary_holds_the_core() {
    require_core();
    let doc = scratch("embedded.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let page = scratch("embedded.html", b"stale");
    let o = wb(&["bundle", &doc, "--out", &page]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    let core = inlined_core(&html);
    assert!(
        core.len() > 1_000_000,
        "the real core, not a stub: {} characters",
        core.len()
    );
    assert!(html.contains("fn one() -> int { return 1 }"));
}

#[test]
fn an_explicit_wasm_wins_over_the_embedded_core() {
    let wasm = scratch("override.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let doc = scratch("override.bench", b"bench 1\n");
    let page = scratch("override.html", b"");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(
        inlined_core(&std::fs::read_to_string(&page).expect("page")),
        "AGFzbQEAAAA="
    );
}

#[test]
fn version_names_the_wb_and_the_core_it_holds() {
    let o = wb(&["--version"]);
    assert_eq!(code(&o), 0);
    let text = out(&o);
    assert!(
        text.starts_with(&format!("wb {}\n", env!("CARGO_PKG_VERSION"))),
        "{text}"
    );
    assert!(text.contains("core: "), "{text}");
    assert_eq!(out(&wb(&["-V"])), text);
    assert_eq!(out(&wb(&["version"])), text);
}

/// A bundled page must stay far under the 16 MiB a published artifact may hold (the core is nearly all of it): this
/// fails at 12 MiB, so the cap is never found out by a failed publish. A feature that grows the core past it needs the
/// core compressed or something cut, not this limit raised.
///
/// The fast suite embeds the `wasm-dev` core (the hook builds it: release code without LTO, with names kept, 11 MB
/// against the release core's 7 MB), whose page is over 12 MiB by its profile, not by growth; there the test holds
/// the page to the core plus a small overhead (the page's own code and documents), so growth outside the core still
/// trips it. A release or custom core is held to the 12 MiB itself. Once the core is inlined gzipped, one limit serves.
#[test]
fn a_bundled_page_stays_under_twelve_mib() {
    require_core();
    let version = out(&wb(&["--version"]));
    let core_bytes: usize = version
        .split('(')
        .nth(1)
        .and_then(|r| r.split(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("wb --version names the core's size: core: <build> (<n> bytes)");
    let doc = scratch("tripwire.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let page = scratch("tripwire.html", b"");
    let o = wb(&["bundle", &doc, "--out", &page]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let size = std::fs::metadata(&page).expect("page").len() as usize;
    const MIB: usize = 1024 * 1024;
    if version.contains("core: wasm-dev") {
        let overhead = size - core_bytes.div_ceil(3) * 4;
        assert!(
            overhead < MIB,
            "the page is {overhead} bytes more than its core's base64: the page's own code and documents grew"
        );
    } else {
        assert!(
            size <= 12 * MIB,
            "the bundled page is {size} bytes, over 12 MiB; published artifacts are capped at 16 MiB"
        );
    }
}

/// The page a `wb` with no `--wasm` writes boots in WebKit: the editor appears and the console has no error. Needs
/// `sleepy` on the PATH (and, in a sandboxed session, the sandbox off); it fails, not skips, without it.
#[test]
#[ignore = "prerelease"]
fn the_page_written_with_no_wasm_flag_loads_clean_in_headless_webkit() {
    require_core();
    let doc = scratch("webkit.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let page = scratch("webkit.html", b"");
    assert_eq!(code(&wb(&["bundle", &doc, "--out", &page])), 0);
    let url = format!("file://{page}");
    let o = Command::new("sleepy")
        .args(["load", &url, "--wait-for", "textarea", "--budget", "30000"])
        .output()
        .expect("`sleepy` is on the PATH (headless WebKit); run with the Bash sandbox off");
    assert_eq!(code(&o), 0, "the editor did not appear: {}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("\"consoleErrorCount\" : 0"),
        "the page logged errors: {}",
        out(&o)
    );
}
