//! What is known at one point of a path.

use super::place::Place;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub(crate) struct State {
    /// The path has ended (`return`, `break`, `continue`, `fail`): code after it is never
    /// reached, so nothing it does can be wrong.
    pub dead: bool,
    /// Places known not to be `none` here.
    pub facts: Vec<Place>,
    /// `let x: T` locals assigned on every path to here.
    pub must: BTreeSet<u32>,
    /// `let x: T` locals assigned on some path to here.
    pub may: BTreeSet<u32>,
}

impl State {
    pub fn narrowed(&self, p: &Place) -> bool {
        self.dead || self.facts.contains(p)
    }

    pub fn add_facts(&mut self, facts: &[Place]) {
        for p in facts {
            if !self.facts.contains(p) {
                self.facts.push(p.clone());
            }
        }
    }

    /// A change to `p` ends every narrowing it may change.
    pub fn kill(&mut self, p: &Place) {
        self.facts.retain(|f| !f.touched_by(p));
    }

    /// Two paths meeting: what both know. A dead path adds nothing.
    pub fn join(a: State, b: State) -> State {
        if a.dead {
            return b;
        }
        if b.dead {
            return a;
        }
        State {
            dead: false,
            facts: a.facts.into_iter().filter(|f| b.facts.contains(f)).collect(),
            must: a.must.intersection(&b.must).copied().collect(),
            may: a.may.union(&b.may).copied().collect(),
        }
    }
}
