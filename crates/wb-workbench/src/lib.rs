//! The workbench composition check (`[wb.check]`): from a built `Workbench` value it reads every
//! part's ports, clock and frames, plans every wire as data and reports what does not fit, at the
//! step that caused it. It runs nothing: the only hook it calls is a part's `clock`.

mod assemble;
mod checks;
mod cx;
mod ends;
mod fit;
mod frames;
mod leaves;
mod page;
mod pagectl;
mod pagekeys;
mod parts;
mod queue;
mod rings;
mod value;
mod wires;

use bench_check::{Checked, FileDiagnostic};
use bench_eval::Program;
use cx::Cx;

pub use value::{Handle, HandleKind, workbenches};
/// The composed record is wb-run's (`wb_run::composed`), so the run and the check share one struct.
pub use wb_run::composed::*;

/// The result of composing one workbench.
pub struct Composition {
    /// The composed record; `None` when a part's own problem stopped the workbench's checks.
    pub record: Option<Composed>,
    pub diagnostics: Vec<FileDiagnostic>,
}

/// Composes the workbench `name` of the built `program`.
pub fn compose(ck: &Checked, program: &mut Program, name: &str) -> Composition {
    let Some(wb) = value::read(ck, program, name) else {
        return Composition {
            record: None,
            diagnostics: vec![cx::finding(
                None,
                wb_base::Severity::Error,
                "S102",
                format!("`{name}` is no workbench"),
                "name a `pub let` of a `Workbench` chain".to_string(),
            )],
        };
    };
    let mut parts = Vec::new();
    let mut part_errors = Vec::new();
    for (pname, site) in &wb.parts {
        match parts::read(ck, program, pname) {
            Ok(p) => {
                if let Err(why) = &p.clock {
                    part_errors.push((*site, pname.clone(), why.clone()));
                }
                parts.push(p);
            }
            Err(why) => part_errors.push((*site, pname.clone(), why)),
        }
    }
    let mut cx = Cx {
        ck,
        wb: &wb,
        parts,
        diags: Vec::new(),
    };
    for (site, part, why) in &part_errors {
        cx.error(
            *site,
            "S128",
            format!("part `{part}`: its clock cannot be read: {why}"),
            "a part's `clock(p)` gives `.tick(seconds: <s>)`, `.frame` or `.demand`, with a tick above a microsecond",
        );
    }
    if !part_errors.is_empty() {
        return Composition {
            record: None,
            diagnostics: cx.diags,
        };
    }
    let planned = wires::check(&mut cx);
    wires::loops(&mut cx, &planned);
    let queues: Vec<Option<QueueRec>> = planned.iter().map(|p| checks::options(&mut cx, p)).collect();
    checks::shared(&mut cx, &planned, &queues);
    checks::required(&mut cx);
    checks::param_wires(&mut cx);
    checks::clock(&mut cx);
    page::check(&mut cx);
    let page_controls = pagectl::check(&mut cx);
    pagekeys::check(&mut cx, &page_controls);
    let mut graph = frames::build(&mut cx);
    let conversions = frames::plan(&mut cx, &mut graph, &planned);
    let page = page::stacks(&mut cx, &mut graph);
    let failed = cx
        .diags
        .iter()
        .any(|d| d.diagnostic.severity == wb_base::Severity::Error);
    let record =
        (!failed).then(|| assemble::assemble(&cx, &planned, &conversions, &queues, &graph, page, page_controls));
    Composition {
        record,
        diagnostics: cx.diags,
    }
}
