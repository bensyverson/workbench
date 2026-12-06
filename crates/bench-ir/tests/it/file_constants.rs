//! A `file` constant lowers as any constant does: bench-ir asks bench-eval for its value (built from
//! the data files the checker read), and the IR interpreter agrees with the tree walker.

use crate::run_common;

use bench_check::{MemorySources, check};
use bench_rt::Budget;
use run_common::*;

#[test]
fn a_program_with_file_constants_lowers_and_agrees() {
    let src = "bench 1\nrecord Item { name: String, price: f64, qty: int = 3 }\nfile items: [Item] = \"items.json\"\nfile prices: [String: f64] = \"p.json\"\nfile notes: String = \"n.txt\"\nfn main() -> String {\n  let b: f64 = prices[\"b\", default: 0.0]\n  return \"{items[1].name} {items[1].qty} {b} {notes}\"\n}\n";
    let m = MemorySources::new()
        .with_data_file(
            "items.json",
            br#"[{"name":"a","price":1},{"name":"b","price":2,"qty":9}]"#,
        )
        .with_data_file("p.json", br#"{"a":1.5,"b":2.5}"#)
        .with_data_file("n.txt", b"hi");
    let c = check("main.bench", src, &m);
    assert!(c.ok(), "{:?}", c.diagnostics);
    match bench_ir::lower(&c, &["main"]) {
        Err(e) => panic!("not lowered: {e}"),
        Ok(p) => {
            let (a, b) = (
                tree(&c, "main", Vec::new(), Budget::default()),
                ir(&c, &p, "main", Vec::new(), Budget::default()),
            );
            eprintln!("tree {}\nir   {}", account(&a), account(&b));
            assert!(agree(&a, &b));
        }
    }
}
