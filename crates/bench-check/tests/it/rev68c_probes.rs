//! Review probes for `Checked::view_reads` (rev68c): reads that must never be missed, each written a way the unit tests
//! of `state_reads.rs` do not.

use super::common::accepts;
use bench_check::*;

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
fn counted(pl: Play) -> int {{ return pl.at }}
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
fn a_loop_over_a_nested_list_reads_that_list() {
    let r = reads(
        "  fn l(st: State, p: Synth, v: View) -> Node { var n = 0.0\n for x in st.play.voices { n += x.phase }\n return text(\"{n}\") }",
        "l",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![1, 0]]));
}

#[test]
fn a_nested_lambda_reading_the_state_counts() {
    let r = reads(
        "  fn lam(st: State, p: Synth, v: View) -> Node { let xs = [1, 2].map((k) => [3].map((j) => j + st.count))\n return text(\"{xs.count}\") }",
        "lam",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![0]]));
}

#[test]
fn a_nested_record_passed_whole_to_a_function_is_that_record() {
    let r = reads(
        "  fn pw(st: State, p: Synth, v: View) -> Node { return text(\"{counted(st.play)}\") }",
        "pw",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![1]]));
}

#[test]
fn a_tuple_made_of_the_state_is_read_whole() {
    let r = reads(
        "  fn tp(st: State, p: Synth, v: View) -> Node { let t = (st, 1)\n return text(\"{t.1}\") }",
        "tp",
    );
    assert_eq!(r, StateReads::Whole);
}

#[test]
fn a_frame_that_passes_the_state_whole_makes_the_view_whole() {
    let r = reads(
        "  frame box(st: State, p: Synth) -> Extent { let s = st\n return Extent(min: vec2(0.0, 0.0), max: vec2(f64(s.count), 1.0)) }
  fn boxed(st: State, p: Synth, v: View) -> Node @ box { return el(.svg, .(), []) }",
        "boxed",
    );
    assert_eq!(r, StateReads::Whole);
}

#[test]
fn an_indexed_element_of_a_state_list_reads_the_list() {
    let r = reads(
        "  fn ix(st: State, p: Synth, v: View) -> Node { return text(\"{st.scope[0]}\") }",
        "ix",
    );
    assert_eq!(r, StateReads::Paths(vec![vec![2]]));
}
