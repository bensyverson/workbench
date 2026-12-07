//! The panel solver: a panel is a tree of boxes that the kit lays out itself, so a program can say where every box
//! landed and what does not fit, with no browser. No Bench and no DOM; widths come through [`Measure`]. See the
//! crate README.

mod candidates;
mod canvas;
pub mod codes;
mod fixes;
mod font;
mod glyphs;
mod json;
mod layout;
mod measure;
mod node;
mod paint;
mod picture;
pub mod pieces;
mod png;
mod problems;
mod props;
mod report;
mod send;
mod solve;
mod tables;
mod tree;
pub mod ui;
mod values;

pub use canvas::{Ink, PALETTE, SCALE};
pub use layout::{BAR, BUTTON_HEIGHT, BUTTON_PAD, SCROLLBAR, TAB_HEIGHT, TAB_PAD};
pub use measure::{LINE, Measure, Monospace, SIZE, graphemes, text_width, truncate, wrap};
pub use node::{Child, Issue, Node, NodeType};
pub use picture::{PICTURES, Picture, picture};
pub use png::{Image, png};
pub use problems::{Axis, ProblemKind};
pub use props::{COLORS, EDGES, Props};
pub use report::report;
pub use send::{send_fault, slider_send_fault};
pub use solve::{CellError, Diagnostic, Inspected, Line, Problem, Solved, SolvedBox, TabLabel, inspect, solve};
pub use ui::{DEEPEST, SendSite, sends_of};
pub use values::{MOST, Size, stringify};
