//! A view's nodes, from Bench to the page: the typed nodes a render returns, the tag and attribute
//! table, frame landing and the diff from one tree to the next as DOM patches by node id. See the
//! crate README.

pub mod control_input;
pub mod controls;
pub mod controls_read;
pub mod controls_view;
pub mod devices;
pub mod diff;
pub mod dom;
pub mod findings;
pub mod keys;
pub mod land;
pub mod lower;
pub mod node;
pub mod play;
pub mod read;
pub mod table;
pub mod view;
