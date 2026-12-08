//! Which places are down, whoever holds them (`[gesture.hold]`): a pointer, a key and a MIDI note all reach a Control as the
//! records it plays, so the places that are on are read from those records, the one funnel every source goes through
//! (`play::Player`). A view is drawn from them: `View::set_held` puts `data-held` on each hold element whose place is on,
//! with no state of the view's own and no round trip through the run.

use crate::controls::{Control, Field, Kind, Record};
use crate::controls_hold::press_of;
use crate::node::Gesture;
use std::collections::BTreeSet;
use std::rc::Rc;

/// A place that is on: the Control (by the page's name), its instance's key and the place as `trigger:<n>` (from the
/// Control's `first`) or `button:<name>`.
type Slot = (String, Option<String>, String);

/// What a view asks of the downs: whether a hold gesture's place is on.
pub type Marker = Rc<dyn Fn(&Gesture) -> bool>;

/// The places that are on now.
#[derive(Clone, Debug, Default)]
pub struct Downs {
    on: BTreeSet<Slot>,
    /// How many times the places that are on changed: a view marked at one version is current while it stays.
    version: u64,
}

impl Downs {
    /// A record the Control `c` (named as the page names it) plays: a trigger's `on` sets or clears its place, and a
    /// buttons record is every button at once. Any other kind has no place.
    pub fn observe(&mut self, c: &Control, record: &Record) {
        let key = match record.get("key") {
            Some(Field::Str(k)) => Some(k.clone()),
            _ => None,
        };
        let mut changed = false;
        let mut set = |role: String, on: bool| {
            let slot = (c.name.clone(), key.clone(), role);
            changed |= if on {
                self.on.insert(slot)
            } else {
                self.on.remove(&slot)
            };
        };
        match &c.kind {
            Kind::Triggers { first, .. } => {
                let (Some(index), Some(Field::Bool(on))) =
                    (record.get("index").and_then(Field::as_f64), record.get("on"))
                else {
                    return;
                };
                set(format!("trigger:{}", index as i64 - *first), *on);
            }
            Kind::Buttons { buttons, .. } => {
                for b in buttons {
                    if let Some(Field::Bool(on)) = record.get(b) {
                        set(format!("button:{b}"), *on);
                    }
                }
            }
            _ => {}
        }
        if changed {
            self.version += 1;
        }
    }

    /// Forgets every place: the run began again, so nothing it was sent is on.
    pub fn clear(&mut self) {
        if !self.on.is_empty() {
            self.version += 1;
        }
        self.on.clear();
    }

    /// Changes with each change of the places that are on.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether any place is on.
    pub fn any(&self) -> bool {
        !self.on.is_empty()
    }

    /// A snapshot a view keeps (`View::set_held`): `controls` are the Controls a view's gestures name, and `page_name` says
    /// what the page calls each (a part's Control is `<part>.<control>` on a workbench page; a name it gives `None` is no
    /// place that is on).
    pub fn marker(&self, controls: Vec<Control>, page_name: impl Fn(&str) -> Option<String> + 'static) -> Marker {
        let on = self.on.clone();
        Rc::new(move |g: &Gesture| {
            let Some(p) = press_of(&controls, g) else {
                return false;
            };
            page_name(&p.control).is_some_and(|c| on.contains(&(c, p.key, p.role)))
        })
    }
}
