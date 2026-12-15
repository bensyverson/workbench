//! Stage 2 syntax: MODULES.md's declarations and type forms, as parser words
//! (`[settle.mod-words]`, `[mod.parts]`, `[builder.decl]`, `[range.type]`, `[typed.kind]`,
//! `[dataname.kind]`, `[file.text]`, `[lang.hooks]`). The checker's rules are tested in bench-check.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

fn ok(body: &str) -> bench_syntax::Parsed {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    p
}

fn codes(body: &str) -> Vec<String> {
    let src = format!("bench 1\n{body}\n");
    parse(&src).diagnostics.iter().map(|d| d.code.clone()).collect()
}

fn roundtrips(body: &str) {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    let once = format(&src).unwrap_or_else(|e| panic!("{body:?} did not format: {e:?}"));
    let again = format(&once).unwrap_or_else(|e| panic!("{once:?} did not reformat: {e:?}"));
    assert_eq!(once, again, "the formatter is not idempotent on {body:?}");
    let q = parse(&once);
    assert!(
        q.ok(),
        "the formatted text does not parse: {once:?}: {:?}",
        q.diagnostics
    );
    assert_eq!(p.file.decls.len(), q.file.decls.len());
}

#[test]
fn name_declarations() {
    let p = ok(
        "name Op\npub name Col<T in f64, String, bool> shared\nexport name Lang from CATALOG.items[].id\nname Glass from GLASSES",
    );
    assert!(matches!(p.file.decls[0], Decl::Name { .. }));
    let Decl::Name { head, kind } = &p.file.decls[1] else {
        panic!()
    };
    assert!(head.public && !head.export);
    assert!(kind.shared);
    assert_eq!(kind.binder.as_deref(), Some("T"));
    assert_eq!(kind.listed.len(), 3);
    let Decl::Name { head, kind } = &p.file.decls[2] else {
        panic!()
    };
    assert!(head.export && head.public);
    let from = kind.from.as_ref().unwrap();
    assert_eq!(from.constant, "CATALOG");
    assert_eq!(
        from.path,
        vec![
            PathStep::Field("items".into()),
            PathStep::Each,
            PathStep::Field("id".into())
        ]
    );
    let Decl::Name { kind, .. } = &p.file.decls[3] else {
        panic!()
    };
    assert_eq!(kind.from.as_ref().unwrap().constant, "GLASSES");
    assert!(kind.from.as_ref().unwrap().path.is_empty());
}

#[test]
fn builder_declarations() {
    let p = ok(
        "builder B {\n  rate: f64 in 0...1 = 0.5,\n  op: [new Op],\n  mod: [Op: Edge max 4],\n  tap: [Tap min 1 max 3],\n  curve: (f64 in 0...1) -> f64 in 0...1,\n  gain: Param<f64>?,\n  nested: [Op: Inner],\n  row: [Col<T>: T]\n}",
    );
    let Decl::Builder { head, fields } = &p.file.decls[0] else {
        panic!()
    };
    assert_eq!(head.name, "B");
    assert_eq!(fields.len(), 8);
    assert!(matches!(p.ast[fields[1].field_type].kind, TypeKind::List { .. }));
}

#[test]
fn range_types() {
    let p = ok("record R { a: f64 in -1...1, b: int in 0...MAX, c: f64 in 0...1? }");
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(matches!(p.ast[fields[0].field_type].kind, TypeKind::Ranged { .. }));
    let TypeKind::Optional(inner) = p.ast[fields[2].field_type].kind else {
        panic!("the ? covers the range")
    };
    assert!(matches!(p.ast[inner].kind, TypeKind::Ranged { .. }));
    ok("type Unit = f64 in 0...1\nfn f(x: f64 in 0...1) -> f64 in 0...1 { return x }");
    ok("fn f() { let k: f64 in 0...1 = 0.5 }");
}

