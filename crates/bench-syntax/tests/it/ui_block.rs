//! The `ui` block's syntax (VIEWS.md `[ui.block]`): its entries as parser words. The checker's
//! rules are tested in bench-check.

use bench_syntax::ast::*;
use bench_syntax::format::format;
use bench_syntax::parse;

fn ok(body: &str) -> bench_syntax::Parsed {
    let src = format!("bench 1\n{body}\n");
    let p = parse(&src);
    assert!(p.ok(), "{body:?}: {:?}", p.diagnostics);
    p
}

const BLOCK: &str = "pub ui B {
  /// Section
  /// A cross-section.
  fn section(st: S, p: B, v: View) -> Node @ F { return text(\"x\") }
  fn rows(st: S, p: B, v: View) -> Box { return col(.(), []) }
  frame F(st: S, p: B) -> Extent { return Extent(min: vec2(0, 0), max: vec2(1, 1)) }
  /// Pick a row
  control choose = .record
  control level = .number(step: 0.5, look: .knob)
  preview wide() -> (S, B) { return (S(), B()) }
}";

#[test]
fn a_ui_block_is_entries_in_order() {
    let p = ok(BLOCK);
    let Decl::Ui { head, entries } = &p.file.decls[0] else {
        panic!("{:?}", p.file.decls[0])
    };
    assert_eq!(head.name, "B");
    assert!(head.public);
    assert_eq!(entries.len(), 6);
    let UiEntry::Fn(f) = &entries[0] else { panic!() };
    assert_eq!(f.head.name, "section");
    assert_eq!(f.head.doc.as_deref(), Some("Section\nA cross-section."));
    assert!(matches!(&entries[1], UiEntry::Fn(f) if f.head.name == "rows"));
    assert!(matches!(&entries[2], UiEntry::Frame(f) if f.head.name == "F"));
    assert!(
        matches!(&entries[3], UiEntry::Control { head, .. } if head.name == "choose" && head.doc.as_deref() == Some("Pick a row"))
    );
    assert!(matches!(&entries[4], UiEntry::Control { head, .. } if head.name == "level"));
    assert!(matches!(&entries[5], UiEntry::Preview { f, .. } if f.head.name == "wide" && f.params.is_empty()));
}

#[test]
fn a_word_that_is_no_entry_is_kept_for_the_checker() {
    let p = ok("ui B {\n  grip drag = .length(to: p.a)\n  fn v(st: S, p: B, v: View) -> Node { return text(\"\") }\n}");
    let Decl::Ui { entries, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(matches!(&entries[0], UiEntry::Unknown { word, .. } if word == "grip"));
    assert!(matches!(&entries[1], UiEntry::Fn(_)));
}

#[test]
fn ui_is_still_an_ordinary_name() {
    ok("record R { ui: int }\nfn f(ui: int) -> int { return ui }");
}

#[test]
fn a_broken_entry_is_a_parse_finding() {
    let p = parse("bench 1\nui B {\n  control = .record\n}\n");
    assert!(!p.ok());
    let p = parse("bench 1\nui B {\n  preview a -> (S, B) { return (S(), B()) }\n}\n");
    assert!(!p.ok());
}

#[test]
fn the_formatter_prints_the_block_and_is_idempotent() {
    let src = format!("bench 1\n{BLOCK}\n");
    let once = format(&src).unwrap();
    let again = format(&once).unwrap();
    assert_eq!(once, again);
    assert!(once.contains("pub ui B {"), "{once}");
    assert!(
        once.contains("  /// Section\n  /// A cross-section.\n  fn section("),
        "{once}"
    );
    assert!(once.contains("  frame F(st: S, p: B) -> Extent {"), "{once}");
    assert!(once.contains("  control choose = .record\n"), "{once}");
    assert!(once.contains("  preview wide() -> (S, B) {"), "{once}");
    let q = parse(&once);
    assert!(q.ok(), "{:?}", q.diagnostics);
}

#[test]
fn a_page_entry_is_a_word_and_an_expression() {
    let p = ok(
        "pub ui B {\n  page = .row(items: [(2, .pane(view: patch)), (1, .controls)])\n  fn patch(st: S, p: B, v: View) -> Box { return col(.(), []) }\n}",
    );
    let Decl::Ui { entries, .. } = &p.file.decls[0] else {
        panic!()
    };
    assert!(matches!(&entries[0], UiEntry::Page { .. }), "{:?}", entries[0]);
    let once = format("bench 1\npub ui B {\n  page   = .column(items: [(1, .controls)])\n}\n").unwrap();
    assert!(once.contains("  page = .column(items: [(1, .controls)])\n"), "{once}");
    assert_eq!(once, format(&once).unwrap());
}
