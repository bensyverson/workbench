//! Probes from the independent review of 406ee631 (rev51c): what a data file decoded at check time
//! accepts and refuses, against `bench_rt::json::json_to_val` and MODULES.md `[settle.file-types]`.

use bench_check::*;
use wb_base::OrderedMap;

/// Checks `body` with one data file `d.json` held, and gives the diagnostics' codes and messages.
fn run(body: &str, json: &str) -> Vec<(String, String)> {
    let mut files: OrderedMap<String, Vec<u8>> = OrderedMap::new();
    files.insert("d.json".into(), json.as_bytes().to_vec());
    let src = format!("bench 1\n{body}\n");
    let c = check("m.bench", &src, &files);
    c.diagnostics
        .iter()
        .map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone()))
        .collect()
}

fn refused(body: &str, json: &str) -> bool {
    run(body, json).iter().any(|(c, _)| c == codes::FILE_DATA)
}

fn codes_of(body: &str, json: &str) -> Vec<String> {
    run(body, json).into_iter().map(|(c, m)| format!("{c} {m}")).collect()
}

/// `[settle.file-types]`: "a number into a range be in it". `moddata::walk` follows a range to its
/// base type and checks no bound, so a file with a number out of range checks clean.
#[test]
#[ignore = "red probe: 0uVQGw"]
fn red_probe_a_number_outside_a_ranged_type_is_refused() {
    assert!(refused("file F: [f64 in 0...1] = \"d.json\"", "[2.0]"));
    assert!(refused("file F: [int in 1...8] = \"d.json\"", "[9]"));
    assert!(refused(
        "record R { rate: f64 in 0...1 }\nfile F: [R] = \"d.json\"",
        "[{\"rate\": -0.5}]"
    ));
}

/// `json_to_val` refuses a number that rounds to infinity as an `f32`; the check-time walk takes
/// any finite number into an `f32`.
#[test]
#[ignore = "red probe: 0uVQGw"]
fn red_probe_a_number_that_does_not_fit_f32_is_refused() {
    assert!(refused("file F: [f32] = \"d.json\"", "[1e39]"));
}

/// `[settle.file-types]` says a key the record does not have is ignored; the checker (and
/// `json_to_val`) refuse it. This pins the code's behavior: the sentence in the doc is the wrong one.
#[test]
fn an_unknown_record_key_is_refused_though_the_doc_says_ignored() {
    assert!(refused(
        "record R { a: int }\nfile F: [R] = \"d.json\"",
        "[{\"a\": 1, \"b\": 2}]"
    ));
}

#[test]
fn file_edges_agree_with_the_reader() {
    let cases: &[(&str, &str, bool)] = &[
        // (decl, json, must be refused)
        ("file F: [int] = \"d.json\"", "[1, 2]", false),
        ("file F: [int] = \"d.json\"", "[1, \"x\"]", true),
        ("file F: [int] = \"d.json\"", "[1, 2.5]", true),
        ("file F: [int] = \"d.json\"", "[2147483647, -2147483648]", false),
        ("file F: [int] = \"d.json\"", "[2147483648]", true),
        ("file F: [int] = \"d.json\"", "[-2147483649]", true),
        ("file F: [u32] = \"d.json\"", "[4294967295]", false),
        ("file F: [u32] = \"d.json\"", "[4294967296, -1]", true),
        ("file F: [f64] = \"d.json\"", "[1e999]", true),
        ("file F: [u8] = \"d.json\"", "[256]", true),
        ("file F: [f64] = \"d.json\"", "[\"nan\", \"inf\", \"-inf\"]", false),
        ("file F: [f64] = \"d.json\"", "[\"NaN\"]", true),
        ("file F: [int] = \"d.json\"", "[null]", true),
        ("file F: [int?] = \"d.json\"", "[null, 1]", false),
        ("file F: [int??] = \"d.json\"", "[null]", false),
        ("record R { a: int = 3 }\nfile F: [R] = \"d.json\"", "[{}]", false),
        ("record R { a: int }\nfile F: [R] = \"d.json\"", "[{}]", true),
        ("record R { a: int? }\nfile F: [R] = \"d.json\"", "[{}]", false),
        ("enum E { a, b }\nfile F: [E] = \"d.json\"", "[\"c\"]", true),
        (
            "enum E { a, b }\nfile F: [String: E] = \"d.json\"",
            "{\"k\": \"c\"}",
            true,
        ),
        ("file F: [String: [int]] = \"d.json\"", "{\"k\": [1, \"x\"]}", true),
        ("file F: [String: int] = \"d.json\"", "[1]", true),
        ("file F: [Char] = \"d.json\"", "[\"ab\"]", true),
        ("file F: [Char] = \"d.json\"", "[\"\"]", true),
        ("file F: [[[[int]]]] = \"d.json\"", "[[[[1, \"x\"]]]]", true),
        ("file F: [int] = \"d.json\"", "", true),
        ("file F: [int] = \"d.json\"", "[1,]", true),
        ("file F: [bool] = \"d.json\"", "[1]", true),
        ("file F: [String] = \"d.json\"", "[\"\\ud800\"]", true),
        ("file F: [int] = \"d.json\"", "[1e2]", false),
        ("file F: [int] = \"d.json\"", "[-0]", false),
        ("file F: [int] = \"d.json\"", "[1.0]", false),
        ("file F: [int] = \"d.json\"", "[9999999999]", true),
        (
            "file F: [String: String] = \"d.json\"",
            "{\"a\": \"x\", \"a\": \"y\"}",
            true,
        ),
    ];
    let mut bad = Vec::new();
    for (decl, json, want) in cases {
        let got = refused(decl, json);
        if got != *want {
            bad.push(format!(
                "{decl} <- {json}: refused={got}, want {want}; {:?}",
                run(decl, json)
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn data_names_are_read_and_refused_as_documented() {
    let m = "file F: [String] = \"d.json\"\nname N from F[]\nfn f() -> N { return N.alpha }";
    let c = |json: &str| codes_of(m, json);
    assert!(c("[\"alpha\"]").is_empty());
    assert!(c("[\"alfa\"]")[0].starts_with("A066"));
    assert!(c("[\"alpha\"")[0].starts_with("A075"), "a broken file gives A075");
    assert_eq!(c("[\"alpha\"").len(), 1, "and nothing after it");
    assert_eq!(c("[1]").len(), 1);
    assert!(c("[\"alpha\", \"alpha\"]")[0].starts_with("A076"));
    assert!(c("[\"alpha\", \"fn\"]")[0].starts_with("A076"));
    assert!(c("[\"alpha\", \"_\"]")[0].starts_with("A076"));
    assert!(c("[\"alpha\", \"\u{e9}t\u{e9}\"]")[0].starts_with("A076"));
    assert!(c("[\"alpha\", \"Alpha\"]").is_empty(), "case differs: two names");
}
