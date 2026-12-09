//! The render check of a view's bound inputs (`[render.check]`; VIEW-CODES.md's W009). A native range or number
//! input holds the values from its `min` to its `max`; the host refuses one outside its target's range, so the
//! input's range must lie inside it. A number sent to a member-typed target is refused outright: the host has no
//! literal for a member from a number (leaf Qa4rM2). A target the Program never writes as a literal at one call is
//! refused too: the host drops every write to it in silence (`[path.literal]`: H011; leaf VJYWgS). The target's own
//! range is the checker's type range ([`target_bounds`]) narrowed by a param's `in:` (`Program::param_range`), which
//! the page lays the same way. Only the ends are judged: no value is sent and nothing is built. An element that sends
//! nothing is never judged (gO9SUj, bm7IOu): a disabled input sends nothing, and so does an `<input>` inside an
//! `<svg>` and outside a `foreignObject`, which the browser renders as an inert SVG element with no control in it.

use crate::control_input::{Sends, bind_target, input_sends, literal_for};
use crate::controls_read::field_of;
use crate::dom::DomNode;
use crate::findings::Finding;
use crate::grip_math::Bounds;
use crate::grip_target::{target_bounds, target_member};
use crate::view::View;
use bench_check::{Checked, DeclRef};
use bench_eval::{Program, WriteRefusal};

/// What a browser holds a range input to when it names no `min` and no `max`.
const RANGE_MIN: f64 = 0.0;
const RANGE_MAX: f64 = 100.0;
/// A range input moves by this much when it names no `step`.
const RANGE_STEP: f64 = 1.0;

fn number(node: &DomNode, attr: &str) -> Option<f64> {
    node.attrs
        .get(attr)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
}

/// The least and greatest value a person can leave a bound input at, as a browser models it
/// (the retired JS view module's `inputStates`): a range runs from its `min` to its last step before `max`, a number input has no
/// limit where it names none. An end the element leaves out is the target's (`[gesture.range]`: the page fills it
/// in), and a range with none at either is a browser's 0 to 100. `None` for an input that sends no number.
fn held_range(node: &DomNode, target: &Bounds) -> Option<(f64, f64)> {
    let ty = node.attrs.get("type").map(String::as_str);
    if input_sends(node.tag()?, ty) != Sends::Number {
        return None;
    }
    let min = number(node, "min").or(target.min);
    let max = number(node, "max").or(target.max);
    if ty.is_some_and(|t| t.eq_ignore_ascii_case("range")) {
        let lo = min.unwrap_or(RANGE_MIN);
        let hi = max.unwrap_or(RANGE_MAX).max(lo);
        let own_step = number(node, "step").filter(|s| *s > 0.0);
        let step = own_step.or(target.whole.then_some(1.0)).unwrap_or(RANGE_STEP);
        // float noise on either side of a whole count of steps is not a step more or less, and no value passes `max`
        let steps = ((hi - lo) / step + 1e-9).floor();
        Some((lo, (lo + steps * step).min(hi)))
    } else {
        Some((min.unwrap_or(f64::NEG_INFINITY), max.unwrap_or(f64::INFINITY)))
    }
}

fn show(x: f64) -> String {
    if x.is_finite() {
        x.to_string()
    } else {
        "no limit".into()
    }
}

fn range_text(b: &Bounds) -> String {
    let end = |x: Option<f64>| x.map_or("no limit".to_string(), |x| x.to_string());
    format!("{}...{}", end(b.min), end(b.max))
}

/// Why a write to `address` never lands, however the person moves a control: H011 (`[path.literal]` — the argument is
/// no literal at one call, or the call is several), which the host drops in silence. Probed with the value the place
/// holds now, so a refusal is about the text, never the value; `None` when the place is writable or the probe cannot
/// judge it (a value the write-back would refuse on its own is the range check's). The panel path of the render check
/// asks it too (leaf VJYWgS).
pub fn unwritable(ck: &Checked, program: &mut Program, address: &str) -> Option<WriteRefusal> {
    let held = program.value_at(address)?;
    let literal = field_of(ck, &held).and_then(|f| literal_for(Some(&f), &f))?;
    let refusal = program
        .write_back(address, literal, &|f| Some(ck.file(f).text.clone()))
        .err()?;
    matches!(
        refusal,
        WriteRefusal::NoPlace | WriteRefusal::Computed | WriteRefusal::Several
    )
    .then_some(refusal)
}

/// The W009 that refuses a bound input over a target the host would drop every write to (leaf VJYWgS).
pub fn never_writes(address: &str, problem: WriteRefusal) -> Finding {
    Finding {
        code: "W009",
        message: format!("an input bound to `{address}` can never write: {}", problem.meaning()),
        fix: "write a literal at the field's step where the Program is built, or bind the input to a place the Program writes as a literal".into(),
    }
}

fn walk(ck: &Checked, node: &DomNode, program: &mut Program, own: DeclRef, in_svg: bool, out: &mut Vec<Finding>) {
    // the browser's reading of the tree: an input inside an `<svg>` (outside a `foreignObject`) is an inert
    // SVG element, and a disabled input is not operable; neither sends anything (gO9SUj, bm7IOu)
    let in_svg = match node.tag() {
        Some("svg") => true,
        Some("foreignObject") => false,
        _ => in_svg,
    };
    let sends_something = !in_svg && !node.attrs.contains_key("disabled");
    if sends_something
        && node.holds.is_none()
        && let Some(g) = node.gestures.as_ref().and_then(|g| g.on.as_ref())
        && let Some(address) = bind_target(ck, g)
    {
        let ty = node.attrs.get("type").map(String::as_str);
        let sends = node.tag().map(|t| input_sends(t, ty));
        if sends == Some(Sends::Number)
            && let Some(d) = target_member(ck, own, &address)
        {
            // a member-typed target (leaf Qa4rM2): the host has no literal for a member from a number
            // (`literal_for` of `Field::Num` writes a float), so the write is dropped and the check refuses it
            out.push(Finding {
                code: "W009",
                message: format!(
                    "an input bound to `{address}` can only send a number, but `{address}` holds a member of `{}`, which no number writes",
                    ck.decl_name(d).unwrap_or("the member type")
                ),
                fix: "bind the input to a number target, or pick the member in a `select` that lists its options".into(),
            });
        } else if let Some(problem) = unwritable(ck, program, &address) {
            // a target with no literal to write (leaf VJYWgS): the host drops every write to it, so the check
            // refuses the bind and says why
            out.push(never_writes(&address, problem));
        } else {
            let mut target = target_bounds(ck, own, &address);
            if let Ok(Some((a, b))) = program.param_range(&address) {
                target = target.within(a, b);
            }
            if let Some((lo, hi)) = held_range(node, &target) {
                let below = target.min.is_some_and(|m| lo < m);
                let above = target.max.is_some_and(|m| hi > m);
                if below || above {
                    out.push(Finding {
                        code: "W009",
                        message: format!(
                            "an input bound to `{address}` can send {}...{}, outside the target's range {}, which the host refuses",
                            show(lo),
                            show(hi),
                            range_text(&target)
                        ),
                        fix: "narrow the input's `min` and `max` to the target's range, or leave them out to take it".into(),
                    });
                }
            }
        }
    }
    for k in &node.kids {
        walk(ck, k, program, own, in_svg, out);
    }
}

/// Checks the bound inputs of one rendered view, whose Program's builder is `own`.
pub fn check_binds(ck: &Checked, view: &View, program: &mut Program, own: DeclRef) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(root) = view.dom() {
        walk(ck, root, program, own, false, &mut out);
    }
    out
}
