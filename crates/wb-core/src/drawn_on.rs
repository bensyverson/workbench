//! What a view was last drawn on (leaf loRuJ5, after fb66fead's `LayerPane` key): a draw on the same is skipped, as it
//! would patch nothing. The one key both hosts of a view use, the single Program's page (`live`) and a workbench file's
//! pane (`live_bench_layer`), so a view is drawn again only when something it reads moved.

use bench_check::{Checked, StateReads};
use bench_eval::Val;
use bench_rt::value::same_value_zero;

/// Everything a view's draw reads: the text in force (its Program value, the functions it calls, its Controls and its
/// Grips' marks are the text's), the version of the package files (`live_bench::version_label`'s hash, so a new set of
/// files never takes an old one's key; empty where the files cannot change), the size of a panel's box, the sizes the
/// page reported for its canvases, and the parts of the state the view and its frame read (`Checked::view_reads`: a
/// view that reads none of it is not drawn again as the run moves) and the params the run has set (a played slider or
/// a wire's delivery: the Program's views read them, and a view that reads no state would not otherwise move). The page's text widths are not in it: an answer
/// re-solves a panel's held tree (`settle`), not through a draw, and the held tree is the last one drawn.
pub(crate) struct DrawnOn {
    text: String,
    files: String,
    cell: (f64, f64),
    canvases: Vec<(u32, (u32, u32))>,
    params: Vec<(String, f64)>,
    reads: StateReads,
    parts: Vec<Val>,
}

/// The parts of a view's input that are not the state, which the host knows.
pub(crate) struct Inputs<'i> {
    pub text: &'i str,
    pub files: &'i str,
    pub cell: (f64, f64),
    pub canvases: Vec<(u32, (u32, u32))>,
    pub params: &'i [(String, f64)],
}

impl DrawnOn {
    /// What the view `view` of `ck` (the text `inputs.text` checked against the files `inputs.files`) reads now, on
    /// `state`. `last`, the key it was drawn on before, lends what it found the view reads when the text and the files
    /// are the same (a package's `ui` block edited alone changes what a view reads under the same text).
    pub fn new(ck: &Checked, view: &str, inputs: Inputs<'_>, state: &Val, last: Option<&DrawnOn>) -> DrawnOn {
        let reads = match last {
            Some(l) if l.text == inputs.text && l.files == inputs.files => l.reads.clone(),
            _ => ck.view_reads(view),
        };
        let parts = match &reads {
            StateReads::Whole => vec![state.clone()],
            StateReads::Paths(paths) => paths.iter().map(|p| part_at(state, p)).collect(),
        };
        DrawnOn {
            text: inputs.text.to_owned(),
            files: inputs.files.to_owned(),
            cell: inputs.cell,
            canvases: inputs.canvases,
            params: inputs.params.to_vec(),
            reads,
            parts,
        }
    }

    /// Whether a draw on `self` would draw what one on `other` did.
    pub fn same(&self, other: &DrawnOn) -> bool {
        self.text == other.text
            && self.files == other.files
            && self.cell == other.cell
            && self.canvases == other.canvases
            && self.params == other.params
            && self.parts.len() == other.parts.len()
            && self.parts.iter().zip(&other.parts).all(|(a, b)| same_value_zero(a, b))
    }
}

/// The value at a field path of `state`; where a step is not a record's field (a shape the path does not fit), the value
/// there, which holds the rest.
fn part_at(state: &Val, path: &[u32]) -> Val {
    let mut at = state;
    for &i in path {
        match at {
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => match r.fields.get(i as usize) {
                Some(v) => at = v,
                None => break,
            },
            _ => break,
        }
    }
    at.clone()
}

#[cfg(test)]
mod tests {
    //! Review probe (rev68c): what a key says a view reads must be what the files in force say.
    use super::*;

    /// A one-view file reading the field `field` of its state.
    fn checked(field: &str) -> Checked {
        bench_check::check_source(&format!(
            "bench 1
use view {{ Node, View, el, text }}
record State {{ a: int, b: int }}
pub builder Synth {{ title: String }}
pub language Synth {{
  fn init(p: Synth) -> State {{ return State(a: 0, b: 0) }}
  fn step(st: inout State, p: Synth) {{ st.a += 1 }}
}}
pub ui Synth {{
  fn v(st: State, p: Synth, w: View) -> Node {{ return text(\"{{st.{field}}}\") }}
}}
"
        ))
    }

    fn inputs<'a>(files: &'a str) -> Inputs<'a> {
        Inputs {
            text: "same text",
            files,
            cell: (0.0, 0.0),
            canvases: Vec::new(),
            params: &[],
        }
    }

    #[test]
    fn a_new_version_of_the_package_files_finds_what_the_view_reads_again() {
        let (before, after) = (checked("a"), checked("b"));
        assert!(before.ok() && after.ok(), "{:?}", before.codes());
        assert_ne!(
            before.view_reads("v"),
            after.view_reads("v"),
            "the two files read different fields"
        );
        let state = Val::Unit;
        let was = DrawnOn::new(&before, "v", inputs("files-1"), &state, None);
        let now = DrawnOn::new(&after, "v", inputs("files-2"), &state, Some(&was));
        assert_eq!(now.reads, after.view_reads("v"), "the key lent the old files' reads");
    }
}
