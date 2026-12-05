//! Probes from the independent review of b1ad6d1d and 2a3c98fd (rev52): what a data file may hold
//! must be refused at check time (`[settle.data-checked]`), not at the build.

use bench_check::{MemorySources, check};

fn data_check(entry: &str, json: &str) -> bench_check::Checked {
    let m = MemorySources::new().with_data_file("r.json", json.as_bytes());
    check("main.bench", &format!("bench 1\n{entry}\n"), &m)
}

/// `[settle.file-types]`: "into a range be in it". The reader (`bench_rt::json::file_json_to_val`)
/// refuses `"nan"` and `"inf"` for `f64 in 0...1` (NaN and infinity are in no range), and the build
/// then stops with `RunError::DataFile`; the checker's range arm only tests `Value::Number`, so a
/// string spelling of a non-finite float passes `check`. Expected: A075 at check time.
/// Fix: in `moddata::walk`'s `Range` arm, also refuse a `Value::String` that reads as a float
/// (`nan`, `inf`, `-inf`) unless the bounds hold it (compare as the reader does).
#[test]
#[ignore = "gb4F5P"]
fn a_nan_string_for_a_ranged_float_is_refused_at_check_time() {
    let entry = "record R { x: f64 in 0.0...1.0 }\nfile r: R = \"r.json\"\nfn main() -> f64 { return r.x }";
    for bad in [r#"{"x":"nan"}"#, r#"{"x":"inf"}"#, r#"{"x":"-inf"}"#] {
        let ck = data_check(entry, bad);
        assert!(
            ck.diagnostics.iter().any(|d| d.diagnostic.code == "A075"),
            "{bad} checks, and the build then refuses it: {:?}",
            ck.diagnostics
        );
    }
}
