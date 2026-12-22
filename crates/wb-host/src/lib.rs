#![doc = include_str!("../README.md")]

pub mod ask;
pub mod asker;
pub mod caller;
mod capability;
mod decide;
mod destination;
mod find;
mod headless;
mod limit;
pub mod live;
pub mod mcp;
mod mcp_artifact;
pub mod model;
mod net;
pub mod page_fetch;
mod picture;
mod places;
mod sample;
pub mod secrets;
mod shown;
mod stopped;
pub mod tool;

pub use ask::model_problem;

pub use capability::{ArtifactNeed, Capability, CapabilitySet, DEFS, Def, Finder, Kind, Offered, Place, scope_texts};
pub use decide::{Decision, Offers};
pub use destination::Destination;
pub use find::{
    language_of, let_named, uses_of_entry, uses_of_language, uses_of_parts, uses_of_parts_with, uses_of_program,
    uses_of_program_with, uses_with,
};
pub use headless::{
    DEFAULT_NOW_EPOCH_MS, DEFAULT_NOW_OFFSET_MINUTES, Settings, UnknownCapability, WallInstant, parse_denied,
    parse_instant,
};
pub use limit::{Limit, without_limit};
pub use net::{
    Scope, auth_header, endpoint_problem, holds_destination, origin_problem, request_problem, response_headers, scopes,
    secret_name_problem, writes,
};
pub(crate) use net::{auth_of, sends_secret};
pub use picture::{MOST_PIXELS, Picture, PictureCodecs, PictureError, PictureFormat, fitted, header_size};
pub use places::{Places, places};
pub use shown::{json_escaped, line, visible};
pub use stopped::Stopped;
