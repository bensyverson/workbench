//! Probes from the independent review of b1ad6d1d and 2a3c98fd (rev52): file constants at build
//! time. Each states the expected behavior and the rule.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Outcome, Program, RunError};

/// `main`'s value shown, `CHECK <diagnostic codes>` when the check refuses the program, or the
/// build's refusal.
fn run(entry: &str, data: &[(&str, &str)]) -> String {
    let mut m = MemorySources::new();
    for (p, t) in data {
        m = m.with_data_file(p, t.as_bytes());
    }
    let ck = check("main.bench", &format!("bench 1\n{entry}\n"), &m);
    if !ck.ok() {
        let codes: Vec<String> = ck.diagnostics.iter().map(|d| d.diagnostic.code.to_string()).collect();
        return format!("CHECK {}", codes.join(","));
    }
    match Program::new(&ck, Budget::default()) {
        Ok(mut p) => match p.call("main", Vec::new()) {
            Ok(Outcome::Value(v)) => v.show(),
            other => format!("{other:?}"),
        },
        Err(RunError::DataFile { message, .. }) => format!("DATAFILE {message}"),
        Err(e) => format!("error:{e:?}"),
    }
}

/// `[settle.file-paths]`: a glob's map "is in code-point order of the stem". `files.rs` fills the
/// map in `Checked::data_glob_files` order, which `source.rs` builds by sorting the matched *paths*
/// (`found.sort()`). `a-b.json` sorts before `a.json` as a path (`-` is 0x2d, `.` is 0x2e) but
/// `a` is before `a-b` as a stem, so `keys` comes out `a-b,a`. Expected `a,a-b,a.b,a0`.
/// Fix: sort the stems (the `data_glob_files` map's insertion order, and `data_globs`) by stem.
#[test]
#[ignore = "St28qH"]
fn a_glob_map_is_in_code_point_order_of_the_stem() {
    let entry = "file g: [String: int] = \"d/*.json\"\nfn main() -> String { return g.keys.join(\",\") }";
    let data = [
        ("d/a.json", "1"),
        ("d/a-b.json", "2"),
        ("d/a.b.json", "3"),
        ("d/a0.json", "4"),
    ];
    assert_eq!(run(entry, &data), "\"a,a-b,a.b,a0\"");
}

/// `[decide.defaults]` / `[file.missing]` / `[file.constant]`: a missing field "reads as the default".
/// A default may call a function that reads a top-level `let`; the checker accepts it, but the build
/// reads files before the constants exist and refuses the file (`DATAFILE ... files are read before
/// constants`). Expected: the build gives 7 (or the checker refuses the default; the two must
/// agree: a program that checks must build).
/// Fix: build file constants lazily in dependency order (as `Checked::const_order` does for lets),
/// or run field defaults after the lets, or refuse such a default at check time.
#[test]
#[ignore = "KsKrdv"]
fn a_field_default_that_reads_a_constant_through_a_function_builds() {
    let entry = "let BASE: int = 7\nfn base() -> int { return BASE }\nrecord R { n: int = base() }\nfile r: R = \"r.json\"\nfn main() -> int { return r.n }";
    let got = run(entry, &[("r.json", "{}")]);
    assert!(
        got == "7" || got.starts_with("CHECK"),
        "checks, then the build says: {got}"
    );
}

/// The same refusal depends on declaration order: a default reading a `file` declared *later* is
/// refused at build, one reading an earlier file works. Expected: both work, as `[file.constant]`
/// says any function may read a file.
#[test]
#[ignore = "KsKrdv"]
fn a_field_default_that_reads_a_later_file_builds() {
    let entry = "record R { n: int = other }\nfile r: R = \"r.json\"\nfile other: int = \"o.json\"\nfn main() -> int { return r.n }";
    let got = run(entry, &[("r.json", "{}"), ("o.json", "3")]);
    assert!(
        got == "3" || got.starts_with("CHECK"),
        "checks, then the build says: {got}"
    );
}