#[test]
fn list_limits() {
    let p = ok("builder B { a: [T min 2], b: [T last 3], c: [T min 1 max 4] }");
    let Decl::Builder { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    let TypeKind::List { min, last, max, .. } = &p.ast[fields[2].field_type].kind else {
        panic!()
    };
    assert!(min.is_some() && max.is_some() && last.is_none());
    let TypeKind::List { last, .. } = &p.ast[fields[1].field_type].kind else {
        panic!()
    };
    assert!(last.is_some());
}

#[test]
fn file_declarations() {
    let p = ok(
        "file TEXT: String = \"a.txt\"\npub file CAT: [Item] = \"cat.json\"\nfile ALL: [String: Item] = \"items/*.json\"",
    );
    let Decl::File {
        head,
        decl_type: _,
        path,
    } = &p.file.decls[1]
    else {
        panic!()
    };
    assert!(head.public);
    assert_eq!(path, "cat.json");
}

#[test]
fn language_block() {
    let p =
        ok("language B {\n  fn check(p: B) -> [Problem] { return [] }\n  fn init(p: B) -> State { return State() }\n}");
    let Decl::Language { head, hooks } = &p.file.decls[0] else {
        panic!()
    };
    assert_eq!(head.name, "B");
    assert_eq!(hooks.len(), 2);
    ok("pub language B {\n}");
}

#[test]
fn new_types_and_cases() {
    ok("union Step { one(k: new Key<T>, make: (Bag) -> T), many(made: [Key<T>: (Bag) -> T]), keep((Bag) -> bool) }");
    ok("fn step(p: B, n: new Op) -> B { return p }");
}

#[test]
fn the_words_are_words_only_where_the_spec_says() {
    ok(
        "fn f(p: B) -> String { let file = 1\nlet name = 2\nlet from = 3\nlet shared = 4\nlet export = 5\nreturn p.name }",
    );
    ok("record R { name: String, file: String, builder: int, language: int, from: int, shared: bool }");
}

#[test]
fn refusals() {
    assert!(codes("name").contains(&"E001".to_string()));
    assert!(codes("builder B { a: int, }\nbuilder").contains(&"E001".to_string()));
    assert!(
        codes("fn f() { let a = 1...2 }").contains(&"E006".to_string()),
        "`...` is never an expression"
    );
    assert!(codes("record R { a: f64 in 0..1 }").iter().any(|c| c.starts_with('E')));
    assert!(codes("file X = \"a\"").contains(&"E001".to_string()));
    assert!(codes("name Col<T f64>").contains(&"E001".to_string()));
}

#[test]
fn the_formatter_prints_every_construct() {
    roundtrips("name Op");
    roundtrips("export name Col<T in f64, String, bool> shared");
    roundtrips("pub name Lang from CATALOG.items[].id");
    roundtrips("name Glass from GLASSES");
    roundtrips(
        "pub builder B {\n  rate: f64 in 0...1 = 0.5,\n  op: [new Op],\n  tap: [Tap min 1 max 3],\n  last: [Rec last 2],\n  gain: Param<f64>?,\n  row: [Col<T>: T]\n}",
    );
    roundtrips("export builder B { a: int }");
    roundtrips("file TEXT: String = \"a.txt\"\npub file CAT: [Item] = \"cat.json\"");
    roundtrips("pub language B {\n  fn check(p: B) -> [Problem] {\n    return []\n  }\n}");
    roundtrips("union Step { one(k: new Key<T>, make: (Bag) -> T), keep((Bag) -> bool) }");
    roundtrips("fn f(x: f64 in -1...1) -> f64 in 0...1 { return x }");
}

#[test]
fn out_fields_and_param_bounds() {
    let p = ok("record State { out picked: String = \"\", out: int, frames: int }");
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(fields[0].out && !fields[1].out && !fields[2].out);
    assert_eq!(fields[1].name, "out");
    let p = ok("let GAIN = param(50, in: 0...500)\nlet LOW = param(0.5, in: -1...1)");
    let Decl::Const { value, .. } = &p.file.decls[0] else {
        panic!()
    };
    let ExprKind::Call { args, .. } = &p.ast[*value].kind else {
        panic!()
    };
    assert_eq!(args[1].label.as_deref(), Some("in"));
    assert!(matches!(p.ast[args[1].value].kind, ExprKind::Bounds { .. }));
    roundtrips("record State { out picked: String = \"\", frames: int }");
    roundtrips("let GAIN = param(50, in: 0...500)");
    assert!(
        codes("let G = param(50, in: 5)").contains(&"E001".to_string()),
        "in: takes lo...hi"
    );
}

#[test]
fn out_path_fields_read_a_path_of_the_state() {
    let p = ok("record State { osc: Osc, out gain = osc.level, out depth = osc.mod.depth, n: int }");
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(fields[1].out && fields[2].out);
    assert_eq!(fields[1].name, "gain");
    assert!(matches!(&p.ast[fields[1].field_type].kind, TypeKind::Path(parts) if parts == &["osc", "level"]));
    assert!(matches!(&p.ast[fields[2].field_type].kind, TypeKind::Path(parts) if parts.len() == 3));
    assert!(fields[1].default.is_none());
    roundtrips("record State { osc: Osc, out gain = osc.level }");
}

#[test]
fn out_path_needs_out_and_a_plain_path() {
    // `out` alone marks a path; a plain field has its type, and a path has no index, call or literal.
    assert!(!codes("record State { gain = osc.level }").is_empty());
    assert!(!codes("record State { out gain = osc[0].level }").is_empty());
    assert!(!codes("record State { out gain = osc.level() }").is_empty());
    assert!(!codes("record State { out gain = }").is_empty());
}

#[test]
fn docs_ride_on_parameters_and_fields() {
    let p = ok(
        "record State {\n/// The level.\nout level: f64 = 0.0, n: int }\nfn f(\n/// Gain in decibels.\ngain: f64, plain: int) {}",
    );
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert_eq!(fields[0].doc.as_deref(), Some("The level."));
    assert_eq!(fields[1].doc, None);
    let Decl::Fn(f) = &p.file.decls[1] else { panic!() };
    assert_eq!(f.params[0].doc.as_deref(), Some("Gain in decibels."));
    assert_eq!(f.params[1].doc, None);
    roundtrips("record State {\n/// The level.\nout level: f64 = 0.0 }");
}

// The `///` above an enum member or a union case rides on it, as it does on a field; a stray one
// (a blank line between it and the member) does not, because the lexer drops it there too.
#[test]
fn docs_ride_on_members_and_cases() {
    let p = ok(
        "enum E {\n/// The first.\na, /// Not a doc: it follows a token on its line.\nb,\n/// Stray: a blank line follows.\n\nc\n}\nunion U {\n/// Goes.\ngo(x: f64),\nstop\n}",
    );
    let Decl::Enum { members, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert_eq!(members[0].doc.as_deref(), Some("The first."));
    assert_eq!(members[1].doc, None); // the `///` after `a,` follows a token: not a doc
    assert_eq!(members[2].doc, None); // a blank line between: the lexer dropped it
    let Decl::Union { cases, .. } = &p.file.decls[1] else {
        panic!()
    };
    assert_eq!(cases[0].doc.as_deref(), Some("Goes."));
    assert_eq!(cases[1].doc, None);
    // The formatter keeps the doc lines: the formatted file still carries them, and parses and
    // formats again to itself.
    let body = "enum E {\n/// The first.\na,\nb\n}\nunion U {\n/// Goes.\ngo(x: f64),\nstop\n}";
    let out = format(&format!("bench 1\n{body}\n")).unwrap_or_else(|e| panic!("{body:?} did not format: {e:?}"));
    assert!(out.contains("/// The first."), "{out}");
    assert!(out.contains("/// Goes."), "{out}");
    roundtrips(body);
}

// `[host.persist]`: `persist` marks a field, with `out` in either order for the checker to refuse; it stays a name.
#[test]
fn persist_marks_a_field_and_stays_a_name() {
    let p = ok(
        "record State {\n/// Kept.\npersist n: int = 0, persist: int, persist out a: int, out persist b: int, c: int }",
    );
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    let flags: Vec<(&str, bool, bool)> = fields.iter().map(|f| (f.name.as_str(), f.persist, f.out)).collect();
    assert_eq!(
        flags,
        [
            ("n", true, false),
            ("persist", false, false),
            ("a", true, true),
            ("b", true, true),
            ("c", false, false)
        ]
    );
    assert_eq!(fields[0].doc.as_deref(), Some("Kept."));
    let out =
        format("bench 1\nrecord S { persist n: int = 0, persist out m: [int max 2], out persist k: int }\n").unwrap();
    for want in ["persist n: int = 0", "persist out m: [int max 2]", "persist out k: int"] {
        assert!(out.contains(want), "{want}: {out}");
    }
}

// `[host.keep]`: `keep` marks a field, and stays a name, like `persist`.
#[test]
fn keep_marks_a_field_and_stays_a_name() {
    let p = ok("record State { keep n: int = 0, keep: int, keep out a: int, out keep b: int, persist keep c: int }");
    let Decl::Record { fields, .. } = &p.file.decls[0] else {
        panic!()
    };
    let flags: Vec<(&str, bool, bool, bool)> = fields
        .iter()
        .map(|f| (f.name.as_str(), f.keep, f.persist, f.out))
        .collect();
    assert_eq!(
        flags,
        [
            ("n", true, false, false),
            ("keep", false, false, false),
            ("a", true, false, true),
            ("b", true, false, true),
            ("c", true, true, false)
        ]
    );
    let out = format("bench 1\nrecord S { keep n: int = 0, out keep m: [int max 2], keep persist k: int }\n").unwrap();
    for want in ["keep n: int = 0", "keep out m: [int max 2]", "persist keep k: int"] {
        assert!(out.contains(want), "{want}: {out}");
    }
}

// `[port.case-max]`: a union event input's type may name cases and their own limits.
#[test]
fn per_case_limits_in_a_list_type() {
    let p = ok("language B { fn step(st: inout S, p: B, ev: [Ev max 8, pick max 4, simplify max N]) {} }");
    let Decl::Language { hooks, .. } = &p.file.decls[0] else {
        panic!()
    };
    let TypeKind::List { max, cases, .. } = &p.ast[hooks[0].params[2].param_type].kind else {
        panic!()
    };
    assert!(max.is_some());
    let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["pick", "simplify"]);
    assert!(matches!(p.ast[cases[0].max].kind, ExprKind::Int { .. }));
    assert!(matches!(p.ast[cases[1].max].kind, ExprKind::Ident(_)));
    // A list with none has none.
    let q = ok("record R { a: [Ev max 8] }");
    let Decl::Record { fields, .. } = &q.file.decls[0] else {
        panic!()
    };
    let TypeKind::List { cases, .. } = &q.ast[fields[0].field_type].kind else {
        panic!()
    };
    assert!(cases.is_empty());
}

#[test]
fn per_case_limits_are_refused_when_malformed() {
    assert!(!codes("record R { a: [Ev max 8, pick] }").is_empty());
    assert!(!codes("record R { a: [Ev max 8, pick 4] }").is_empty());
    assert!(!codes("record R { a: [Ev max 8, pick max] }").is_empty());
    assert!(!codes("record R { a: [Ev max 8, pick last 4] }").is_empty());
    assert!(!codes("record R { a: [K: V max 8, pick max 4] }").is_empty());
    assert!(codes("record R { a: [Ev max 8, pick max 4] }").is_empty());
}

#[test]
fn per_case_limits_format_and_roundtrip() {
    roundtrips("record R { a: [Ev max 8, pick max 4, simplify max N] }");
    let out = format("bench 1\nrecord R { a: [Ev max 8,pick max 4] }\n").unwrap();
    assert!(out.contains("[Ev max 8, pick max 4]"), "{out}");
}
