#![doc = include_str!("../README.md")]

pub mod book;
pub mod codes;
pub mod link;
pub mod names;
pub mod reader;
pub mod resolve;

pub use book::{Book, FOLDER, Page, QUICK_START};
pub use codes::CODES;
pub use names::{Names, Probe, Value};
pub use resolve::{Finding, check_book, check_command};
