//! A typed command: a verb, its named arguments (text; the executor resolves them) and an optional instant.

use crate::error::{U011, VerbError};
use crate::verb::Verb;

/// One argument's value: text, or a reference to a fence of the same book page (`#<id>`).
///
/// A fence exists only in a book. The URL parser makes one only for the arguments its caller allows, and the line
/// parser never does, so an executor sees `Text` unless it is a book's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Fence(String),
}

/// One `name=value` pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arg {
    pub name: String,
    pub value: Value,
}

/// A point on the run's clock, as written after `@`: seconds (`1.5`) or a fraction (`3/4`). The text is kept, so a
/// line prints back as it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instant {
    text: String,
}

impl Instant {
    /// Parses `<digits>[.<digits>]` or `<n>/<d>` (d above 0).
    pub fn parse(text: &str) -> Result<Instant, VerbError> {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let valid = match text.split_once('/') {
            Some((n, d)) => digits(n) && digits(d) && d.bytes().any(|b| b != b'0'),
            None => match text.split_once('.') {
                Some((w, f)) => digits(w) && digits(f),
                None => digits(text),
            },
        };
        if !valid {
            return Err(VerbError::new(
                U011,
                format!("`@{text}` is not a time"),
                "write seconds after the @: @1.5, or a fraction: @3/4",
            ));
        }
        Ok(Instant { text: text.to_owned() })
    }

    /// The time as written.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn seconds(&self) -> f64 {
        let num = |s: &str| s.parse::<f64>().unwrap_or(0.0);
        match self.text.split_once('/') {
            Some((n, d)) => num(n) / num(d),
            None => num(&self.text),
        }
    }
}

/// A command: `[@<T>] <verb> <arg>=<value>...`, with its arguments in the order written.
///
/// `at` belongs to the line form only: a URL carries no time, so `to_url` leaves it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub at: Option<Instant>,
    pub verb: Verb,
    pub args: Vec<Arg>,
}

impl Command {
    /// A command whose arguments satisfy the verb's rules, or the refusal that says which does not.
    pub fn new(verb: Verb, args: &[(&str, &str)]) -> Result<Command, VerbError> {
        let args = args
            .iter()
            .map(|(k, v)| Arg {
                name: (*k).to_owned(),
                value: Value::Text((*v).to_owned()),
            })
            .collect();
        Command::from_args(verb, args)
    }

    pub fn from_args(verb: Verb, args: Vec<Arg>) -> Result<Command, VerbError> {
        let spec = verb.spec();
        let mut taken: Vec<Arg> = Vec::with_capacity(args.len());
        for a in args {
            spec.admit(&taken, &a.name)?;
            taken.push(a);
        }
        let cmd = Command {
            at: None,
            verb,
            args: taken,
        };
        spec.check(&cmd)?;
        Ok(cmd)
    }

    /// An argument's text; `None` when it is absent or names a fence.
    pub fn get(&self, name: &str) -> Option<&str> {
        match &self.args.iter().find(|a| a.name == name)?.value {
            Value::Text(t) => Some(t),
            Value::Fence(_) => None,
        }
    }

    /// The id of the fence an argument refers to (`value=#<id>`).
    pub fn fence(&self, name: &str) -> Option<&str> {
        match &self.args.iter().find(|a| a.name == name)?.value {
            Value::Fence(id) => Some(id),
            Value::Text(_) => None,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.args.iter().any(|a| a.name == name)
    }
}

impl std::fmt::Display for Command {
    /// The canonical line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_line())
    }
}
