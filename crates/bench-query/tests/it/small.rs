//! The query on small programs: one behavior each.

use crate::{ENTRY, at, named, offset, text_at};
use bench_check::{MemorySources, check, check_source};
use bench_query::{DeclKind, FitsKind, Miss, NodeKind, Origin, Place, offset_of, query};

#[test]
fn blank_space_and_a_comment_hold_nothing() {
    let c = check_source("bench 1\n\n// a note\nfn f() -> int {\n  return 1\n}\n");
    let blank = offset(&c, ENTRY, "\n\n", 0, 1);
    assert_eq!(
        query(
            &c,
            Place::Offset {
                file: ENTRY,
                byte: blank
            }
        ),
        Err(Miss::Nothing)
    );
    let note = offset(&c, ENTRY, "a note", 0, 2);
    assert_eq!(
        query(
            &c,
            Place::Offset {
                file: ENTRY,
                byte: note
            }
        ),
        Err(Miss::Nothing)
    );
    // and the number on the next line is still found
    assert_eq!(at(&c, ENTRY, "return 1", 0, "return ".len()).kind, NodeKind::Literal);
}

#[test]
fn a_line_and_column_map_to_a_byte_and_past_the_end_to_none() {
    let c = check_source("bench 1\nfn f() -> int {\n  return 1\n}\n");
    assert_eq!(offset_of(&c, ENTRY, 3, 10), Some(offset(&c, ENTRY, "1\n}", 0, 0)));
    assert_eq!(
        offset_of(&c, ENTRY, 3, 11),
        Some(offset(&c, ENTRY, "\n}", 0, 0)),
        "the end of a line"
    );
    assert_eq!(offset_of(&c, ENTRY, 3, 12), None, "past the line's end");
    assert_eq!(offset_of(&c, ENTRY, 9, 1), None, "past the file's end");
    assert_eq!(offset_of(&c, ENTRY, 0, 1), None);
}

#[test]
fn a_caret_just_past_a_word_is_on_it() {
    let c = check_source("bench 1\nfn f(total: int) -> int {\n  return total\n}\n");
    let a = at(&c, ENTRY, "return total", 0, "return total".len());
    assert_eq!(a.kind, NodeKind::Name);
    assert_eq!(text_at(&c, ENTRY, a.span), "total");
}

#[test]
fn a_local_is_declared_where_its_let_is() {
    let c = check_source("bench 1\nfn f() -> int {\n  let total = 3\n  return total + 1\n}\n");
    let used = at(&c, ENTRY, "total + 1", 0, 1);
    assert_eq!(used.kind, NodeKind::Name);
    assert_eq!(used.ty.as_deref(), Some("int"));
    let (file, span) = used.declared.as_ref().and_then(|d| d.at).expect("declared");
    assert_eq!((file, span.start), (ENTRY, offset(&c, ENTRY, "total = 3", 0, 0)));
    let decl = at(&c, ENTRY, "total = 3", 0, 2);
    assert_eq!(decl.kind, NodeKind::Local);
    assert_eq!(decl.ty.as_deref(), Some("int"));
}

#[test]
fn a_records_fields_by_label_doc_and_the_ones_not_given() {
    let src = "bench 1\n/// A point.\nrecord Point {\n  /// Across, in px.\n  x: f64 in 0...100,\n  y: f64 = 0.0,\n}\nfn f() -> f64 {\n  let p = Point(x: 1.5)\n  return p.x\n}\n";
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.codes());
    let v = at(&c, ENTRY, "x: 1.5", 0, 3);
    let slot = v.slot.as_ref().expect("a field");
    assert_eq!(
        (slot.owner.as_str(), slot.name.as_str(), slot.ty.as_str()),
        ("Point", "x", "f64 in 0...100")
    );
    assert_eq!(v.range, Some((0.0, 100.0)));
    assert_eq!(
        v.doc.as_ref().map(|d| (d.text.as_str(), d.of.clone())),
        Some(("Across, in px.", None))
    );
    let fields = v
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Fields)
        .expect("fields not given");
    assert_eq!(fields.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["y"]);
    // reading the field: its doc and its declaration
    let read = at(&c, ENTRY, "p.x", 0, 2);
    assert_eq!(read.kind, NodeKind::Member);
    assert_eq!(read.doc.as_ref().map(|d| d.text.as_str()), Some("Across, in px."));
    let (_, span) = read.declared.as_ref().and_then(|d| d.at).expect("declared");
    assert_eq!(text_at(&c, ENTRY, span), "x", "the site is the field's name");
}

