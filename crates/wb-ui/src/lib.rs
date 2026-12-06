//! A view's nodes, from Bench to the page: the typed nodes a render returns, the tag and attribute
//! table, frame landing and the diff from one tree to the next as DOM patches by node id. See the
//! crate README.

pub mod diff;
pub mod dom;
pub mod findings;
pub mod land;
pub mod lower;
pub mod node;
pub mod read;
pub mod table;
pub mod view;
