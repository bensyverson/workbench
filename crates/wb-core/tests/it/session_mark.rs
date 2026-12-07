//! The editor side of the Debugger's mark (`Session::mark`, the `MARK` request's far end): the step's source range is
//! painted as a `span_kind::MARK` span in the shown text, only against the text its hash names, and goes with the next edit.

use wb_abi::schema::span_kind;
use wb_abi::{Frame, Span16, text_hash};
use wb_core::Session;
use wb_core::mark::carve;

const TEXT: &str = "bench 1\nfn bend(a: f64) -> f64 {\n    let s = a * 2.0\n    return s + 1.0\n}\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn opened() -> Session {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(TEXT), 0.0);
    s
}

fn range_of(needle: &str) -> (u32, u32) {
    let at = TEXT.find(needle).expect("in the text") as u32;
    (at, at + needle.len() as u32)
}

fn hash() -> u32 {
    text_hash(units(TEXT))
}

fn marks(f: &Frame) -> Vec<(u32, u32)> {
    f.spans
        .iter()
        .filter(|s| s.kind == span_kind::MARK)
        .map(|s| (s.start, s.end))
        .collect()
}

fn well_formed(f: &Frame) {
    for w in f.spans.windows(2) {
        assert!(w[0].end <= w[1].start, "spans overlap or are unsorted: {:?}", f.spans);
    }
    assert!(f.spans.iter().all(|s| s.start < s.end), "{:?}", f.spans);
}

#[test]
fn a_mark_against_the_text_it_hashes_is_painted_as_one_mark_span_among_the_others() {
    let mut s = opened();
    let (a, b) = range_of("return s + 1.0");
    let f = s.mark("a.bench", a, b, hash(), 1.0).expect("a frame");
    assert_eq!(marks(&f), vec![(a, b)]);
    well_formed(&f);
    assert!(
        f.spans.iter().any(|s| s.kind == span_kind::KEYWORD && s.end <= a),
        "the highlighting outside the mark stays"
    );
    assert!(
        f.spans
            .iter()
            .all(|s| s.kind == span_kind::MARK || s.end <= a || s.start >= b),
        "no other span runs through the mark"
    );
    let step = f.edit.expect("the caret goes to the mark, no text changes");
    assert_eq!((step.start, step.del, step.text.len(), step.caret), (a, 0, 0, a));
}

#[test]
fn a_mark_for_a_text_that_has_changed_is_ignored() {
    let mut s = opened();
    let (a, b) = range_of("let s");
    assert!(
        s.mark("a.bench", a, b, hash() ^ 1, 1.0).is_none(),
        "a stale hash paints nothing"
    );
    let f = s.mark("a.bench", a, b, hash(), 3.0).expect("a frame");
    assert_eq!(marks(&f), vec![(a, b)], "the right hash still works after a refusal");
}

#[test]
fn an_edit_takes_the_mark_away() {
    let mut s = opened();
    let (a, b) = range_of("let s");
    s.mark("a.bench", a, b, hash(), 1.0).expect("a frame");
    let f = s.edit(0, 0, &units("// \n"), 2.0).expect("an edit");
    assert!(
        marks(&f).is_empty(),
        "the text moved, so the range means nothing: {:?}",
        f.spans
    );
}

#[test]
fn a_mark_for_a_file_the_page_does_not_hold_is_ignored() {
    let mut s = opened();
    let (a, b) = range_of("let s");
    assert!(s.mark("elsewhere.bench", a, b, hash(), 1.0).is_none());
    assert!(
        s.mark("a.bench", b, a, hash(), 1.0).is_none(),
        "an empty or backwards range is no mark"
    );
    assert!(
        s.mark("a.bench", a, 9_999, hash(), 1.0).is_none(),
        "a range past the text is no mark"
    );
}

#[test]
fn carving_splits_the_spans_a_mark_cuts_and_covers_the_gaps() {
    let kw = |a, b| Span16 {
        start: a,
        end: b,
        kind: span_kind::KEYWORD,
    };
    let out = carve(vec![kw(0, 4), kw(6, 10), kw(12, 20)], 2, 14);
    assert_eq!(
        out,
        vec![
            kw(0, 2),
            Span16 {
                start: 2,
                end: 14,
                kind: span_kind::MARK
            },
            kw(14, 20),
        ]
    );
    // a mark between spans, and one with none around it
    let out = carve(vec![kw(0, 2), kw(8, 9)], 4, 6);
    assert_eq!(out.len(), 3);
    assert_eq!(
        out[1],
        Span16 {
            start: 4,
            end: 6,
            kind: span_kind::MARK
        }
    );
    assert_eq!(
        carve(Vec::new(), 1, 3),
        vec![Span16 {
            start: 1,
            end: 3,
            kind: span_kind::MARK
        }]
    );
}
