//! The core's source stamp: what `build.rs` computed is what the shared hash gives over the repository, and a built
//! core carries a stamp in its custom section. The hash and the reader are `crates/core-stamp.rs`, which wb-cli's build
//! script includes too.

include!("../../../core-stamp.rs");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_stamp_a_build_wrote_is_the_hash_of_the_sources_now() {
    assert_eq!(wb_wasm::stamp::STAMP, source_stamp(&root()).hex);
}

/// The wasm-dev core, which the pre-commit hook builds before the tests, carries the section. Skips when it is not built
/// (a clean checkout). Not the release core: a leftover one in `target/` may predate the stamp, and wb-cli's build
/// script, not this test, is what refuses a stale core.
#[test]
fn a_built_core_carries_a_stamp_in_its_custom_section() {
    for profile in ["wasm-dev"] {
        let path = root()
            .join("target/wasm32-unknown-unknown")
            .join(profile)
            .join("wb_wasm.wasm");
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let stamp = module_stamp(&bytes)
            .unwrap_or_else(|| panic!("{} has no {STAMP_SECTION} section: rebuild the core", path.display()));
        assert_eq!(stamp.len(), 16, "{stamp}");
        assert!(stamp.bytes().all(|b| b.is_ascii_hexdigit()), "{stamp}");
    }
}
