//! A destination's `limit` (bench/HOST.md `[host.limit]`): `host`'s `Limit`, the most requests a destination takes. It
//! is left out of what a destination is, so that changing it changes neither what is counted nor what was sent.

use wb_base::Value;

const FIELD: &str = "limit";

/// The words of a limit no destination may have.
pub(crate) const BELOW_ONE: &str = "a limit is at least 1";

/// `host`'s `Limit`; `None` is no limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Limit {
    pub per_hour: Option<i64>,
    pub per_day: Option<i64>,
}

impl Limit {
    /// The limit of the destination `dest` (an `Endpoint` or a `Model` as a log writes it). One written before
    /// destinations had a limit has none.
    pub fn of(dest: &Value) -> Limit {
        let at = |key: &str| Some(dest.get(FIELD)?.get(key)?.as_f64()? as i64);
        Limit {
            per_hour: at("perHour"),
            per_day: at("perDay"),
        }
    }

    /// Whether this lets through no more than `other` does, window by window.
    pub fn no_looser_than(self, other: Limit) -> bool {
        let within = |own: Option<i64>, their: Option<i64>| their.is_none_or(|t| own.is_some_and(|o| o <= t));
        within(self.per_hour, other.per_hour) && within(self.per_day, other.per_day)
    }

    pub fn is_none(self) -> bool {
        self == Limit::default()
    }

    pub(crate) fn problem(self) -> Option<&'static str> {
        [self.per_hour, self.per_day]
            .into_iter()
            .flatten()
            .any(|n| n < 1)
            .then_some(BELOW_ONE)
    }

    /// The record as `--json` shows it: the windows that are limited.
    pub fn to_json(self) -> Value {
        let windows = [("perHour", self.per_hour), ("perDay", self.per_day)];
        Value::object(
            windows
                .into_iter()
                .filter_map(|(key, n)| Some((key, Value::Number(n? as f64)))),
        )
    }
}

/// `at most 20 an hour`, `at most 100 a day`, or both with `and`; nothing where there is no limit.
impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.per_hour, self.per_day) {
            (Some(h), Some(d)) => write!(f, "at most {h} an hour and {d} a day"),
            (Some(h), None) => write!(f, "at most {h} an hour"),
            (None, Some(d)) => write!(f, "at most {d} a day"),
            (None, None) => Ok(()),
        }
    }
}

/// The destination `dest` without its limit: what is counted, and what two of them share.
pub fn without_limit(dest: &Value) -> Value {
    match dest {
        Value::Object(fields) => Value::object(
            fields
                .iter()
                .filter(|(key, _)| key.as_str() != FIELD)
                .map(|(key, v)| (key.clone(), v.clone())),
        ),
        other => other.clone(),
    }
}
