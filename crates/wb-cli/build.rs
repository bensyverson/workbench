//! Finds the page's wasm core so `wb` can embed it: `wb bundle` then needs no `--wasm`.
//!
//! The core is a separate build (`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`) that must come
//! first: nothing makes cargo build it before this crate (`scripts/release-wb/build.sh` does both, in order). A release
//! `wb` embeds the release core; a debug `wb` takes the newest of the `wasm-dev` one the pre-commit hook builds and the
//! release one. `WB_CORE_WASM=<path>` names a core of any build.
//!
//! A core carries a stamp of the sources it was built from (`crates/core-stamp.rs`, shared with wb-wasm's build script).
//! Only a core stamped with this tree's sources is embedded: a debug build with none warns and embeds the newest
//! anyway; a release build fails, naming the command that rebuilds the core. With no core found at all, `wb` is built
//! without one and says so when `wb bundle` runs without `--wasm`.

include!("../core-stamp.rs");

const TRIPLE: &str = "wasm32-unknown-unknown";
const FILE: &str = "wb_wasm.wasm";

fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    // cargo marks its target directory, wherever it is, with CACHEDIR.TAG; a `--target <triple>` build marks
    // `target/<triple>/` too, so the outermost mark is the directory the core was built into
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    if let Some(dir) = out.ancestors().filter(|d| d.join("CACHEDIR.TAG").exists()).last() {
        return dir.to_path_buf();
    }
    Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../target")
}

/// The cores this build may embed, in the order the profile prefers them.
fn wanted(target: &Path, release_profile: bool) -> Vec<(PathBuf, &'static str)> {
    let release = target.join(TRIPLE).join("release").join(FILE);
    if let Some(p) = std::env::var_os("WB_CORE_WASM") {
        vec![(PathBuf::from(p), "custom")]
    } else if release_profile {
        vec![(release, "release")]
    } else {
        vec![
            (target.join(TRIPLE).join("wasm-dev").join(FILE), "wasm-dev"),
            (release, "release"),
        ]
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=WB_CORE_WASM");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../core-stamp.rs");
    let root = Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../..");
    let sources = source_stamp(&root);
    // a source change reruns this, so the comparison below is made against the sources as they are
    for path in &sources.watch {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let release_profile = std::env::var("PROFILE").as_deref() == Ok("release");
    let target = target_dir();
    let wanted = wanted(&target, release_profile);
    // A file that is not there yet is watched through the nearest folder that is, so building the core later reruns this.
    for (path, _) in &wanted {
        if let Some(w) = path.ancestors().find(|a| a.exists()) {
            println!("cargo:rerun-if-changed={}", w.display());
        }
    }
    let looked = wanted
        .iter()
        .map(|(p, _)| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let mut candidates: Vec<Candidate> = Vec::new();
    for (path, build) in wanted {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        // A zero-byte or foreign file would otherwise become the core of every page this `wb` writes.
        assert!(
            bytes.starts_with(b"\0asm"),
            "wb-cli: {} is not a wasm module (empty, unreadable or another file); rebuild the core or fix WB_CORE_WASM",
            path.display()
        );
        let modified = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        candidates.push(Candidate {
            stamp: module_stamp(&bytes),
            path,
            build,
            modified,
        });
    }
    let chosen = match pick(&candidates, &sources.hex) {
        Pick::Fresh(i) => Some(&candidates[i]),
        Pick::Stale(i) => {
            let c = &candidates[i];
            let rebuild = format!(
                "the core at {} was built from other sources than this wb's (its stamp is {}, the sources' is {}): rebuild it with `cargo build --release --target {TRIPLE} -p wb-wasm` and then wb-cli (`scripts/release-wb/build.sh` does both)",
                c.path.display(),
                c.stamp.as_deref().unwrap_or("missing"),
                sources.hex
            );
            assert!(!release_profile, "wb-cli: {rebuild}");
            println!("cargo:warning=wb-cli: {rebuild}; embedding it anyway (a debug build)");
            Some(c)
        }
        Pick::Nothing => None,
    };
    let source = match chosen {
        Some(f) => {
            let path = f.path.canonicalize().unwrap_or_else(|_| f.path.clone());
            format!(
                "pub const EMBEDDED: Option<Embedded> = Some(Embedded {{ build: {:?}, bytes: include_bytes!({:?}) }});\n",
                f.build,
                path.display().to_string()
            )
        }
        None => {
            println!(
                "cargo:warning=wb-cli: no wasm core found (looked for {looked}); `wb bundle` will need --wasm. Build the core first: cargo build --release --target {TRIPLE} -p wb-wasm, then rebuild wb-cli."
            );
            "pub const EMBEDDED: Option<Embedded> = None;\n".to_owned()
        }
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("embedded_core.rs");
    std::fs::write(out, source).expect("write embedded_core.rs");
}
