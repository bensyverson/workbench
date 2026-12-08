//! Which findings the author said must not happen. A panel that overflows, wraps or clips is information: a crowded
//! interface may expect it (Ben, 2026-12-08). Two things the author wrote say otherwise: a box sized `.fit` that
//! overflows or clips, and a box sized `.px(n)` that comes out squeezed. Those are faults; a tool reports them as
//! warnings and everything else as notes.

use crate::problems::{Axis, ProblemKind};
use crate::solve::{Problem, SolvedBox};
use crate::tree::every;
use crate::values::{Size, num};

/// One declared box that did not get what it asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub kind: ProblemKind,
    /// The box's place, as the report prints it.
    pub path: String,
    /// What the author wrote: `width .fit`, `height .px(300)`.
    pub declared: String,
    pub detail: String,
}

fn find<'a>(root: &'a SolvedBox, path: &str) -> Option<&'a SolvedBox> {
    every(root).into_iter().find(|b| b.path == path)
}

fn side(axis: Axis) -> &'static str {
    match axis {
        Axis::Wide => "width",
        Axis::High => "height",
    }
}

/// The declared fault a problem of the solver is: the box it is at carries the author's `fit` on the axis it overflows
/// or clips, or the author's `px` on the axis it is squeezed. (The solver keeps a `px` box at its pixels; what it calls
/// squeezed is a slider, a meter or a scrolling box too small to use.)
pub fn fault(root: &SolvedBox, problem: &Problem) -> Option<Fault> {
    // a clipped text is cut across its width
    let axis = problem.axis.unwrap_or(Axis::Wide);
    let wants = |size: Option<Size>| match (problem.kind, size) {
        (ProblemKind::Overflow | ProblemKind::Clipped, Some(Size::Fit)) => Some(".fit".to_owned()),
        (ProblemKind::Squeezed, Some(Size::Px(n))) => Some(format!(".px({})", num(n))),
        _ => None,
    };
    problem.paths.iter().find_map(|path| {
        let b = find(root, path)?;
        let size = match axis {
            Axis::Wide => b.props.width(),
            Axis::High => b.props.height(),
        };
        Some(Fault {
            kind: problem.kind,
            path: (*path).to_string(),
            declared: format!("{} {}", side(axis), wants(size)?),
            detail: problem.detail.clone(),
        })
    })
}

/// Every declared fault of a solved panel's problems.
pub fn faults(root: &SolvedBox, problems: &[Problem]) -> Vec<Fault> {
    problems.iter().filter_map(|p| fault(root, p)).collect()
}
