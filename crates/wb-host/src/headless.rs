//! The headless place's simulator settings (`[host.headless]`), shared by `wb run` and tests: the fixed defaults, and
//! what `--deny` takes away. A capability leaf adds the settings its simulator needs (the store file, the out folder).

use crate::capability::{Capability, Place};
use crate::decide::Offers;
use std::collections::BTreeSet;

/// `2026-01-01T12:00:00Z` in milliseconds since 1970-01-01T00:00Z: the headless wall clock's start.
pub const DEFAULT_NOW_EPOCH_MS: i64 = 1_767_268_800_000;
/// The headless zone: UTC.
pub const DEFAULT_NOW_OFFSET_MINUTES: i32 = 0;

/// `--deny <name>` named no capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownCapability(pub String);

impl std::fmt::Display for UnknownCapability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let all: Vec<&str> = Capability::ALL.iter().map(|c| c.id()).collect();
        write!(f, "`{}` is not a capability; the names are {}.", self.0, all.join(", "))
    }
}

/// A list of capability names as the page takes them (`?deny=a,b`): each name is trimmed and an empty one skipped, as
/// `--deny` takes one name at a time. A name that is no capability is an error, never ignored (a denial that quietly
/// does nothing would offer what the person took away).
pub fn parse_denied(list: &str) -> Result<Vec<Capability>, UnknownCapability> {
    list.split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| Capability::parse(n).ok_or_else(|| UnknownCapability(n.to_string())))
        .collect()
}

/// How a headless run simulates the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    denied: BTreeSet<Capability>,
    /// The wall clock at the start.
    pub now_epoch_ms: i64,
    pub now_offset_minutes: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            denied: BTreeSet::new(),
            now_epoch_ms: DEFAULT_NOW_EPOCH_MS,
            now_offset_minutes: DEFAULT_NOW_OFFSET_MINUTES,
        }
    }
}

impl Settings {
    /// `--deny <capability>`: the place does not offer it from the start.
    pub fn deny(&mut self, name: &str) -> Result<(), UnknownCapability> {
        let cap = Capability::parse(name).ok_or_else(|| UnknownCapability(name.to_string()))?;
        self.denied.insert(cap);
        Ok(())
    }

    pub fn denied(&self) -> impl Iterator<Item = Capability> + '_ {
        self.denied.iter().copied()
    }

    pub fn is_denied(&self, cap: Capability) -> bool {
        self.denied.contains(&cap)
    }

    /// What this headless place offers.
    pub fn offers(&self) -> Offers<'static> {
        let mut o = Offers::new(Place::Headless);
        for c in &self.denied {
            o.deny(*c);
        }
        o
    }
}
