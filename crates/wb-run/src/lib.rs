//! A Bench Program's run (the retired JS run module's scheduler, for one Program): its clock, `init` and `step`
//! through an engine seam (bench-eval or the IR interpreter), event and value ports, params, the
//! seeded `Rng` and `Time`, the run log, and replay by state hashes. No I/O; builds for `wasm32-unknown-unknown`.

pub mod blobs;
mod build_event;
mod build_key;
mod build_why;
pub mod codes;
pub mod composed;
mod driver;
mod effects;
mod engine;
mod first;
mod log;
mod net;
mod ports;
mod replay;
mod run;
pub mod seam;
mod seconds;
mod source;
mod state_path;
mod text;
mod text_memo;
mod workbench;

pub use build_event::{Boundary, BuildEvent, Cause, Change, Diff, EventNote, KeyPair, RevisionPair, StateFate, causes};
pub use build_key::{
    Build, BuildKey, BuildSpec, KEY_FORMAT, Reads, RecordingSources, Revision, kit_version, next_revision,
};
pub use build_why::{format_build, time_text, why};
pub use codes::{CODES, N026};
pub use composed::{Composed, SetRec};
pub use driver::{Driven, Driver};
pub use effects::{Answered, Asked, Outcome, Refusal};
pub use engine::{EngineKind, EngineUse};
pub use first::{FirstState, FirstStates, init_evaluations};
pub use log::{
    HashEvery, Input, InputKind, LOG_FORMAT, Params, Payload, Phase, RECORD_FORMAT, RunLog, RunRecord, StepHash, Told,
    committed_through, hex,
};
pub use net::{destinations, refused_constant};
pub use ports::{
    Language, Output, ParamInfo, Port, PortEffect, PortKind, ValueDefault, language_at, language_of, param_curve,
    param_overrides, param_unit,
};
pub use replay::{Interval, Replay, StepDifference, bisect, replay, replay_source, replay_start, replay_start_source};
pub use run::{
    AudioBlock, AudioFormat, Clock, CompilerRef, Emitted, HookCall, HookName, Later, Liveness, NotLive, Note, Pacing,
    Run, RunError, RunOptions, TrapAt, clock_of, target_liveness,
};
pub use run::{STORE_INPUT, WALL_INPUT, WallReading};
pub use seconds::Seconds;
pub use source::Source;
pub use state_path::state_at;
pub use text::Text;
pub use workbench::{
    Compose, InstantHash, PartStepDifference, RecordVersion, Taken, WORKBENCH_RECORD_FORMAT, WorkbenchInterval,
    WorkbenchRecord, WorkbenchReplay, WorkbenchRun, bisect_workbench, replay_workbench, replay_workbench_source,
    replay_workbench_start, replay_workbench_start_source,
};