#[test]
fn a_kit_function_lands_on_its_bench_source_and_its_arguments_on_its_parameters() {
    let src = "bench 1\nuse \"shade\" { smoothstep }\nfn f(x: f32) -> f32 {\n  return smoothstep(0.0, 1.0, x)\n}\n";
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.codes());
    let call = at(&c, ENTRY, "smoothstep(0.0", 0, 3);
    let site = call.declared.as_ref().expect("declared");
    assert_eq!(site.origin, Origin::Kit("shade".into()));
    let (file, span) = site.at.expect("the kit's source");
    assert_eq!(text_at(&c, file, span), "smoothstep");
    let arg = at(&c, ENTRY, "1.0, x", 0, 0);
    let slot = arg.slot.as_ref().expect("a parameter");
    assert_eq!(
        (slot.owner.as_str(), slot.name.as_str(), slot.ty.as_str()),
        ("smoothstep", "edge1", "f32")
    );
    let by_name = named(&c, "smoothstep").expect("by name");
    assert_eq!(by_name.kind, NodeKind::Declaration(DeclKind::Fn));
    assert!(
        by_name.ty.as_deref().is_some_and(|t| t.contains("-> f32")),
        "{:?}",
        by_name.ty
    );
}

#[test]
fn a_core_function_is_declared_in_the_core_with_no_file() {
    let c = check_source("bench 1\nfn f(x: f64) -> f64 {\n  return sqrt(x)\n}\n");
    let a = at(&c, ENTRY, "sqrt", 0, 1);
    let site = a.declared.as_ref().expect("declared");
    assert_eq!(site.origin, Origin::Core);
    assert_eq!(site.at, None);
    assert_eq!(site.name, "sqrt");
}

#[test]
fn the_findings_at_a_place_carry_their_edits_and_the_rules_they_cite() {
    let c = check_source("bench 1\nfn f(xs: [int]) -> int {\n  return xs.count()\n}\n");
    let a = at(&c, ENTRY, "count()", 0, 1);
    let found: Vec<&str> = a
        .findings
        .iter()
        .map(|&i| c.diagnostics[i].diagnostic.code.as_str())
        .collect();
    assert_eq!(found, ["A018"]);
    assert!(
        !c.diagnostics[a.findings[0]].diagnostic.edits.is_empty(),
        "with its edit"
    );
    // a warning that cites a rule
    let w = check_source(
        "bench 1\nfn bump(n: inout int) -> int {\n  return n + 1\n}\nfn g() -> int {\n  var k = 1\n  return bump(&k)\n}\n",
    );
    let p = at(&w, ENTRY, "n: inout", 0, 0);
    assert!(p.rules.contains(&"[inout.read-vs-change]".to_owned()), "{:?}", p.rules);
    // and a place with no finding lists none
    assert!(at(&w, ENTRY, "var k = 1", 0, "var k = ".len()).findings.is_empty());
}

#[test]
fn a_name_in_several_files_is_ambiguous_and_a_typo_names_the_nearest() {
    let files = MemorySources::new()
        .with_file("a.bench", "bench 1\npub fn helper() -> int {\n  return 1\n}\n")
        .with_file("b.bench", "bench 1\npub fn helper() -> int {\n  return 2\n}\n");
    let c = check(
        "main.bench",
        "bench 1\nuse \"a.bench\"\nuse \"b.bench\"\nfn f() -> int {\n  return a.helper() + b.helper()\n}\n",
        &files,
    );
    match named(&c, "helper") {
        Err(Miss::Ambiguous(sites)) => assert_eq!(sites.len(), 2),
        other => panic!("{other:?}"),
    }
    // one file named: no longer ambiguous
    let b = bench_query::file_by_path(&c, "b.bench").expect("b");
    let one = query(
        &c,
        Place::Name {
            file: Some(b),
            name: "helper",
        },
    )
    .expect("in b");
    assert_eq!(one.declared.as_ref().and_then(|d| d.at).map(|(f, _)| f), Some(b));
    match named(&c, "helpr") {
        Err(Miss::NotFound { near }) => assert!(near.contains(&"helper".to_owned()), "{near:?}"),
        other => panic!("{other:?}"),
    }
    // the entry's own declaration wins over a package's of the same name
    let own = check(
        "main.bench",
        "bench 1\nuse \"a.bench\" { helper as h }\nfn helper() -> int {\n  return h()\n}\n",
        &files,
    );
    let mine = named(&own, "helper").expect("the entry's");
    assert_eq!(mine.declared.as_ref().and_then(|d| d.at).map(|(f, _)| f), Some(ENTRY));
}

#[test]
fn an_enum_member_by_name_and_a_member_that_is_not_there() {
    let c = check_source("bench 1\n/// How it ends.\nenum Ending {\n  round,\n  square,\n}\n");
    let m = named(&c, "Ending.square").expect("the member");
    assert_eq!(m.kind, NodeKind::EnumMember);
    assert_eq!(
        m.doc.as_ref().map(|d| (d.text.as_str(), d.of.as_deref())),
        Some(("How it ends.", Some("Ending")))
    );
    let all = m
        .fits
        .iter()
        .find(|f| f.kind == FitsKind::Members)
        .expect("the members");
    assert_eq!(all.items.len(), 2);
    match named(&c, "Ending.sqare") {
        Err(Miss::NotFound { near }) => assert_eq!(near, ["Ending.square"]),
        other => panic!("{other:?}"),
    }
}
