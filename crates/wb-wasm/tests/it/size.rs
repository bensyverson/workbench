//! The gzipped release wasm stays within 10% of the recorded size (`SIZE`, in bytes). Skips when
//! the wasm is not built or `gzip` is not on the machine; the gate builds it first.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn the_gzipped_wasm_is_within_ten_percent_of_the_recorded_size() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let wasm = root.join("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm");
    let Ok(bytes) = std::fs::read(&wasm) else { return };
    let Ok(mut gz) = Command::new("gzip")
        .args(["-9", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return;
    };
    let mut stdin = gz.stdin.take().expect("stdin");
    let input = bytes.clone();
    let feeder = std::thread::spawn(move || stdin.write_all(&input));
    let out = gz.wait_with_output().expect("gzip");
    feeder.join().expect("feeder").expect("write");
    let size = out.stdout.len();
    let recorded: usize = std::fs::read_to_string(root.join("SIZE"))
        .expect("SIZE")
        .trim()
        .parse()
        .expect("a number");
    assert!(
        size * 10 <= recorded * 11,
        "gzipped wasm is {size} bytes, over 110% of the recorded {recorded}. If the growth is intended, write the new size to crates/wb-wasm/SIZE and say why in the commit."
    );
}
