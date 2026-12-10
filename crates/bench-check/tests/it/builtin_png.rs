//! `use png` is the kit's own package, built in like `view` and `shade` (`[wb.kit-package]`): it resolves with no folder,
//! from the five files `bench/packages/png/` lists, and a folder of that name holding other text is refused (A078).

use crate::common;

use bench_check::*;
use common::*;
use std::path::PathBuf;

const PROGRAM: &str = "bench 1\nuse png { decode, encode, Image }\nfile photo: Bytes = \"photo.png\"\n\
fn size() -> int fails { let p = try decode(photo)\n return p.width * p.height }\n\
fn roundtrip() -> Bytes fails { let p = try decode(photo)\n return try encode(p) }\n\
fn blank() -> Image { return Image(width: 0, height: 0, rgba: Bytes(count: 0)) }\n";

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bench/packages/png")
}

/// The package as its folder holds it: the manifest's modules, in its order, with their text.
fn on_disk() -> Vec<(String, String)> {
    let manifest = std::fs::read_to_string(folder().join("wb-package.json")).expect("the manifest");
    let json = wb_base::parse(&manifest).expect("JSON");
    json.get("modules")
        .and_then(|m| m.as_array())
        .expect("modules")
        .iter()
        .map(|m| {
            let path = m.as_str().expect("a path").to_owned();
            let text = std::fs::read_to_string(folder().join(&path)).expect("a module");
            (path, text)
        })
        .collect()
}

fn held(files: &[(String, String)]) -> MemorySources {
    let list: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    MemorySources::new().with_package_files("png", &list)
}

#[test]
fn use_png_resolves_with_no_folder() {
    let c = check(
        "main.bench",
        PROGRAM,
        &MemorySources::new().with_data_file("photo.png", &[0x89, b'P']),
    );
    assert!(c.ok(), "{}", describe(&c));
    assert!(is_builtin_package("png"));
}

#[test]
fn a_folder_holding_the_kits_own_five_files_is_no_conflict() {
    let files = on_disk();
    assert_eq!(
        files.len(),
        5,
        "png is five files: {:?}",
        files.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
    let m = held(&files).with_data_file("photo.png", &[0x89, b'P']);
    let c = check("main.bench", PROGRAM, &m);
    assert!(c.ok(), "{}", describe(&c));
}

#[test]
fn a_folder_of_that_name_with_other_text_is_refused() {
    let mut files = on_disk();
    files[2].1.push_str("\nexport let EXTRA: int = 1\n");
    let m = held(&files).with_data_file("photo.png", &[0x89, b'P']);
    let c = check("main.bench", PROGRAM, &m);
    assert!(
        c.diagnostics
            .iter()
            .any(|d| d.diagnostic.code == codes::BUILTIN_PACKAGE),
        "{}",
        describe(&c)
    );
    let mut fewer = on_disk();
    fewer.pop();
    let c = check(
        "main.bench",
        PROGRAM,
        &held(&fewer).with_data_file("photo.png", &[0x89, b'P']),
    );
    assert!(
        c.diagnostics
            .iter()
            .any(|d| d.diagnostic.code == codes::BUILTIN_PACKAGE),
        "a folder with a file fewer is not the kit's: {}",
        describe(&c)
    );
}

#[test]
fn the_package_a_program_gets_is_the_five_files_each_under_its_own_name() {
    let c = check(
        "main.bench",
        PROGRAM,
        &MemorySources::new().with_data_file("photo.png", &[0x89, b'P']),
    );
    let mut paths: Vec<&str> = c
        .files
        .iter()
        .filter(|f| f.pkg.as_deref() == Some("png"))
        .map(|f| f.path.as_str())
        .collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "checksum.bench",
            "decode.bench",
            "deflate.bench",
            "encode.bench",
            "inflate.bench"
        ]
    );
}
