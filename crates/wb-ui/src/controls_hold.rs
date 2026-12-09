//! A held trigger or button (`GestureKind::Hold`, VIEWS.md `[gesture.hold]`): the buttons and triggers of the generated
//! controls view (the retired JS page module's host's `hold()`) and any element of a view that says `on: hold(<input>, <index>)`. The press
//! sends down, the release, a cancelled pointer or a lost capture sends up, one record each, and the release is never
//! skipped. A pointer that moves onto another hold element of the same Control moves its hold (up for the old place, down
//! for the new), and one that moves off every such element sends the up. `Held` is the state it needs: which pointer holds
//! which place, so a chord keeps its other places and a release still arrives when the element was removed under the pointer.

use crate::control_input::Routed;
use crate::controls::{Control, Field, FieldTy, Kind, Record};
use crate::controls_view::{Generated, read_generated};
use crate::node::{Gesture, GestureKind};
use crate::play::Phase;
use crate::view::View;
use std::collections::BTreeMap;
use wb_abi::Event;
use wb_abi::schema::event;

/// The role a view's `hold(<input>, <index>)` carries until it is read against its Control (`press_of`): `hold:<index>`.
pub const ROLE_PLACE: &str = "hold:";

/// What one pointer holds: the Control, its instance's key and the role (`button:<name>` or
/// `trigger:<n>`, `<n>` the place from the Control's `first`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Press {
    pub control: String,
    pub key: Option<String>,
    pub role: String,
}

/// The place a hold gesture holds, in the one spelling the records use: a view's `hold:<index>` becomes the trigger or
/// button it names on its Control. `None` for a gesture that is no hold, a Control the page lacks, a Control that is neither
/// triggers nor buttons, and an index outside it (nothing is sent for it; the render check says so, `check_hold`).
pub(crate) fn press_of(controls: &[Control], g: &Gesture) -> Option<Press> {
    if g.kind != GestureKind::Hold {
        return None;
    }
    let Generated { control, role, key, .. } = read_generated(g)?;
    let c = controls.iter().find(|c| c.name == control)?;
    let role = match role.strip_prefix(ROLE_PLACE) {
        None => role,
        Some(n) => {
            let n: i64 = n.parse().ok()?;
            match &c.kind {
                Kind::Triggers { first, count, .. } => {
                    let place = n.checked_sub(*first).filter(|p| (0..*count as i64).contains(p))?;
                    format!("trigger:{place}")
                }
                Kind::Buttons { buttons, .. } => format!("button:{}", buttons.get(usize::try_from(n).ok()?)?),
                _ => return None,
            }
        }
    };
    Some(Press { control, key, role })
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

    /// Whether this pointer holds something: its moves and its release are this view's, whatever node they name.
    pub fn holds_pointer(&self, pointer: u32) -> bool {
        self.pointers.contains_key(&pointer)
    }

    /// Lets go of everything held, one record per pointer in pointer order: for a view that goes while a pointer is
    /// down, whose release would never reach it.
    pub fn release_all(&mut self, controls: &[Control]) -> Vec<Routed> {
        let mut sent = Vec::new();
        while let Some((_, press)) = self.pointers.pop_first() {
            sent.extend(self.record(controls, &press, false));
        }
        sent
    }

    /// Hears a pointer event. A press on a hold element sends its record down; a release, a cancel or a lost capture of a
    /// pointer that holds one sends it up (whatever node the event names). A new press by a pointer that still holds one lets
    /// the old go first: its release, then the new press, in that order. A move of a pointer that holds one onto another hold
    /// element of the same Control (the topmost of the nodes under it, `ev.under`) is the same, up then down; onto none, the
    /// up alone, and the pointer holds nothing from then on. Empty when the event is none of these, or sends nothing (the place
    /// is held by another pointer too, as `hold()` skips a state that did not change).
    pub fn route(&mut self, controls: &[Control], view: &View, ev: &Event) -> Vec<Routed> {
        match ev.kind {
            event::POINTER_DOWN => match self.press_at(controls, view, ev.target) {
                Some(press) => self.hold(controls, ev.pointer, press),
                None => Vec::new(),
            },
            event::POINTER_MOVE => {
                let Some(held) = self.pointers.get(&ev.pointer).cloned() else {
                    return Vec::new();
                };
                let under = if ev.under.is_empty() {
                    std::slice::from_ref(&ev.target)
                } else {
                    &ev.under
                };
                match under.iter().find_map(|id| self.press_at(controls, view, *id)) {
                    Some(p) if p.control == held.control && p.key == held.key => self.hold(controls, ev.pointer, p),
                    _ => self.let_go(controls, ev.pointer),
                }
            }
            event::POINTER_UP | event::POINTER_CANCEL => self.let_go(controls, ev.pointer),
            _ => Vec::new(),
        }
    }

    /// The pointer holds `press` from now: what it held before goes up first, the same place again changes nothing.
    fn hold(&mut self, controls: &[Control], pointer: u32, press: Press) -> Vec<Routed> {
        let mut sent = Vec::new();
        match self.pointers.remove(&pointer) {
            Some(old) if old == press => {
                self.pointers.insert(pointer, old);
                return sent;
            }
            Some(old) => sent.extend(self.record(controls, &old, false)),
            None => {}
        }
        self.pointers.insert(pointer, press.clone());
        sent.extend(self.record(controls, &press, true));
        sent
    }

    /// The pointer holds nothing: the up of what it held, if it held anything.
    fn let_go(&mut self, controls: &[Control], pointer: u32) -> Vec<Routed> {
        match self.pointers.remove(&pointer) {
            Some(press) => self.record(controls, &press, false).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// The press a pointer on `target` makes, when it lands on a hold element (the nearest gesture holder is a hold).
    fn press_at(&self, controls: &[Control], view: &View, target: u32) -> Option<Press> {
        let holder = view.holders(target).into_iter().find(|h| h.gestures.on.is_some())?;
        press_of(controls, holder.gestures.on.as_ref()?)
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
        // the place is still held by another pointer (or, for a press, already was): no change
        let others = self
            .pointers
            .values()
            .filter(|h| h.control == p.control && h.key == p.key && h.role == p.role)
            .count();
        if (down && others > 1) || (!down && others > 0) {
            return None;
        }
        let mut record = match &c.kind {
            Kind::Buttons { buttons, .. } => {
                let name = p.role.strip_prefix("button:")?;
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
