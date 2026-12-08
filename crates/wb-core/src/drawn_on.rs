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
/// view that reads none of it is not drawn again as the run moves). The page's text widths are not in it: an answer
/// re-solves a panel's held tree (`settle`), not through a draw, and the held tree is the last one drawn.
pub(crate) struct DrawnOn {
    text: String,
    files: String,
    cell: (f64, f64),
    canvases: Vec<(u32, (u32, u32))>,
    reads: StateReads,
    parts: Vec<Val>,
}

/// The parts of a view's input that are not the state, which the host knows.
pub(crate) struct Inputs<'i> {
    pub text: &'i str,
    pub files: &'i str,
    pub cell: (f64, f64),
    pub canvases: Vec<(u32, (u32, u32))>,
}

impl DrawnOn {
    /// What the view `view` of `ck` (the text `inputs.text` checked) reads now, on `state`. `last`, the key it was drawn
    /// on before, lends what it found the view reads when the text is the same.
    pub fn new(ck: &Checked, view: &str, inputs: Inputs<'_>, state: &Val, last: Option<&DrawnOn>) -> DrawnOn {
        let reads = match last {
            Some(l) if l.text == inputs.text => l.reads.clone(),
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
