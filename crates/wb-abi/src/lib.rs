//! The boundary between the Rust core and the page: the output frame, defined once (`schema`,
//! `frame`), with the page's decoder generated from it (`js`). See the crate README.

pub mod commit;
pub mod event;
pub mod frame;
pub mod gpu;
pub mod js;
pub mod measure;
pub mod page_tree;
pub mod relay;
pub mod run;
pub mod schema;
pub mod texts;
mod wire;

pub use commit::{Commit, decode_commits, encode_commits};
pub use event::{Event, EventDecodeError, Seen, SeenDecodeError};
pub use frame::{
    DecodeError, Diag16, EditStep, Frame, Patch, Performer, Request, Span16, Window, pack_code, text_hash, unpack_code,
};
pub use gpu::{GPU_ACCUMULATOR, GpuAnswer, GpuOutcome, GpuTable, GpuTexture, GpuUniform, MAX_TEXTURE_SIZE};
pub use js::abi_js;
pub use measure::{Ask, MeasureAnswer, MeasureDecodeError, MeasureJob};
pub use page_tree::PageCell;
pub use relay::{KeyEntry, KeyTable, LogEntry, LogTail, RunSlots};
pub use run::{RunDecodeError, RunDiag, RunFile, RunJob, RunOutcome, RunReport};
pub use texts::{Doc, Open, PackageDoc};
