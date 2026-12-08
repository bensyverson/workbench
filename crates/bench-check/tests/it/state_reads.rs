//! What part of its state a view reads (`Checked::view_reads`, leaf loRuJ5): the field paths written off its first
//! parameter, in the view and in its frame, or the whole state when the parameter is used any other way. A host keys a
//! view's redraw on those parts, so a view whose parts did not move is not drawn again.

use super::common::accepts;
use bench_check::*;

/// A language whose state nests a record, and a `ui` block holding `body`.
fn ui(body: &str) -> String {
    format!(
        "use \"view\" {{ Node, View, Extent, el, text }}
record Voice {{ phase: f64, note: int }}
record Play {{ voices: [Voice], at: int, last: int }}
record State {{ count: int, play: Play, scope: [f64] }}
pub builder Synth {{ title: String }}
frame box: 2
pub language Synth {{
  fn init(p: Synth) -> State {{ return State(count: 0, play: Play(voices: [], at: 0, last: 0), scope: []) }}
  fn step(st: inout State, p: Synth) {{ st.count += 1 }}
}}
fn show(st: State) -> String {{ return \"{{st.count}}\" }}
fn total(xs: [f64]) -> f64 {{
  var s = 0.0
  for x in xs {{ s += x }}
  return s
}}
pub ui Synth {{
{body}
}}
"
    )
}

fn reads(body: &str, view: &str) -> StateReads {
    accepts(&ui(body)).view_reads(view)
}

#[test]
fn a_view_that_never_names_its_state_reads_none_of_it() {
    let r = reads(
        "  fn plain(st: State, p: Synth, v: View) -> Node { return text(p.title) }",
        "plain",
    );
    assert_eq!(r, StateReads::Paths(vec![]));
}

#[test]
fn a_field_read_off_the_state_is_its_path() {
    let r = reads(
        "  fn n(st: State, p: Synth, v: View) -> Node { return text(\"{st.count}\") }",
        "n",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![0]]));
}

#[test]
fn a_nested_field_is_its_whole_path_and_a_property_ends_it() {
    let r = reads(
        "  fn at(st: State, p: Synth, v: View) -> Node { return text(\"{st.play.at} {st.play.voices.count}\") }",
        "at",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![1, 0], vec![1, 1]]));
}

#[test]
fn a_path_under_another_read_is_covered_by_it() {
    let r = reads(
        "  fn both(st: State, p: Synth, v: View) -> Node { let pl = st.play\n return text(\"{pl.at} {st.play.last}\") }",
        "both",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![1]]));
}

#[test]
fn a_state_passed_whole_is_read_whole() {
    let r = reads(
        "  fn whole(st: State, p: Synth, v: View) -> Node { return text(show(st)) }",
        "whole",
    );
    assert_eq!(r, StateReads::Whole);
}

#[test]
fn a_field_passed_on_is_read_as_that_field() {
    let r = reads(
        "  fn sum(st: State, p: Synth, v: View) -> Node { return text(\"{total(st.scope)}\") }",
        "sum",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![2]]));
}

#[test]
fn a_lambda_that_reads_the_state_counts() {
    let r = reads(
        "  fn lam(st: State, p: Synth, v: View) -> Node { let xs = [1, 2].map((k) => k + st.play.last)\n return text(\"{xs.count}\") }",
        "lam",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![1, 2]]));
}

#[test]
fn the_frame_a_view_draws_in_reads_with_it() {
    let r = reads(
        "  frame box(st: State, p: Synth) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(f64(st.count), 1.0)) }
  fn boxed(st: State, p: Synth, v: View) -> Node @ box { return el(.svg, .(), []) }",
        "boxed",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![0]]));
}

#[test]
fn a_name_no_view_has_is_read_whole() {
    let r = reads(
        "  fn plain(st: State, p: Synth, v: View) -> Node { return text(p.title) }",
        "other",
    );
    assert_eq!(r, StateReads::Whole);
}
