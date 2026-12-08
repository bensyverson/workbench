#![doc = include_str!("../README.md")]

mod command;
pub mod docs;
mod error;
mod line;
mod url;
mod verb;

pub use command::{Arg, Command, Instant, Value};
pub use error::{CODES, VerbError};
pub use line::parse_line;
pub use url::{decode, parse_url, parse_url_with};
pub use verb::{Group, Need, Rule, Surface, Surfaces, VERBS, Verb, VerbSpec};
