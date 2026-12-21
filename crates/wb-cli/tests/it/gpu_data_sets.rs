//! `wb gpu --json` over param sets that change how many rows a data texture takes: one program and one `table`,
//! with each set's words saying their own rows, which is what the parity page draws.

use std::path::{Path, PathBuf};
use std::process::Command;
use wb_abi::GpuTable;
use wb_base::{Value, parse};

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// The data parity case with its samples' count a param `n`, held in `max 20000` (three rows).
fn setup(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-gpu-tests").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("packages/view")).expect("mkdir");
    for e in std::fs::read_dir(here("../../bench/packages/view")).expect("view") {
        let e = e.expect("entry");
        if e.path().is_file() {
            std::fs::copy(e.path(), dir.join("packages/view").join(e.file_name())).expect("copy");
        }
    }
    let mut text = std::fs::read_to_string(here("../../bench/examples/data-gpu.bench")).expect("read");
    for (from, to) in [
        ("gain: Param<f64>,", "gain: Param<f64>,\n  n: Param<f64>,"),
        (
            "fn samples() -> [f32 max 1000] {\n  var out: [f32 max 1000] = []\n  for k in 0 ..< 1000 {",
            "fn samples(n: int) -> [f32 max 20000] {\n  var out: [f32 max 20000] = []\n  for k in 0 ..< n {",
        ),
        (
            ".gain(param(1.0, in: 0.5...2.0))",
            ".gain(param(1.0, in: 0.5...2.0))\n  .n(param(100.0, in: 0.0...20000.0))",
        ),
        ("let ys = samples()", "let ys = samples(int(p.n.value))"),
        (
            "if f32(i) / 1000.0 <= uv.x && uv.x < f32(i + 1) / 1000.0 {",
            "if f32(i) <= uv.x * f32(ys.count) {",
        ),
    ] {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(dir.join("data.bench"), text).expect("write");
    dir
}

#[test]
fn every_sets_words_fit_the_table_they_are_drawn_with() {
    let dir = setup("data-sets");
    for order in [["n=100", "n=19000"], ["n=19000", "n=100"]] {
        let o = Command::new(env!("CARGO_BIN_EXE_wb"))
            .current_dir(&dir)
            .args(["gpu", "data.bench", "--grid", "4", "--json"])
            .args(["--set", order[0], "--set", order[1]])
            .output()
            .expect("run wb");
        let out = String::from_utf8_lossy(&o.stdout);
        assert_eq!(o.status.code(), Some(0), "{out}{}", String::from_utf8_lossy(&o.stderr));
        let v = parse(&out).expect("json");
        let table = |at: &Value| {
            let hex = at.get("table").and_then(Value::as_str)?;
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
                .collect();
            Some(GpuTable::decode(&bytes).expect("table"))
        };
        for (i, set) in v.get("sets").unwrap().as_array().unwrap().iter().enumerate() {
            let t = table(&v).expect("a table");
            let words: Vec<u32> = set
                .get("words")
                .and_then(Value::as_array)
                .expect("words")
                .iter()
                .map(|w| w.as_f64().expect("a word") as u32)
                .collect();
            assert_eq!(t.draw_len(&words), Some(words.len()), "set {i} of {order:?}");
        }
    }
}
