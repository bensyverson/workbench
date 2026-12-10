//! A view's nodes, from Bench to the page: the typed nodes a render returns, the tag and attribute
//! table, frame landing and the diff from one tree to the next as DOM patches by node id. See the
//! crate README.

pub mod check_bind;
pub mod check_drag;
pub mod check_hold;
pub mod control_input;
pub mod controls;
pub mod controls_hold;
pub mod controls_multi;
pub mod controls_read;
pub mod controls_view;
pub mod devices;
pub mod diff;
pub mod dom;
pub mod drag;
pub mod drag_schema;
pub mod dragger;
pub mod events;
pub mod findings;
pub mod grip_desk;
pub mod grip_math;
pub mod grip_target;
pub mod grips;
pub mod hold;
pub mod hold_marks;
pub mod image;
pub mod keys;
pub mod land;
pub mod lower;
pub mod measure;
pub mod node;
pub mod panel;
pub mod panel_draw;
pub mod panel_read;
pub mod panel_track;
mod param_edit;
pub mod param_slider;
pub mod play;
pub mod press;
pub mod read;
pub mod release;
pub mod render_check;
pub mod send_judge;
pub mod surface;
pub mod table;
mod uniform_words;
pub mod view;
