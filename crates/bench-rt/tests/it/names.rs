//! Names and ranged types in both encodings: a name of a kind (`[name.kind]`, `[typed.kind]`) is
//! its text, a `<Name>.Value` or a per-entry `<T>` is a value of one of the kind's types, and a
//! ranged number is its base. A state that holds them (every stage 2 package's does) must hash.

use crate::common;
use bench_check::{Checked, DeclInfo, DeclRef, FileId, TyId};
use bench_rt::binary::{decode, encode};
use bench_rt::json::{json_to_val, json_to_val_names, val_to_json};
use bench_rt::{Key, Rec, Val};
use common::{checked, param_ty};
use std::rc::Rc;
use wb_base::{OrderedMap, Value};

const SRC: &str = r#"
name Tag
name Col<T in f64, String> shared
type Score = int in 0...10
type Level = f64 in 0.5...2.5
record R { t: Tag, c: Col<f64>, s: Score, cells: [Col<T>: T] }
fn tag(t: Tag) -> int { return 0 }
fn score(s: Score) -> int { return 0 }
fn level(l: Level) -> int { return 0 }
fn rec(r: R) -> int { return 0 }
"#;

fn no_defaults(_: DeclRef, _: bench_syntax::ast::ExprId) -> Result<Val, String> {
    Err("no defaults here".into())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn record_decl(ck: &Checked, name: &str) -> DeclRef {
    let f = ck.file(FileId(0));
    let index = f
        .parsed
        .file
        .decls
        .iter()
        .position(|d| d.head().name == name && matches!(d, bench_syntax::ast::Decl::Record { .. }))
        .expect("decl");
    let d = DeclRef {
        file: FileId(0),
        index: index as u32,
    };
    assert!(matches!(ck.decl(d), Some(DeclInfo::Record { .. })));
    d
}

fn sample(ck: &Checked) -> (TyId, Val) {
    let mut cells: OrderedMap<Key, Val> = OrderedMap::new();
    cells.insert(Key(Val::str("x")), Val::F64(1.5));
    cells.insert(Key(Val::str("y")), Val::str("hi"));
    let v = Val::Record(Rc::new(Rec {
        decl: record_decl(ck, "R"),
        index: 0,
        fields: vec![Val::str("a"), Val::str("x"), Val::Int(3), Val::Map(Rc::new(cells))],
    }));
    (param_ty(ck, "rec"), v)
}

#[test]
fn a_name_encodes_as_its_text_under_a_name_schema_entry() {
    let ck = checked(SRC);
    let bytes = encode(&ck, param_ty(&ck, "tag"), &Val::str("a")).unwrap();
    // "BNV", version 2; one schema entry: tag 17, the kind's name "Tag@main.bench"; the payload: "a".
    assert_eq!(hex(&bytes), "424e560201110e546167406d61696e2e62656e63680161");
}

#[test]
fn a_ranged_number_encodes_as_its_base_under_a_range_schema_entry() {
    let ck = checked(SRC);
    let bytes = encode(&ck, param_ty(&ck, "score"), &Val::Int(3)).unwrap();
    // Two entries: tag 19 with the base's id 1, lo 0.0 and hi 10.0 as f64 bits; then `int`.
    // The payload is the `int`'s 4 bytes.
    assert_eq!(
        hex(&bytes),
        "424e560202130100000000000000000000000000002440010003000000"
    );
}

#[test]
fn a_record_of_names_values_and_ranges_round_trips_in_both_encodings() {
    let ck = checked(SRC);
    let (ty, v) = sample(&ck);
    let bytes = encode(&ck, ty, &v).unwrap();
    let back = decode(&ck, ty, &bytes).unwrap();
    assert_eq!(back.show(), v.show());
    assert_eq!(encode(&ck, ty, &back).unwrap(), bytes);
    let j = val_to_json(&ck, ty, &v).unwrap();
    assert_eq!(
        wb_base::canonical(&j),
        r#"{"c":"x","cells":[["x",1.5],["y","hi"]],"s":3,"t":"a"}"#
    );
}

#[test]
fn a_per_entry_value_of_another_runtime_form_is_another_encoding() {
    let ck = checked(SRC);
    let (ty, v) = sample(&ck);
    let Val::Record(r) = &v else { unreachable!() };
    let mut other = (**r).clone();
    let mut cells: OrderedMap<Key, Val> = OrderedMap::new();
    cells.insert(Key(Val::str("x")), Val::str("1.5"));
    cells.insert(Key(Val::str("y")), Val::str("hi"));
    other.fields[3] = Val::Map(Rc::new(cells));
    let a = encode(&ck, ty, &v).unwrap();
    let b = encode(&ck, ty, &Val::Record(Rc::new(other))).unwrap();
    assert_ne!(a, b);
}

#[test]
fn a_name_a_program_declares_reads_from_json_only_with_the_programs_check() {
    let ck = checked(SRC);
    let ty = param_ty(&ck, "tag");
    let e = json_to_val(&ck, ty, &Value::string("a"), &mut no_defaults).unwrap_err();
    assert!(e.contains("Tag"), "{e}");
    let mut names = |_: DeclRef, s: &str| s == "a";
    let v = json_to_val_names(&ck, ty, &Value::string("a"), &mut no_defaults, &mut names).unwrap();
    assert_eq!(v.as_str(), "a");
    let e = json_to_val_names(&ck, ty, &Value::string("b"), &mut no_defaults, &mut names).unwrap_err();
    assert!(e.contains("`b` is not a Tag"), "{e}");
    let e = json_to_val_names(&ck, ty, &Value::Number(1.0), &mut no_defaults, &mut names).unwrap_err();
    assert!(e.contains("expected"), "{e}");
}

#[test]
fn decode_refuses_a_ranged_number_outside_its_range_and_reads_its_ends() {
    let ck = checked(SRC);
    let score = param_ty(&ck, "score");
    // The encoder writes the base, so a value out of range is bytes a decoder must not read.
    for (n, ok) in [(-1, false), (0, true), (5, true), (10, true), (11, false)] {
        let bytes = encode(&ck, score, &Val::Int(n)).unwrap();
        let got = decode(&ck, score, &bytes);
        assert_eq!(got.is_ok(), ok, "{n}: {got:?}");
        if !ok {
            let e = got.unwrap_err();
            assert!(e.contains("outside") && e.contains("0...10"), "{e}");
        }
    }
    let level = param_ty(&ck, "level");
    for (x, ok) in [
        (0.25, false),
        (0.5, true),
        (2.5, true),
        (2.6, false),
        (f64::NAN, false),
        (f64::INFINITY, false),
    ] {
        let bytes = encode(&ck, level, &Val::F64(x)).unwrap();
        assert_eq!(decode(&ck, level, &bytes).is_ok(), ok, "{x}");
    }
    // A range inside a record is checked where it sits.
    let (ty, mut v) = sample(&ck);
    let Val::Record(r) = &mut v else { unreachable!() };
    Rc::make_mut(r).fields[2] = Val::Int(99);
    let bytes = encode(&ck, ty, &v).unwrap();
    assert!(decode(&ck, ty, &bytes).unwrap_err().contains("outside"));
}

#[test]
fn decode_refuses_a_name_that_is_not_a_name_and_reads_one() {
    let ck = checked(SRC);
    let tag = param_ty(&ck, "tag");
    for (text, ok) in [
        ("a", true),
        ("Tag_2", true),
        ("_x", true),
        ("", false),
        ("two words", false),
        ("1st", false),
        ("_", false),
        ("fn", false),
        ("caf\u{e9}", false),
    ] {
        let bytes = encode(&ck, tag, &Val::str(text)).unwrap();
        let got = decode(&ck, tag, &bytes);
        assert_eq!(got.is_ok(), ok, "{text:?}: {got:?}");
        if !ok {
            assert!(got.unwrap_err().contains("not a name"), "{text:?}");
        }
    }
    // A name of a kind with a type argument, inside a record.
    let (ty, mut v) = sample(&ck);
    let Val::Record(r) = &mut v else { unreachable!() };
    Rc::make_mut(r).fields[1] = Val::str("not a name");
    let bytes = encode(&ck, ty, &v).unwrap();
    assert!(decode(&ck, ty, &bytes).unwrap_err().contains("not a name"));
}

#[test]
fn two_kinds_of_one_spelling_in_different_files_have_different_schemas() {
    let main = "bench 1\nuse \"a.bench\" { Col as ACol }\nuse \"b.bench\" { Col as BCol }\nuse \"c.bench\" { Solo }\n\
fn fa(x: [ACol]) -> int { return 0 }\nfn fb(x: [BCol]) -> int { return 0 }\nfn fs(x: [Solo]) -> int { return 0 }\n";
    let sources = bench_check::MemorySources::new()
        .with_file("a.bench", "bench 1\npub name Col\n")
        .with_file("b.bench", "bench 1\npub name Col\n")
        .with_file("c.bench", "bench 1\npub name Solo\n");
    let ck = bench_check::check("main.bench", main, &sources);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let (a, b, s) = (param_ty(&ck, "fa"), param_ty(&ck, "fb"), param_ty(&ck, "fs"));
    let (sa, sb) = (
        bench_rt::binary::schema(&ck, a).unwrap(),
        bench_rt::binary::schema(&ck, b).unwrap(),
    );
    assert_ne!(sa, sb, "a log of one kind must not read as the other");
    let bytes = encode(&ck, a, &Val::list(vec![Val::str("x")])).unwrap();
    assert!(decode(&ck, a, &bytes).is_ok());
    assert!(decode(&ck, b, &bytes).unwrap_err().contains("schema"));
    // A spelling no other file shares is qualified too (a kind's bytes do not depend on other files).
    let solo = encode(&ck, s, &Val::list(vec![])).unwrap();
    assert!(String::from_utf8_lossy(&solo).contains("Solo@c.bench"));
}
