//! Which places are down, whoever holds them (`[gesture.hold]`): a pointer, a key and a MIDI note all reach a Control as the
//! records it plays, so the places that are on are read from those records, the one funnel every source goes through
//! (`play::Player`). A view is drawn from them: `View::set_held` puts `data-held` on each hold element whose place is on,
//! with no state of the view's own and no round trip through the run.

use crate::controls::{Control, Field, Kind, Record};
use crate::controls_hold::press_of;
use crate::node::Gesture;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A place that is on: the Control (by the page's name), its instance's key and the place as `trigger:<n>` (from the
/// Control's `first`) or `button:<name>`.
type Slot = (String, Option<String>, String);

/// What a view asks of the downs: whether a hold gesture's place is on.
pub type Marker = Rc<dyn Fn(&Gesture) -> bool>;

/// The places that are on now, each with how many holders it has: a trigger's place stays on until the last holder (a pointer, a
/// computer key, a MIDI note) lets go.
#[derive(Clone, Debug, Default)]
pub struct Downs {
    on: BTreeMap<Slot, u32>,
    /// How many times the places that are on changed: a view marked at one version is current while it stays.
    version: u64,
}

impl Downs {
    /// A record the Control `c` (named as the page names it) plays: a trigger's `on` adds or takes away one holder of its place,
    /// and a buttons record is every button at once (one holder each). Says whether the record is to be delivered: a trigger's
    /// down for a place another holder already holds, and its up while another holder remains, are not (the run's note neither
    /// begins twice nor is cut), and an up for a place nobody holds passes, as it was sent. Any other kind has no place.
    pub fn observe(&mut self, c: &Control, record: &Record) -> bool {
        let key = match record.get("key") {
            Some(Field::Str(k)) => Some(k.clone()),
            _ => None,
        };
        match &c.kind {
            Kind::Triggers { first, .. } => {
                let (Some(index), Some(Field::Bool(on))) =
                    (record.get("index").and_then(Field::as_f64), record.get("on"))
                else {
                    return true;
                };
                let slot = (c.name.clone(), key, format!("trigger:{}", index as i64 - *first));
                let held = self.on.get(&slot).copied().unwrap_or(0);
                if *on {
                    self.on.insert(slot, held + 1);
                    if held == 0 {
                        self.version += 1;
                    }
                    held == 0
                } else if held > 1 {
                    self.on.insert(slot, held - 1);
                    false
                } else {
                    if self.on.remove(&slot).is_some() {
                        self.version += 1;
                    }
                    true
                }
            }
            Kind::Buttons { buttons, .. } => {
                for b in buttons {
                    if let Some(Field::Bool(on)) = record.get(b) {
                        let slot = (c.name.clone(), key.clone(), format!("button:{b}"));
                        let changed = if *on {
                            self.on.insert(slot, 1).is_none()
                        } else {
                            self.on.remove(&slot).is_some()
                        };
                        if changed {
                            self.version += 1;
                        }
                    }
                }
                true
            }
            _ => true,
        }
    }

    /// Changes with each change of the places that are on.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether the place `place` (`trigger:<n>`, counted from the Control's `first`, or `button:<name>`) of the Control
    /// `control`'s instance `key` is on: held by at least one holder.
    pub fn holds(&self, control: &str, key: Option<&str>, place: &str) -> bool {
        let slot = (control.to_owned(), key.map(str::to_owned), place.to_owned());
        self.on.contains_key(&slot)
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
            page_name(&p.control).is_some_and(|c| on.contains_key(&(c, p.key, p.role)))
        })
    }
}
