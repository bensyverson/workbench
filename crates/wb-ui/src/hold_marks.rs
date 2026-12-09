//! Which places are down, whoever holds them (`[gesture.hold]`): a pointer, a key and a MIDI note all reach a Control as the
//! records it plays, so the places that are on are read from those records, the one funnel every source goes through
//! (`play::Player`). A view is drawn from them: `View::set_held` puts `data-held` on each hold element whose place is on,
//! with no state of the view's own and no round trip through the run.

use crate::controls::{Control, Field, Kind, Record};
use crate::controls_hold::press_of;
use crate::node::Gesture;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A place that is on: the Control (by the page's name), its instance's key and the place as `trigger:<n>` (from the
/// Control's `first`) or `button:<name>`.
type Slot = (String, Option<String>, String);

/// Who played a record: the source that holds a button. A buttons record spells every button, so one source holds each
/// button it says is down every time it says so, and lets go of each it says is up; a place is on while any source holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// The pointer: a view's `hold` element or `send`, a part's panel and the generated form's buttons. Carries the
    /// identity of the `Held` tracker that played the record, so every tracker the page keeps — each view layer's, the
    /// generated form's, the single Program page's — is one holder of its own: two pointers in two views (or a view and
    /// the form) on one button are two holders, and the button is released only when its last tracker lets go. The page
    /// names the trackers it keeps (wb-core: a view layer by its first node id, the form and the single Program page by
    /// a fixed id of their own), stable for the tracker's life.
    Pointer(u32),
    /// The keyboard.
    Key,
    /// A device: a gamepad reading or a MIDI message.
    Device,
    /// Anything else (`Player::play`): no path of the page plays as it today.
    #[default]
    Other,
}

/// What a view asks of the downs: whether a hold gesture's place is on.
pub type Marker = Rc<dyn Fn(&Gesture) -> bool>;

/// What holds one place. A trigger's holder is the record that pressed it, each of its own (a note on twice is two notes, as
/// wb-core's log takes them); a buttons place is held by *sources*, since one source's record names every button and repeats
/// `on` for each it holds.
#[derive(Clone, Debug, Default)]
struct Holders {
    presses: u32,
    sources: BTreeSet<Source>,
}

impl Holders {
    /// Whether the place is on: some record of a trigger, or some source of a button, holds it.
    fn on(&self) -> bool {
        self.presses > 0 || !self.sources.is_empty()
    }
}

/// What one record's field did to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Took {
    /// The place went on: it has its first holder.
    On,
    /// The place went off: it had its last holder.
    Off,
    /// A holder was added or taken away and the place is on still.
    Still,
    /// An `off` found the place with no holder: it was off already.
    Loose,
}

/// What one record's field names as a holder: a trigger's press, or the source of a buttons record.
#[derive(Clone, Copy)]
enum Holder {
    Press,
    Source(Source),
}

/// The places that are on now, each with what holds it: a place stays on until the last holder (a pointer, a computer key, a
/// device, a MIDI note) lets go.
#[derive(Clone, Debug, Default)]
pub struct Downs {
    on: BTreeMap<Slot, Holders>,
    /// How many times the places that are on changed: a view marked at one version is current while it stays.
    version: u64,
}

impl Downs {
    /// A record the Control `c` (named as the page names it) plays, from the source `source`: a trigger's `on` adds the record
    /// as one holder of its place, and each field of a buttons record adds or takes the source from its button. Says whether
    /// the record is to be delivered: a down for a place another holder already holds, and an up while another holder remains,
    /// are not (the run's note neither begins twice nor is cut). A trigger's up for a place nobody holds passes, as it was
    /// sent; a buttons record is the run's only when one of its places goes on or off (or it names no place: no button field, or
    /// one that is no bool), since it names every button and its `off` fields may be buttons other sources hold. Any other
    /// kind has no place.
    pub fn observe(&mut self, c: &Control, record: &Record, source: Source) -> bool {
        let key = match record.get("key") {
            Some(Field::Str(k)) => Some(k.clone()),
            _ => None,
        };
        match &c.kind {
            Kind::Triggers { first, .. } => {
                let (Some(index), Some(on)) = (record.get("index").and_then(Field::as_f64), record.get("on")) else {
                    return true;
                };
                let slot = (c.name.clone(), key, format!("trigger:{}", index as i64 - *first));
                // a record whose `on` is no bool names no place: it is the run's, to be refused where it belongs
                !matches!(self.hold(&slot, on, Holder::Press), Some(Took::Still))
            }
            Kind::Buttons { buttons, .. } => {
                // each field is one place, held by its source; the record is the run's when one of them goes on or off, or
                // when it names no place at all (no button field), as a trigger record with no `on` is
                let mut said = false;
                let mut named = false;
                for b in buttons {
                    let Some(on) = record.get(b) else { continue };
                    named = true;
                    let slot = (c.name.clone(), key.clone(), format!("button:{b}"));
                    // a field that is no bool names no place: the record is the run's, to be refused where it belongs
                    said |= matches!(
                        self.hold(&slot, on, Holder::Source(source)),
                        None | Some(Took::On) | Some(Took::Off)
                    );
                }
                said || !named
            }
            _ => true,
        }
    }

    /// One holder of one place: an `on` adds it, an `off` takes it away, and the place is on while any remains. `None` when the
    /// field is no bool.
    fn hold(&mut self, slot: &Slot, on: &Field, holder: Holder) -> Option<Took> {
        let Field::Bool(on) = on else {
            return None;
        };
        let held = self.on.entry(slot.clone()).or_default();
        let was = held.on();
        let took = if *on {
            let added = match holder {
                Holder::Source(s) => held.sources.insert(s),
                Holder::Press => {
                    held.presses += 1;
                    true
                }
            };
            match added {
                // a holder the place already had: the record says nothing the run has not got
                false => None,
                true if was => Some(Took::Still),
                true => Some(Took::On),
            }
        } else {
            let taken = match holder {
                Holder::Source(s) => held.sources.remove(&s),
                Holder::Press if held.presses > 0 => {
                    held.presses -= 1;
                    true
                }
                Holder::Press => false,
            };
            match taken {
                // an `off` that took no holder: the place was off already
                false => Some(Took::Loose),
                true if held.on() => Some(Took::Still),
                true => Some(Took::Off),
            }
        };
        if !held.on() {
            self.on.remove(slot);
        }
        if matches!(took, Some(Took::On) | Some(Took::Off)) {
            self.version += 1;
        }
        Some(took.unwrap_or(Took::Loose))
    }

    /// Changes with each change of the places that are on.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether the place `place` (`trigger:<n>`, counted from the Control's `first`, or `button:<name>`) of the Control
    /// `control`'s instance `key` is on: held by at least one holder.
    pub fn holds(&self, control: &str, key: Option<&str>, place: &str) -> bool {
        let slot = (control.to_owned(), key.map(str::to_owned), place.to_owned());
        self.on.get(&slot).is_some_and(Holders::on)
    }

    /// Whether any place is on.
    pub fn any(&self) -> bool {
        self.on.values().any(Holders::on)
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
            page_name(&p.control).is_some_and(|c| on.get(&(c, p.key, p.role)).is_some_and(Holders::on))
        })
    }
}
