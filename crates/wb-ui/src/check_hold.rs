//! The render check of a view's holds (`[render.check]`, `[gesture.hold]`; VIEW-CODES.md's W009). The checker holds a literal
//! index to its Control's places; a computed one is judged here, on the tree a render made: a `hold(<input>, <index>)` whose index
//! is not a place of its Control sends nothing, which a person would see as a key that does not sound.

use crate::controls::{Control, Kind};
use crate::controls_hold::{ROLE_PLACE, press_of};
use crate::controls_view::read_generated;
use crate::dom::DomNode;
use crate::findings::Finding;
use crate::view::View;

fn walk(node: &DomNode, controls: &[Control], out: &mut Vec<Finding>) {
    if node.holds.is_none()
        && let Some(g) = node.gestures.as_ref().and_then(|g| g.on.as_ref())
        && let Some(held) = read_generated(g)
        && let Some(n) = held.role.strip_prefix(ROLE_PLACE)
        && let Some(c) = controls.iter().find(|c| c.name == held.control)
        && press_of(controls, g).is_none()
    {
        let places = match &c.kind {
            Kind::Triggers { first, count, .. } => format!("{first}...{}", first + *count as i64 - 1),
            Kind::Buttons { buttons, .. } => format!("0...{}", buttons.len() as i64 - 1),
            _ => String::new(),
        };
        let message = if places.is_empty() {
            format!(
                "`hold` of `{}` is on a Control that is neither `.triggers` nor `.buttons`",
                held.control
            )
        } else {
            format!(
                "`hold({}, {n})` is not a place of the Control, whose places are {places}, so it sends nothing",
                held.control
            )
        };
        out.push(Finding {
            code: "W009",
            message,
            fix: "compute an index inside the Control's places, or write `.clamped()` where the nearest is right"
                .into(),
        });
    }
    for k in &node.kids {
        walk(k, controls, out);
    }
}

/// Checks the holds of one rendered view against the Controls the page plays.
pub fn check_holds(view: &View, controls: &[Control]) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(root) = view.dom() {
        walk(root, controls, &mut out);
    }
    out
}
