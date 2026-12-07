#![doc = include_str!("../README.md")]

pub mod binary;
mod core;
mod core_list;
mod core_math;
mod core_str;
pub mod fmt;
pub mod json;
pub mod num;
mod trap;
pub mod value;

pub use core::{CoreCx, CoreHost, HostCalls};
pub use trap::{
    Budget, Counts, Engine, Execution, Flow, Internal, Meter, NATIVE_STACK_CAP, Outcome, R, RunError, STACK_BASE,
    STACK_PER_CALL, Trap, TrapKind, WASM_STACK_BYTES, default_stack_bytes,
};
pub use value::{FuncVal, Key, ParamId, Rec, Val, same_value_zero, val_cmp, val_eq};
