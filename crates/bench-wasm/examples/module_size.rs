//! What a Bench file costs as a wasm module: the constants image and the encoded module's
//! bytes. The measuring stick behind the `text` package's README numbers.
//!
//!     cargo run -p bench-wasm --example module_size -- <file.bench> <entry>...
//!
//! Each entry is lowered as a wrapper, as `wb bench run --engine wasm` does; the image is the
//! `prog.data` the lowering addresses constants at, the module what `bench_wasm::encode` emits.

use bench_lir::lower::lower_at;
use bench_lir::region::DATA_BASE;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: module_size <file.bench> <entry>...");
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&args[0]).expect("the file reads");
    let c = bench_check::check_source(&text);
    if !c.ok() {
        for d in &c.diagnostics {
            eprintln!("{:?}", d);
        }
        std::process::exit(1);
    }
    let entries: Vec<&str> = args[1..].iter().map(|s| s.as_str()).collect();
    let p = bench_ir::lower(&c, &entries).expect("lowers to IR");
    let prog = lower_at(&p, &entries, DATA_BASE).expect("lowers to LIR");
    let wrappers: Vec<_> = entries
        .iter()
        .map(|e| {
            prog.find_func(&format!("entry${e}"))
                .unwrap_or_else(|| panic!("no wrapper for {e}"))
        })
        .collect();
    let bytes = bench_wasm::encode(&prog, &wrappers).expect("encodes");
    println!(
        "{}: image {} bytes, module {} bytes",
        args[0],
        prog.data.len(),
        bytes.len()
    );
}
