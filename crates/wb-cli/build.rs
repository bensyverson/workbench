//! Finds the page's wasm core so `wb` can embed it: `wb bundle` then needs no `--wasm`.
//!
//! The core is a separate build (`cargo build --release --target wasm32-unknown-unknown -p wb-wasm`) that must come
//! first: nothing makes cargo build it before this crate. A release `wb` embeds the release core; a debug `wb` prefers
//! the `wasm-dev` one the pre-commit hook builds. `WB_CORE_WASM=<path>` names a core of any build. With none found,
//! `wb` is built without a core and says so when `wb bundle` runs without `--wasm`.

use std::path::{Path, PathBuf};

const TRIPLE: &str = "wasm32-unknown-unknown";
const FILE: &str = "wb_wasm.wasm";

/// The build the file came from, as `wb --version` names it.
struct Found {
    path: PathBuf,
    build: &'static str,
}

fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    // cargo marks its target directory, wherever it is, with CACHEDIR.TAG
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    for dir in out.ancestors() {
        if dir.join("CACHEDIR.TAG").exists() {
            return dir.to_path_buf();
        }
    }
    Path::new(&std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("../../target")
}

fn main() {
    println!("cargo:rerun-if-env-changed=WB_CORE_WASM");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    let target = target_dir();
    let release = target.join(TRIPLE).join("release").join(FILE);
    let dev = target.join(TRIPLE).join("wasm-dev").join(FILE);
    let mut candidates: Vec<Found> = Vec::new();
    if let Some(p) = std::env::var_os("WB_CORE_WASM") {
        candidates.push(Found {
            path: PathBuf::from(p),
            build: "custom",
        });
    } else if std::env::var("PROFILE").as_deref() == Ok("release") {
        candidates.push(Found {
            path: release.clone(),
            build: "release",
        });
    } else {
        candidates.push(Found {
            path: dev,
            build: "wasm-dev",
        });
        candidates.push(Found {
            path: release.clone(),
            build: "release",
        });
    }
    let found = candidates.iter().find(|c| c.path.is_file());
    // A file that is not there yet is watched through the nearest folder that is, so building the core later reruns this.
    for c in &candidates {
        let watched = c.path.ancestors().find(|a| a.exists());
        if let Some(w) = watched {
            println!("cargo:rerun-if-changed={}", w.display());
        }
    }
    let source = match found {
        Some(f) => {
            // A zero-byte or foreign file would otherwise become the core of every page this `wb` writes.
            let head = std::fs::read(&f.path).map(|b| b.starts_with(b"\0asm")).unwrap_or(false);
            assert!(
                head,
                "wb-cli: {} is not a wasm module (empty, unreadable or another file); rebuild the core or fix WB_CORE_WASM",
                f.path.display()
            );
            let path = f.path.canonicalize().unwrap_or_else(|_| f.path.clone());
            format!(
                "pub const EMBEDDED: Option<Embedded> = Some(Embedded {{ build: {:?}, bytes: include_bytes!({:?}) }});\n",
                f.build,
                path.display().to_string()
            )
        }
        None => {
            println!(
                "cargo:warning=wb-cli: no wasm core found (looked for {}); `wb bundle` will need --wasm. Build the core first: cargo build --release --target {TRIPLE} -p wb-wasm, then rebuild wb-cli.",
                candidates
                    .iter()
                    .map(|c| c.path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            "pub const EMBEDDED: Option<Embedded> = None;\n".to_owned()
        }
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("embedded_core.rs");
    std::fs::write(out, source).expect("write embedded_core.rs");
}
