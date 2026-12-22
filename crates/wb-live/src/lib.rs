#![doc = include_str!("../README.md")]

mod curl;
mod head;
mod settings;

pub use curl::{Curl, Limits};
pub use settings::{load, load_settings, settings_path};
