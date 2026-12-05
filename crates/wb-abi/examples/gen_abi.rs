//! Prints the text of `web/abi.js`: `cargo run -p wb-abi --example gen_abi > web/abi.js`.

fn main() {
    print!("{}", wb_abi::abi_js());
}
