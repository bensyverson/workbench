//! Stamps the core with a hash of the sources it is built from (`src/stamp.rs` writes it into the module), so
//! `wb-cli`'s build script can tell a core older than the sources it ships with. The hash is `crates/core-stamp.rs`,
//! the one function both build scripts include.

include!("../core-stamp.rs");

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..");
    let stamp = source_stamp(&root);
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../core-stamp.rs");
    for path in &stamp.watch {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("core_stamp.txt");
    std::fs::write(out, stamp.hex).expect("write core_stamp.txt");
}
