//! A Bench Program's run (kit/run's scheduler, for one Program): its clock, `init` and `step`
//! through bench-eval, event and value ports, params, the seeded `Rng` and `Time`, the run log,
//! and replay by state hashes. No I/O; builds for `wasm32-unknown-unknown`.

mod build_event;
mod build_key;
mod build_why;
pub mod codes;
mod log;
mod ports;
mod replay;
mod run;
pub mod seam;
mod seconds;

pub use build_event::{Boundary, BuildEvent, Cause, Change, Diff, EventNote, KeyPair, RevisionPair, causes};
pub use build_key::{
    Build, BuildKey, BuildSpec, KEY_FORMAT, Reads, RecordingSources, Revision, kit_version, next_revision,
};
pub use build_why::{format_build, time_text, why};
pub use codes::CODES;
pub use log::{Input, InputKind, LOG_FORMAT, RECORD_FORMAT, RunLog, RunRecord, StepHash, hex};
pub use ports::{ParamInfo, Port, PortKind, ValueDefault};
pub use replay::{Replay, replay};
pub use run::{Clock, Emitted, Later, Run, RunError, RunOptions};
pub use seconds::Seconds;
