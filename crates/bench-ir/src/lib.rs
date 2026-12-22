//! Bench IR: a typed, structured tree of statements and expressions over numbered locals, one
//! function per monomorphic function, with every type in one interned table. See
//! `project/2026-12-04-bench-ir-design.md` and the README.

pub mod build;
pub mod esp32;
pub mod gpu;
mod gpu_kit;
pub mod interp;
pub mod ir;
pub mod lower;
pub mod needs;
pub mod print;
pub mod profile;
pub mod proof;
pub mod shape;
pub mod span;
pub mod types;
pub mod verify;

pub use build::FuncBuilder;
pub use esp32::ESP32_C3;
pub use gpu::{GPU, check_gpu_slots, is_picture, is_texel};
pub use gpu_kit::KIT_CALL;
pub use ir::*;
pub use lower::{GpuSlot, LowerError, lower, lower_gpu_slots, lower_in, lower_program, lower_program_with};
pub use needs::{Need, NeedAt, needs_of, needs_with_all_traps};
pub use print::{PrintOptions, print_program, print_program_with};
pub use profile::{FULL, Profile, ProfileFinding, Severity, check_function, check_hooks, profile, profiles};
pub use proof::{Interval, Proven, interval_of, prove};
pub use shape::{Shape, print_inits, print_shape};
pub use span::SrcSpan;
pub use types::*;
pub use verify::{Finding, Node, PrimSigs, Rule, verify, verify_with};
