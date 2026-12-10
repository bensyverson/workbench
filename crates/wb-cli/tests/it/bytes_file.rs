//! `file <c>: Bytes = "<path>"` (`[file.bytes]`): the file's raw bytes, whatever they are, give the
//! same value headless (`wb bench run`, on every engine) and through the page core's run path
//! (`wb_core::run`, the function the page's runs call, over sources that hold the same bytes).

use std::path::PathBuf;
use std::process::{Command, Output};
use wb_base::Value;
use wb_core::result::Outcome;

const WB: &str = env!("CARGO_BIN_EXE_wb");

const PROGRAM: &str = "bench 1\nfile blob: Bytes = \"data/blob.bin\"\n\
fn all() -> Bytes { return blob }\n\
fn sums() -> (int, u32, int) { return (blob.count, blob.u32le(0), int(blob[blob.count - 1])) }\n";

/// A fresh folder with `m.bench` and the file `data/blob.bin`; the path of `m.bench`.
fn folder(name: &str, blob: &[u8]) -> String {
    let dir: PathBuf = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-bytes-file-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).expect("mkdir");
    std::fs::write(dir.join("m.bench"), PROGRAM).expect("write");
    std::fs::write(dir.join("data/blob.bin"), blob).expect("write");
    dir.join("m.bench").to_string_lossy().into_owned()
}

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}

fn headless(m: &str, function: &str, engine: &str) -> String {
    let o = wb(&["bench", "run", m, function, "--engine", engine]);
    assert!(
        o.status.success(),
        "{engine} {function}: {}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8(o.stdout).expect("UTF-8").trim().to_string()
}

/// What the page's run path gives for `function` over sources holding the same file.
fn in_the_page(blob: &[u8], function: &str) -> String {
    let sources = bench_check::MemorySources::new().with_data_file("data/blob.bin", blob);
    match wb_core::run::run_function_in("m.bench", PROGRAM, function, &sources, None) {
        Outcome::Value(v) => wb_base::canonical(&v),
        other => panic!("{function}: {other:?}"),
    }
}

fn norm(text: &str) -> String {
    wb_base::canonical(&wb_base::parse(text).expect("JSON"))
}

#[test]
fn every_byte_value_reads_alike_headless_on_every_engine_and_in_the_page() {
    let blob: Vec<u8> = (0..=255u8).chain([0x80, 0xff, 0xfe, 0, 7]).collect();
    let m = folder("all-values", &blob);
    let want = Value::Array(blob.iter().map(|b| Value::Number(f64::from(*b))).collect());
    for engine in ["tree", "ir", "lir", "wasm"] {
        assert_eq!(
            norm(&headless(&m, "all", engine)),
            wb_base::canonical(&want),
            "{engine}"
        );
        assert_eq!(
            norm(&headless(&m, "sums", engine)),
            norm(&in_the_page(&blob, "sums")),
            "{engine} sums"
        );
    }
    assert_eq!(in_the_page(&blob, "all"), wb_base::canonical(&want));
}

#[test]
fn text_that_is_not_ascii_is_bytes_too() {
    // A CSV with multi-byte text, as the CSV explorer reads it: the bytes, not code points.
    let csv = "id,name\n1,Ada Löwe\n2,日本語\n".as_bytes();
    let m = folder("csv", csv);
    let page = in_the_page(csv, "sums");
    for engine in ["tree", "wasm"] {
        assert_eq!(norm(&headless(&m, "sums", engine)), norm(&page), "{engine}");
    }
    assert!(page.starts_with(&format!("[{},", csv.len())), "{page}");
}

#[test]
fn an_empty_file_is_empty_bytes_and_a_missing_one_is_refused() {
    let m = folder("empty", &[]);
    assert_eq!(norm(&headless(&m, "all", "tree")), "[]");
    let dir = std::path::Path::new(&m).parent().expect("dir").to_path_buf();
    std::fs::remove_file(dir.join("data/blob.bin")).expect("rm");
    let o = wb(&["bench", "run", &m, "all"]);
    assert!(!o.status.success());
}
