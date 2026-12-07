//! The boundary between the Rust core and the page: the output frame, defined once (`schema`,
//! `frame`), with the page's decoder generated from it (`js`). See the crate README.

pub mod event;
pub mod frame;
pub mod js;
pub mod measure;
pub mod run;
pub mod schema;

pub use event::{Event, EventDecodeError, Seen, SeenDecodeError};
pub use frame::{
    DecodeError, Diag16, EditStep, Frame, Patch, Request, Span16, Window, pack_code, text_hash, unpack_code,
};
pub use js::abi_js;
pub use measure::{Ask, MeasureAnswer, MeasureDecodeError, MeasureJob};
pub use run::{RunDecodeError, RunDiag, RunJob, RunOutcome, RunReport};
