//! The search for a secret's value in what a server says: in the bytes as they came, and in every text once decoded,
//! since JSON may spell a text in ways its bytes do not show.

use crate::secrets::Secrets;
use wb_base::{Value, canonical};

pub(crate) const ECHOED: &str = "the response held the secret";

/// The values no answer may hold: the run's secrets and what a server was given of its own.
#[derive(Clone, Default)]
pub struct Echoes {
    secrets: Secrets,
    values: Vec<String>,
}

impl Echoes {
    pub fn new(secrets: Secrets, values: Vec<String>) -> Echoes {
        Echoes { secrets, values }
    }

    pub(crate) fn in_bytes(&self, bytes: &[u8]) -> bool {
        let holds = |v: &String| !v.is_empty() && bytes.windows(v.len()).any(|w| w == v.as_bytes());
        self.secrets.found_in(bytes) || self.values.iter().any(holds)
    }

    fn in_texts(&self, value: &Value) -> bool {
        match value {
            Value::String(s) => self.in_bytes(s.as_bytes()),
            Value::Array(items) => items.iter().any(|v| self.in_texts(v)),
            Value::Object(entries) => entries
                .iter()
                .any(|(k, v)| self.in_bytes(k.as_bytes()) || self.in_texts(v)),
            Value::Null | Value::Bool(_) | Value::Number(_) => false,
        }
    }

    /// Whether any text of `message`, or `message` written again, holds one: structured content is handed on written
    /// again.
    pub(crate) fn in_value(&self, message: &Value) -> bool {
        self.in_texts(message) || self.in_bytes(canonical(message).as_bytes())
    }
}
