//! A Bench Program's run (kit/run's scheduler, for one Program): its clock, `init` and `step`
//! through bench-eval, event and value ports, params, the seeded `Rng` and `Time`, the run log,
//! and replay by state hashes. No I/O; builds for `wasm32-unknown-unknown`.

pub mod codes;
mod log;
mod ports;
mod replay;
mod run;
mod seconds;

pub use codes::CODES;
pub use log::{Input, InputKind, LOG_FORMAT, RECORD_FORMAT, RunLog, RunRecord, StepHash, hex};
pub use ports::{ParamInfo, Port, PortKind};
pub use replay::{Replay, replay};
pub use run::{Clock, Emitted, Run, RunError, RunOptions};
pub use seconds::Seconds;
