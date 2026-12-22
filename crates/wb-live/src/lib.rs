#![doc = include_str!("../README.md")]

mod child;
mod curl;
mod head;
mod process;
mod settings;

pub use child::{Local, Spawn};
pub use curl::{Curl, Limits};
pub use settings::{load, settings_path};
