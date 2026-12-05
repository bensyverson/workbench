//! `file` declarations at build time (MODULES.md "Files": `[file.text]`, `[file.json]`, `[file.glob]`,
//! `[file.missing]`, `[settle.file-types]`, `[settle.data-checked]`): the constant is the value its
//! data decodes to, and a build whose host did not serve the file refuses, naming it.
//!
//! `run` checks `main.bench` with the given data files, builds it and calls `main`.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Outcome, Program, RunError};

fn checked(entry: &str, data: &[(&str, &str)]) -> bench_check::Checked {
    let mut m = MemorySources::new();
    for (p, t) in data {
        m = m.with_data_file(p, t.as_bytes());
    }
    let text = format!("bench 1\n{entry}\n");
    let ck = check("main.bench", &text, &m);
    assert!(ck.ok(), "refused: {:?}", ck.diagnostics);
    ck
}

/// `main`'s value shown, or the error the build gave.
fn run(entry: &str, data: &[(&str, &str)]) -> String {
    let ck = checked(entry, data);
    match Program::new(&ck, Budget::default()) {
        Ok(mut p) => match p.call("main", Vec::new()) {
            Ok(Outcome::Value(v)) => v.show(),
            other => format!("{other:?}"),
        },
        Err(RunError::DataFile { name, path, message }) => format!("file:{name}:{path}:{message}"),
        Err(e) => format!("error:{e:?}"),
    }
}

const ITEMS: &str = "record Item { name: String, price: f64, qty: int = 3, tag: String? }
file items: [Item] = \"items.json\"
";

#[test]
fn json_records_decode_with_defaults_and_optionals() {
    let entry = format!(
        "{ITEMS}fn main() -> String {{ return \"{{items.count}} {{items[0].name}} {{items[0].qty}} {{items[1].qty}} {{items[0].tag ?? \"-\"}} {{items[1].tag ?? \"-\"}}\" }}"
    );
    let data = r#"[{"name": "ale", "price": 4.5, "tag": "cold"}, {"name": "rye", "price": 6, "qty": 9}]"#;
    assert_eq!(run(&entry, &[("items.json", data)]), "\"2 ale 3 9 cold -\"");
}

#[test]
fn json_arithmetic_uses_the_data() {
    let entry = format!(
        "{ITEMS}fn main() -> f64 {{\n  var total = 0.0\n  for it in items {{ total += it.price * f64(it.qty) }}\n  return total\n}}"
    );
    let data = r#"[{"name": "ale", "price": 4.5}, {"name": "rye", "price": 6, "qty": 2}]"#;
    assert_eq!(run(&entry, &[("items.json", data)]), "25.5");
}

