//! `pick` and `drop` on the page (bench/HOST.md `[host.gestures]`, `[host.file-control]`): a browser opens a picker
//! only inside the person's own click, before the core could answer, so the element itself says which Control its
//! click or drop is for, and what the picker filters. The page reads these attributes and nothing else:
//!
//! - `data-wb-pick="<control>"`, with `data-wb-accept` and `data-wb-multiple`: a click opens the picker. An empty name
//!   stops a click on a sender inside such an element from opening it (`[gesture.send]`: the nearest sender wins).
//! - `data-wb-drop="<control>"`: files dropped on the element play into the Control.

use crate::controls::{Control, Kind};
use crate::controls_view::read_generated;
use crate::dom::DomNode;
use crate::node::{Gesture, GestureKind};
use bench_rt::Val;

/// The click attribute.
pub const PICK: &str = "data-wb-pick";
/// The picker's filter, as a browser's `accept` is written.
pub const ACCEPT: &str = "data-wb-accept";
/// Present when the Control takes several files at once.
pub const MULTIPLE: &str = "data-wb-multiple";
/// The drop attribute.
pub const DROP: &str = "data-wb-drop";

/// The text of a `pick` gesture's or a `drop` value's Control: the view package's case or record holds it as its one
/// field; the generated form's is the text itself.
fn name_of(v: &Val) -> Option<&str> {
    match v {
        Val::Str(s) => Some(s),
        Val::Record(r) | Val::Case(r) => match r.fields.first() {
            Some(Val::Str(s)) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

/// The Control a `pick` gesture names.
pub fn picked(g: &Gesture) -> Option<String> {
    (g.kind == GestureKind::Pick).then_some(())?;
    read_generated(g)
        .map(|g| g.control)
        .or_else(|| name_of(&g.val).map(str::to_owned))
}

/// The Control a `drop:` value names.
pub fn dropped(v: &Val) -> Option<String> {
    name_of(v).map(str::to_owned)
}

/// Writes the attributes on every element of `dom` that takes files, from the Controls they name.
pub fn mark_files(dom: &mut DomNode, controls: &[Control]) {
    mark(dom, controls, false);
}

fn mark(d: &mut DomNode, controls: &[Control], in_picker: bool) {
    let mut inside = in_picker;
    if let Some(g) = &d.gestures {
        let pick = g.on.as_ref().and_then(picked);
        let drop = g.drop.as_ref().and_then(dropped);
        // an element with a gesture of its own is the sender of its clicks, not the picker around it
        let blocks = in_picker && pick.is_none() && g.on.is_some();
        if let Some(name) = pick {
            if let Some((accept, multiple)) = file_of(controls, &name) {
                if !accept.is_empty() {
                    d.attrs.insert(ACCEPT.into(), accept.join(","));
                }
                if multiple {
                    d.attrs.insert(MULTIPLE.into(), String::new());
                }
            }
            d.attrs.insert(PICK.into(), name);
            inside = true;
        } else if blocks {
            d.attrs.insert(PICK.into(), String::new());
        }
        if let Some(name) = drop {
            d.attrs.insert(DROP.into(), name);
        }
    }
    for k in &mut d.kids {
        mark(k, controls, inside);
    }
}

fn file_of<'a>(controls: &'a [Control], name: &str) -> Option<(&'a [String], bool)> {
    controls.iter().find(|c| c.name == name).and_then(|c| match &c.kind {
        Kind::File { accept, multiple } => Some((accept.as_slice(), *multiple)),
        _ => None,
    })
}
