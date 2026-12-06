//! The optics port (with the timing driver appended) lowered and encoded as the core would, the
//! module and its constants image written to `tests/golden/optics.json` for the node test
//! (`tests/wasm/optics.test.mjs`): validation, no memory, data or start section, only the
//! documented imports, and the image written where the lowering addressed it. This test fails when
//! the file is stale; `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module` rewrites it.

use bench_lir::lower::lower_at;
use bench_lir::region::DATA_BASE;

const ENTRIES: [&str; 5] = ["traceRay", "atPlane", "aimedRay", "spotWork", "rawWork"];

fn source() -> String {
    let root = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let port =
        std::fs::read_to_string(format!("{root}/crates/bench-eval/tests/ports/optics.bench")).expect("optics.bench");
    let driver = std::fs::read_to_string(format!("{root}/scripts/interp-speed/optics-driver.bench")).expect("driver");
    format!("{port}\n{driver}")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The module's fixture text.
fn fixture() -> String {
    let c = bench_check::check_source(&source());
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered_all(&c);
    let prog = lower_at(&p, &ENTRIES, DATA_BASE).unwrap_or_else(|e| panic!("the optics port does not lower: {e}"));
    let wrappers: Vec<_> = ENTRIES
        .iter()
        .map(|e| prog.find_func(&format!("entry${e}")).expect("wrapper"))
        .collect();
    let bytes = bench_wasm::encode(&prog, &wrappers).expect("encodes");
    let imports: Vec<String> = prog
        .imports
        .iter()
        .map(|i| format!("\"{}.{}\"", i.module, i.name))
        .collect();
    format!(
        "{{\n  \"format\": 2,\n  \"constants\": {},\n  \"data_base\": {DATA_BASE},\n  \"data\": \"{}\",\n  \"entries\": [{}],\n  \"core_imports\": [{}],\n  \"module\": \"{}\"\n}}\n",
        constants_case(),
        hex(&prog.data),
        ENTRIES
            .iter()
            .map(|e| format!("\"entry${e}\""))
            .collect::<Vec<_>>()
            .join(", "),
        imports.join(", "),
        hex(&bytes)
    )
}

/// A program whose result is a string constant: the module, the image and where the result's
/// pointer lands, so the node test can show the image is read from where the core wrote it.
fn constants_case() -> String {
    let c = bench_check::check_source("bench 1\nfn main() -> String { return \"hello\" }\n");
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_ir::lower(&c, &["main"]).expect("lowers");
    let prog = lower_at(&p, &["main"], DATA_BASE).expect("lowers to LIR");
    assert!(!prog.data.is_empty(), "a string constant has an image");
    let fid = p.entries.iter().find(|(n, _)| n == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&p, fid).expect("abi");
    let wrapper = prog.find_func("entry$main").expect("wrapper");
    let bytes = bench_wasm::encode(&prog, &[wrapper]).expect("encodes");
    format!(
        "{{\"data\": \"{}\", \"module\": \"{}\", \"entry\": \"entry$main\", \"args_size\": {}, \"result_at\": {}, \"text\": \"hello\"}}",
        hex(&prog.data),
        hex(&bytes),
        abi.args_size,
        abi.result.1
    )
}

fn lowered_all(c: &bench_check::Checked) -> bench_ir::Program {
    let p = bench_ir::lower(c, &ENTRIES).unwrap_or_else(|e| panic!("{e}"));
    assert!(bench_ir::verify(&p).is_empty());
    p
}

#[test]
fn the_optics_fixture_is_current() {
    let text = fixture();
    let path = format!("{}/tests/golden/optics.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text == want,
        "tests/golden/optics.json is stale or missing; run BLESS_GOLDEN=1 cargo test -p bench-wasm --test it optics_module"
    );
}