#[test]
fn a_map_is_a_json_object_in_file_order() {
    let entry = "file prices: [String: f64] = \"prices.json\"
fn main() -> String { return \"{prices[\"b\", default: 0.0]} {prices[\"zz\", default: -1.0]} {prices.keys.join(\",\")}\" }";
    let data = r#"{"b": 2.5, "a": 1.5, "c": 3}"#;
    assert_eq!(run(entry, &[("prices.json", data)]), "\"2.5 -1 b,a,c\"");
}

#[test]
fn a_map_of_records_and_a_record_holding_a_map() {
    let entry = "record Row { n: int }
record Doc { rows: [String: Row], title: String }
file doc: Doc = \"doc.json\"
fn main() -> String { return \"{doc.title} {doc.rows[\"x\", default: Row(n: 0)].n} {doc.rows[\"y\", default: Row(n: 0)].n}\" }";
    let data = r#"{"title": "t", "rows": {"x": {"n": 7}}}"#;
    assert_eq!(run(entry, &[("doc.json", data)]), "\"t 7 0\"");
}

#[test]
fn an_enum_is_a_member_name_and_a_range_holds_its_bounds() {
    // Built from parts: bench-ir's corpus lowers every whole program literal of these tests, with no data.
    let entry = [
        "enum Mode { fast, slow }\nrecord Cfg { mode: Mode, level: int in 1...5 }\n",
        "file cfg: Cfg = \"cfg.json\"\n",
        "fn main() -> String { return \"{cfg.mode == Mode.slow} {cfg.level}\" }",
    ]
    .concat();
    let entry = entry.as_str();
    assert_eq!(
        run(entry, &[("cfg.json", r#"{"mode": "slow", "level": 4}"#)]),
        "\"true 4\""
    );
    // An out-of-range number is refused when the program is checked, naming the path.
    let text = format!("bench 1\n{entry}\n");
    let data = MemorySources::new().with_data_file("cfg.json", br#"{"mode": "slow", "level": 9}"#);
    let ck = check("main.bench", &text, &data);
    let d = ck
        .diagnostics
        .iter()
        .find(|d| d.diagnostic.code == bench_check::codes::FILE_DATA)
        .expect("A075");
    assert!(
        d.diagnostic.message.contains("$.level") && d.diagnostic.message.contains("outside"),
        "{}",
        d.diagnostic.message
    );
}

#[test]
fn a_text_file_is_its_text() {
    let entry = "file notes: String = \"notes.txt\"
fn main() -> String { return notes }";
    assert_eq!(run(entry, &[("notes.txt", "a,b\n1,2\n")]), "\"a,b\n1,2\n\"");
}

#[test]
fn a_glob_is_every_match_keyed_by_file_name() {
    let entry = "file sheets: [String: String] = \"data/*.csv\"
fn main() -> String { return \"{sheets.keys.join(\",\")} {sheets[\"b\", default: \"?\"]}\" }";
    let data = [
        ("data/b.csv", "x,y\n"),
        ("data/a.csv", "1"),
        ("data/skip.txt", "no"),
        ("data/sub/c.csv", "no"),
    ];
    assert_eq!(run(entry, &data), "\"a,b x,y\n\"");
}

#[test]
fn a_json_glob_decodes_each_match_as_the_value_type() {
    let entry = "record Glass { ml: int, name: String? }
file glasses: [String: Glass] = \"glasses/*.json\"
fn main() -> String { return \"{glasses[\"tall\", default: Glass(ml: 0)].ml} {glasses.keys.join(\",\")}\" }";
    let data = [
        ("glasses/tall.json", r#"{"ml": 300}"#),
        ("glasses/short.json", r#"{"ml": 150, "name": "s"}"#),
    ];
    assert_eq!(run(entry, &data), "\"300 short,tall\"");
}

#[test]
fn a_glob_that_matches_nothing_is_an_empty_map() {
    let entry = "file sheets: [String: String] = \"data/*.csv\"
fn main() -> int { return sheets.count }";
    assert_eq!(run(entry, &[("data/readme.txt", "x")]), "0");
}

#[test]
fn a_data_name_in_a_program_is_its_text() {
    let entry = "record Item { id: String, price: f64 }
record Catalog { items: [Item] }
file catalog: Catalog = \"catalog.json\"
name Lang from catalog.items[].id
fn pick(l: Lang) -> String { return \"{l}\" }
fn main() -> String { return pick(Lang.rye) + \"/{catalog.items.count}\" }";
    let data = r#"{"items": [{"id": "ale", "price": 1}, {"id": "rye", "price": 2}]}"#;
    assert_eq!(run(entry, &[("catalog.json", data)]), "\"rye/2\"");
}

#[test]
fn a_file_is_readable_by_a_let_and_by_check() {
    let entry = format!(
        "{ITEMS}let first: String = items[0].name
fn main() -> String {{ return first }}"
    );
    let data = r#"[{"name": "ale", "price": 4.5}]"#;
    assert_eq!(run(&entry, &[("items.json", data)]), "\"ale\"");
}

#[test]
fn a_missing_json_file_refuses_the_build_naming_it() {
    let entry = format!("{ITEMS}fn main() -> int {{ return 1 }}");
    // The host serves some other file, so it is a host that serves files: this one is missing.
    let got = run(&entry, &[("other.json", "[]")]);
    assert!(
        got.starts_with("file:items:items.json (declared in main.bench):"),
        "{got}"
    );
}

#[test]
fn a_host_with_no_data_at_all_refuses_a_file_it_never_served() {
    let entry = format!("{ITEMS}fn main() -> int {{ return 1 }}");
    let got = run(&entry, &[]);
    assert!(got.starts_with("file:items:items.json"), "{got}");
}

#[test]
fn a_glob_the_host_cannot_list_refuses_the_build() {
    let entry = "file sheets: [String: String] = \"data/*.csv\"
fn main() -> int { return sheets.count }";
    let got = run(entry, &[]);
    assert!(got.starts_with("file:sheets:data/*.csv"), "{got}");
    assert!(got.contains("did not list"), "{got}");
}

#[test]
fn a_file_decl_in_an_imported_file_builds_too() {
    let mut m = MemorySources::new().with_data_file("lib/n.json", b"[1, 2, 3]");
    m = m.with_file(
        "lib/lib.bench",
        "bench 1\nfile nums: [int] = \"n.json\"\npub fn total() -> int {\n  var s = 0\n  for n in nums { s += n }\n  return s\n}\n",
    );
    let text = "bench 1\nuse \"lib/lib.bench\" { total }\nfn main() -> int { return total() }\n";
    let ck = check("main.bench", text, &m);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut p = Program::new(&ck, Budget::default()).expect("build");
    match p.call("main", Vec::new()) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show(), "6"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_default_that_reads_a_constant_gets_its_built_value() {
    let entry = "let LIMIT: int = 40
record Row { n: int = LIMIT }
file rows: [Row] = \"rows.json\"
fn main() -> int { return rows[0].n }";
    // Files and `let`s build in one dependency order, so the default reads the built `let`.
    assert_eq!(run(entry, &[("rows.json", "[{}]")]), "40");
    assert_eq!(run(entry, &[("rows.json", r#"[{"n": 5}]"#)]), "5");
}

#[test]
fn entry_is_the_record_that_holds_the_name_the_string_for_a_list_and_the_file_for_a_glob() {
    let catalog = r#"{"items": [{"id": "ale", "price": 1}, {"id": "rye", "price": 2.5}], "tags": ["hot", "cold"]}"#;
    let entry = "record Item { id: String, price: f64 }
record Catalog { items: [Item], tags: [String] }
file catalog: Catalog = \"catalog.json\"
name Lang from catalog.items[].id
name Tag from catalog.tags[]
file glasses: [String: Item] = \"g/*.json\"
name Glass from glasses
fn main() -> String { return \"{Lang.rye.entry.price} {Lang.ale.entry.id} {Tag.cold.entry} {Glass.tall.entry.price}\" }";
    let data = [
        ("catalog.json", catalog),
        ("g/tall.json", r#"{"id": "t", "price": 9}"#),
        ("g/short.json", r#"{"id": "s", "price": 1}"#),
    ];
    assert_eq!(run(entry, &data), "\"2.5 ale cold 9\"");
}

#[test]
fn a_name_from_text_is_the_name_or_none() {
    let entry = "record Item { id: String }
file catalog: [Item] = \"catalog.json\"
name Lang from catalog[].id
fn main() -> String {
  let a: Lang? = Lang(\"rye\")
  let b: Lang? = Lang(\"tea\")
  return \"{a ?? Lang.ale} {b == none}\"
}";
    assert_eq!(
        run(entry, &[("catalog.json", r#"[{"id": "ale"}, {"id": "rye"}]"#)]),
        "\"rye true\""
    );
}

#[test]
fn a_let_may_read_a_file_and_a_file_default_may_read_that_let() {
    let entry = "let BASE: int = other + 1\nfile other: int = \"o.json\"\nfn base() -> int { return BASE }\nrecord R { n: int = base() }\nfile r: R = \"r.json\"\nfn main() -> int { return r.n }";
    assert_eq!(run(entry, &[("r.json", "{}"), ("o.json", "4")]), "5");
}

#[test]
fn a_file_whose_default_reads_itself_is_a_cycle_the_checker_refuses() {
    let entry = "record R { n: int = f() }\nfile r: R = \"r.json\"\nfn f() -> int { return r.n }\nfn main() -> int { return r.n }";
    let m = MemorySources::new().with_data_file("r.json", b"{}");
    let ck = check("main.bench", &format!("bench 1\n{entry}\n"), &m);
    assert!(!ck.ok(), "a cycle through a default was accepted");
}
