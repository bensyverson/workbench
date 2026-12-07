//! The buttons and triggers of the generated controls view are held, not clicked (kit/page/host's
//! `hold()`): the press sends down, the release, a cancelled pointer or a lost capture sends up, one
//! record each, and the release is never skipped. The kit's own gesture (`GestureKind::Hold`) has no
//! VIEWS.md case, so it stays inside the generated view; `Held` is the state it needs: which pointer
//! holds which button, so a chord keeps its other buttons and a release still arrives when the
//! button's node was removed under the pointer.

use crate::control_input::Routed;
use crate::controls::{Control, Field, FieldTy, Kind, Record};
use crate::controls_view::{Generated, read_generated};
use crate::node::GestureKind;
use crate::play::Phase;
use crate::view::View;
use std::collections::BTreeMap;
use wb_abi::Event;
use wb_abi::schema::event;

/// What one pointer holds: the Control, its instance's key and the role (`button:<name>` or
/// `trigger:<n>`).
#[derive(Clone, Debug, PartialEq)]
struct Press {
    control: String,
    key: Option<String>,
    role: String,
}

/// The held buttons and triggers of one generated controls view, by pointer.
#[derive(Debug, Default)]
pub struct Held {
    pointers: BTreeMap<u32, Press>,
}

impl Held {
    pub fn new() -> Held {
        Held::default()
    }

    /// Whether a pointer holds something.
    pub fn is_held(&self) -> bool {
        !self.pointers.is_empty()
    }

    /// Hears a pointer event. A press on a held button of the generated view sends its record down; a
    /// release, a cancel or a lost capture of a pointer that holds one sends it up (whatever node the
    /// event names). `None` when the event is neither, or sends nothing (the button is held by another
    /// pointer too, as `hold()` skips a state that did not change).
    pub fn route(&mut self, controls: &[Control], view: &View, ev: &Event) -> Option<Routed> {
        match ev.kind {
            event::POINTER_DOWN => {
                let holder = view.holders(ev.target).into_iter().find(|h| h.gestures.on.is_some())?;
                let g = holder.gestures.on.as_ref().filter(|g| g.kind == GestureKind::Hold)?;
                let Generated { control, role, key, .. } = read_generated(g)?;
                controls.iter().find(|c| c.name == control)?;
                let press = Press { control, key, role };
                // a new press by a pointer that holds one says the last was let go
                let before = self.pointers.insert(ev.pointer, press.clone());
                // (one event sends one record: when the old press was another Control's or a trigger, its
                // release is not sent; the same buttons Control's record holds both states)
                match before {
                    Some(old) if old == press => None,
                    _ => self.record(controls, &press, true),
                }
            }
            event::POINTER_UP | event::POINTER_CANCEL => {
                let press = self.pointers.remove(&ev.pointer)?;
                self.record(controls, &press, false)
            }
            _ => None,
        }
    }

    /// Whether any pointer holds `role` of the Control (and instance).
    fn holds(&self, p: &Press, role: &str) -> bool {
        self.pointers
            .values()
            .any(|h| h.control == p.control && h.key == p.key && h.role == role)
    }

    /// The record of a press going `down` or up, from what is held now, or `None` when nothing changed.
    fn record(&self, controls: &[Control], p: &Press, down: bool) -> Option<Routed> {
        let c = controls.iter().find(|c| c.name == p.control)?;
        let mut record = match &c.kind {
            Kind::Buttons { buttons, .. } => {
                let name = p.role.strip_prefix("button:")?;
                // the button is still held by another pointer (or, for a press, already was): no change
                let others = self
                    .pointers
                    .values()
                    .filter(|h| h.control == p.control && h.key == p.key && h.role == p.role)
                    .count();
                if (down && others > 1) || (!down && others > 0) {
                    return None;
                }
                let mut r = Record::new();
                for n in buttons {
                    r.set(n, Field::Bool(self.holds(p, &format!("button:{n}"))));
                }
                debug_assert!(buttons.iter().any(|b| b == name));
                r
            }
            Kind::Triggers { first, .. } => {
                let index = *first + p.role.strip_prefix("trigger:")?.parse::<i64>().ok()?;
                let f = match c.schema.field("index").map(|f| &f.ty) {
                    Some(FieldTy::F64 { .. }) => Field::Num(index as f64),
                    _ => Field::Int(index),
                };
                Record::new()
                    .with("index", f)
                    .with("on", Field::Bool(down))
                    .with("velocity", Field::Num(1.0))
            }
            _ => return None,
        };
        if let Some(k) = &p.key {
            record.set("key", Field::Str(k.clone()));
        }
        Some(Routed::Control {
            control: p.control.clone(),
            record,
            phase: Phase::Commit,
        })
    }
}
