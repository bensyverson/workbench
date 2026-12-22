#![doc = include_str!("../README.md")]

mod child;
mod curl;
mod head;
mod process;
mod settings;

pub use child::{Local, Spawn, every_server_is_given};
pub use curl::{Curl, Limits};
pub use settings::{load, settings_path};
