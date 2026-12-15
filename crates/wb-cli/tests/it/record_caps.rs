//! The record a played run writes never grows past the caps it is read under (N028, bench/HOST.md
//! [host.blob-cap]): `wb play --record` and `wb bench play --record` write the run's record as text with no cap
//! check of their own (`to_text`, not the `file_text` that refuses blobs over a cap), so these tests pin what a
//! reader of the default caps would demand: the record the CLI wrote reads back under them, and the blobs it holds
//! — whatever they are; today the CLI never fills the blob store, so a played record holds none — are each within
//! one blob's cap and together within the record's. A writer that ever holds a blob past a cap fails here.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use wb_base::{Value, base64, json};
use wb_run::blobs::{MAX_BLOB_BYTES, MAX_RECORD_BLOB_BYTES};
use wb_run::{RunRecord, WorkbenchRecord};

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
fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-record-caps").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read_dir") {
        let e = e.expect("entry");
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), &dest).expect("copy");
        }
    }
}

/// The camera workbench beside its two packages, in a fresh folder (the pattern review56f_probes keeps): the entry
/// file's path, and the folder.
fn camera(test: &str) -> (String, PathBuf) {
    let dir = dir(test);
    let file = "crates/bench-check/tests/fixtures/workbench/camera/camera.bench";
    std::fs::copy(repo(file), dir.join("camera.bench")).expect("copy entry");
    for p in ["lensbench", "scene"] {
        copy_dir(
            &repo(&format!("scripts/bench-wb-dogfood/kits/camera/packages/{p}")),
            &dir.join("packages").join(p),
        );
    }
    (dir.join("camera.bench").to_string_lossy().into_owned(), dir)
}

/// A record file's blobs, judged against the caps a record is read under: each within one blob's cap, all together
/// within the record's.
fn assert_blobs_within_caps(record: &str, at: &str) {
    let j = json::parse(record).unwrap_or_else(|e| panic!("{at}: the record is not JSON: {e:?}"));
    let Some(blobs) = j.get("blobs").filter(|b| !matches!(b, Value::Null)) else {
        return;
    };
    let Value::Object(fields) = blobs else {
        panic!("{at}: $.blobs is not an object");
    };
    let mut total = 0u64;
    for (hash, v) in fields.iter() {
        let text = v.as_str().unwrap_or_else(|| panic!("{at}: $.blobs.{hash} is not text"));
        let bytes = base64::decode(text).unwrap_or_else(|| panic!("{at}: $.blobs.{hash} is not base64 text"));
        let size = bytes.len() as u64;
        assert!(
            size <= MAX_BLOB_BYTES,
            "{at}: a blob of {size} bytes is over the cap of {MAX_BLOB_BYTES} for one blob"
        );
        total += size;
    }
    assert!(
        total <= MAX_RECORD_BLOB_BYTES,
        "{at}: {total} bytes of blobs are over the cap of {MAX_RECORD_BLOB_BYTES} for a record's blobs"
    );
}

/// `wb bench play --record`: the record of a played Program reads back under the caps a record is read under, and
/// replays through the CLI (whose read enforces them).
#[test]
fn a_bench_played_record_never_grows_past_the_caps_it_is_read_under() {
    let d = dir("program");
    let src = r#"bench 1
record S { xs: [int] = [int]() }
pub builder B { n: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B) { st.xs.push(1) }
}
pub let b = B()
"#;
    let file = d.join("main.bench");
    std::fs::write(&file, src).expect("write program");
    let rec = d.join("run.json");
    let o = wb(&[
        "bench",
        "play",
        &file.to_string_lossy(),
        "--program",
        "b",
        "--until",
        "2",
        "--record",
        &rec.to_string_lossy(),
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let text = std::fs::read_to_string(&rec).expect("record written");
    // today the CLI never fills the blob store, so a played record holds none; a record that ever grows blobs stays
    // within the caps, which is what this test pins
    assert_blobs_within_caps(&text, "wb bench play --record");
    let j = json::parse(&text).expect("the record is JSON");
    assert!(
        RunRecord::from_json(&j).is_ok(),
        "the record a play wrote does not read back under the default caps"
    );
    let replay = wb(&[
        "bench",
        "play",
        &file.to_string_lossy(),
        "--replay",
        &rec.to_string_lossy(),
    ]);
    assert_eq!(code(&replay), 0, "{}", all(&replay));
}

/// `wb play --record`: the record of a played workbench reads back under the caps a record is read under, and
/// replays through the CLI (whose read enforces them).
#[test]
fn a_played_workbench_record_never_grows_past_the_caps_it_is_read_under() {
    let (file, dir) = camera("workbench");
    let rec = dir.join("run.json");
    let o = wb(&["play", &file, "--record", &rec.to_string_lossy()]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let text = std::fs::read_to_string(&rec).expect("record written");
    assert_blobs_within_caps(&text, "wb play --record");
    let j = json::parse(&text).expect("the record is JSON");
    assert!(
        WorkbenchRecord::from_json(&j).is_ok(),
        "the record a play wrote does not read back under the default caps"
    );
    let replay = wb(&["play", &file, "--replay", &rec.to_string_lossy()]);
    assert_eq!(code(&replay), 0, "{}", all(&replay));
}
