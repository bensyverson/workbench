//! What a destination is (bench/HOST.md `[host.destination]`), told from its record as a log writes it. Everything that
//! treats the kinds differently matches on this, so that a new kind is a finding everywhere it matters.

use wb_base::Value;

/// The kind of a request's `to`, or of a built constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    /// An `Endpoint`, which a `Fetch` calls.
    Endpoint,
    /// A `Model`, which an `Ask` asks.
    Model,
    /// A `Tool`, which an `Invoke` calls.
    Tool,
}

impl Destination {
    /// `None` when `v` is none of them.
    pub fn of(v: &Value) -> Option<Destination> {
        [
            ("origin", Destination::Endpoint),
            ("tier", Destination::Model),
            ("server", Destination::Tool),
        ]
        .into_iter()
        .find_map(|(field, kind)| v.get(field).map(|_| kind))
    }
}
