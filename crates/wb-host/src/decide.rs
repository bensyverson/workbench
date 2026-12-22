//! Refusing up front (`[host.refuse-up-front]`): a place compares a Program's set with what it offers before the run starts.

use crate::capability::{Capability, CapabilitySet, DEFS, Def, Kind, Place};
use std::collections::BTreeSet;

/// What a place offers: its row of the matrix, less what was denied (`--deny`, the page's `?deny=`).
#[derive(Clone, Debug)]
pub struct Offers<'a> {
    pub place: Place,
    denied: BTreeSet<Capability>,
    /// What this session offers beyond its place's row: a performer it was given.
    granted: BTreeSet<Capability>,
    defs: &'a [Def],
}

impl Offers<'static> {
    pub fn new(place: Place) -> Self {
        Offers::with_defs(place, &DEFS)
    }
}

impl<'a> Offers<'a> {
    /// `new` over another table (a test's).
    pub fn with_defs(place: Place, defs: &'a [Def]) -> Self {
        Offers {
            place,
            denied: BTreeSet::new(),
            granted: BTreeSet::new(),
            defs,
        }
    }

    /// The table this place decides by: a Program's set is found by it, so a place and its finders cannot disagree.
    pub fn defs(&self) -> &'a [Def] {
        self.defs
    }

    /// The session has something that performs `cap`, though its place's row does not.
    pub fn grant(&mut self, cap: Capability) {
        self.granted.insert(cap);
    }

    pub fn deny(&mut self, cap: Capability) {
        self.denied.insert(cap);
    }

    pub fn denied(&self) -> impl Iterator<Item = Capability> + '_ {
        self.denied.iter().copied()
    }

    pub fn offers(&self, cap: Capability) -> bool {
        let offered = || self.defs.iter().any(|d| d.cap == cap && d.offered.at(self.place));
        !self.denied.contains(&cap) && (self.granted.contains(&cap) || offered())
    }

    /// The places that offer `cap` by the matrix (a denial is not a place).
    fn places_offering(&self, cap: Capability) -> Vec<Place> {
        Place::ALL
            .into_iter()
            .filter(|p| self.defs.iter().any(|d| d.cap == cap && d.offered.at(*p)))
            .collect()
    }

    /// The decision for `set` here.
    pub fn decide(&self, set: &CapabilitySet) -> Decision {
        let mut d = Decision::default();
        for cap in set.iter().filter(|c| !self.offers(*c)) {
            match self.defs.iter().find(|x| x.cap == cap).map(|x| x.kind) {
                Some(Kind::Call) => d.refused.push(cap),
                _ => d.anyway.push(cap),
            }
        }
        d.refusal = self.refusal_text(&d.refused);
        d.anyway_notes = d
            .anyway
            .iter()
            .map(|c| {
                let without = self.defs.iter().find(|x| x.cap == *c).map_or("", |x| x.without);
                format!("{} is not offered here: {without}", c.id())
            })
            .collect();
        d
    }

    fn refusal_text(&self, refused: &[Capability]) -> Option<String> {
        if refused.is_empty() {
            return None;
        }
        let parts: Vec<String> = refused
            .iter()
            .map(|c| {
                let places: Vec<&str> = self.places_offering(*c).into_iter().map(Place::describe).collect();
                let where_ = if self.denied.contains(c) {
                    "it was denied for this run".to_string()
                } else if places.is_empty() {
                    "no place offers it yet".to_string()
                } else {
                    format!("it is offered in {}", places.join(", "))
                };
                format!("`{}` ({where_})", c.id())
            })
            .collect();
        Some(format!(
            "{} does not offer {}, a call the Program makes, so it cannot run here.",
            self.place.describe(),
            parts.join(" and ")
        ))
    }
}

/// What a place does with a Program's set before the run starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// Calls the place lacks: the run is refused (N026), the editor and the checker still work.
    pub refused: Vec<Capability>,
    /// Inputs and effects the place lacks: listed with *Run anyway*, and the run uses the offline behavior.
    pub anyway: Vec<Capability>,
    /// The words of the refusal, naming each capability and where it is offered.
    pub refusal: Option<String>,
    /// One line each for `anyway`: what the Program gets without it.
    pub anyway_notes: Vec<String>,
}

impl Decision {
    pub fn is_refused(&self) -> bool {
        !self.refused.is_empty()
    }

    /// Nothing is missing.
    pub fn is_clear(&self) -> bool {
        self.refused.is_empty() && self.anyway.is_empty()
    }
}
