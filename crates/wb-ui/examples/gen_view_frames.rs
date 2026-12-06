//! Prints web/test/fixtures/view-frames.json: `cargo run -p wb-ui --example gen_view_frames > web/test/fixtures/view-frames.json`.

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    print!("{}", common::golden::json());
}
