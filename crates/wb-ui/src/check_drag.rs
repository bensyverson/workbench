//! The render check of a view's drags (`[render.check]`; the retired JS view module's check-drag.js). For each handle in a
//! rendered view, every record the page could send is made as the page makes it (`drag.rs`) and asked
//! of the Control's judge (`Control::judge`, by type and range with no build): each target that fits,
//! each phase, and for a point the frame's corners and center. It cannot see layout, so it cannot tell
//! that a target can be reached. Findings: a drag the host refuses (W009), one that can never send
//! (W012), a point in a view with no frame (W007) and a sample of a view with over 2,000 records (W013).

use crate::controls::{Control, Record};
use crate::dom::DomNode;
use crate::drag::{DragPhase, DragSpec, OverValue, overs_for};
use crate::dragger::Sent;
use crate::findings::Finding;
use crate::node::Extent;
use crate::view::View;
use bench_check::Checked;
use std::collections::BTreeMap;

/// The most records one view's drags are judged on at once; past it a sample is.
pub const DRAG_RECORD_CAP: usize = 2000;

/// What the check of one view's drags found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DragCheck {
    pub findings: Vec<Finding>,
    /// The records judged, in the order they were made (a sample when there were too many).
    pub judged: Vec<Sent>,
    /// How many records the drags can send.
    pub total: usize,
}

fn finding(code: &'static str, message: String, fix: &str) -> Finding {
    Finding {
        code,
        message,
        fix: fix.into(),
    }
}

/// The frame's corners and center.
fn points_of(e: &Extent) -> [[f64; 2]; 5] {
    let (a, b) = (e.min, e.max);
    [
        a,
        [a[0], b[1]],
        [b[0], a[1]],
        b,
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
    ]
}

/// A step that visits every index of `total` once, far from its start each time, so that a sample's
/// first picks are spread over handles, targets and phases alike.
fn stride(total: usize) -> usize {
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let mut step = ((total as f64 * 0.618_033_988_7).floor() as usize).max(1);
    while gcd(step, total) != 1 {
        step += 1;
    }
    step
}

fn drags(ck: &Checked, root: &DomNode, out: &mut Vec<DragSpec>, findings: &mut Vec<Finding>) {
    if root.holds.is_none()
        && let Some(g) = &root.gestures
        && let Some(v) = &g.drag
    {
        match DragSpec::read(ck, v, g.start) {
            Ok(spec) => {
                if !out.iter().any(|s| s.is_dragged(v)) {
                    out.push(spec);
                }
            }
            Err(r) => findings.push(finding(
                "W009",
                format!("a drag the host refuses: {} {}", r.code, r.message),
                "write `drag: drag(<input>, <Record>(<fields>))` with a record of the input's type",
            )),
        }
    }
    for k in &root.kids {
        drags(ck, k, out, findings);
    }
}

/// Checks the drags of one rendered view. `controls` are the page's; `extent` is the one the view is
/// shown in, where a point is judged.
pub fn check_drags(ck: &Checked, view: &View, controls: &[Control], extent: Option<&Extent>) -> DragCheck {
    let mut out = DragCheck::default();
    let Some(root) = view.dom() else { return out };
    let mut specs = Vec::new();
    drags(ck, root, &mut specs, &mut out.findings);
    let frame = extent.filter(|e| e.is_box());

    let mut sends: Vec<Sent> = Vec::new();
    for spec in &specs {
        let name = &spec.control;
        if spec.schema.point().is_some() && frame.is_none() {
            out.findings.push(finding(
                "W007",
                format!("a drag of `{name}` has a point of the view's frame, and this view has no frame"),
                "give the view a frame (`-> Node @ <frame>`), or leave the point out of the record",
            ));
            continue;
        }
        let mut fitting: Vec<OverValue> = Vec::new();
        for o in overs_for(ck, view, spec).into_iter().filter(|o| spec.fits(o)) {
            if !fitting.contains(&o) {
                fitting.push(o);
            }
        }
        let need = spec.needs_target();
        if need && fitting.is_empty() {
            let slots: Vec<String> = spec.schema.slots().map(|f| format!("`{}`", f.name)).collect();
            out.findings.push(finding(
                "W012",
                format!(
                    "a drag of `{name}` needs a target, and no `over` in the view gives a value for {} (not on or inside the dragged thing), so it can never send",
                    slots.join(" or ")
                ),
                "draw an element with `over: over(<value>)` of the type of one of those fields, outside the dragged thing",
            ));
            continue;
        }
        let targets: Vec<Option<&OverValue>> = if need {
            fitting.iter().map(Some).collect()
        } else {
            vec![None]
        };
        let points: Vec<Option<[f64; 2]>> = match (spec.schema.point(), frame) {
            (Some(_), Some(e)) => points_of(e).into_iter().map(Some).collect(),
            _ => vec![None],
        };
        let phases: Vec<DragPhase> = if spec.schema.phase().is_some() {
            let mut p = vec![DragPhase::Preview, DragPhase::Commit, DragPhase::Cancel];
            if need {
                p.push(DragPhase::Outside);
            }
            p
        } else {
            vec![DragPhase::Commit]
        };
        for over in &targets {
            for point in &points {
                for phase in &phases {
                    sends.push(Sent {
                        control: name.clone(),
                        record: spec.record(*over, *point, *phase),
                        phase: phase.play(),
                    });
                }
            }
        }
    }

    out.total = sends.len();
    out.judged = if sends.len() > DRAG_RECORD_CAP {
        let step = stride(sends.len());
        (0..DRAG_RECORD_CAP)
            .map(|i| sends[(i * step) % sends.len()].clone())
            .collect()
    } else {
        sends
    };
    if out.total > out.judged.len() {
        out.findings.push(finding(
            "W013",
            format!(
                "the view's drags can send {} records, above {DRAG_RECORD_CAP}, so the check judged a sample of {DRAG_RECORD_CAP} and left {} unjudged",
                out.total,
                out.total - DRAG_RECORD_CAP
            ),
            "fewer handles or targets in one view would be judged whole; a record the host refuses is still refused when it is sent",
        ));
    }

    // the records refused, by Control and code: one finding each
    struct Refused {
        record: Record,
        message: String,
        code: &'static str,
        count: usize,
    }
    let mut refused: BTreeMap<(String, &'static str), Refused> = BTreeMap::new();
    for s in &out.judged {
        let Some(control) = controls.iter().find(|c| c.name == s.control) else {
            continue;
        };
        if let Err(r) = control.judge(&s.record) {
            refused
                .entry((s.control.clone(), r.code))
                .and_modify(|x| x.count += 1)
                .or_insert(Refused {
                    record: s.record.clone(),
                    message: r.message,
                    code: r.code,
                    count: 1,
                });
        }
    }
    for ((name, _), r) in refused {
        let of = out.judged.iter().filter(|s| s.control == name).count();
        let more = if r.count > 1 {
            format!(" (and {} more of the {of} records it can send)", r.count - 1)
        } else {
            String::new()
        };
        out.findings.push(finding(
            "W009",
            format!(
                "a drag of `{name}` can send {}, which the host refuses: {} {}{more}",
                r.record.json(),
                r.code,
                r.message
            ),
            "send a record the input takes: every field of its type, each in its range",
        ));
    }
    out
}
