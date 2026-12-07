//! The page's answer to a GPU request: a read's pixels, or the log of a program that did not
//! build, as the bytes of a `wb_abi::GpuAnswer`. It is the `live_measured` pattern: a call on the
//! run worker's instance, which asked. The core's side (mapping a failed log to a finding, taking
//! pixels for a parity check or the pixel debugger) is the GPU leaf's; until then the bytes are
//! checked and taken, and nothing is painted.

use crate::{BAD_RUN_MESSAGE, bytes};

/// The page's answer to a `GPU_READ` or a failed `GPU_PROGRAM`: 0 when taken, -3 when the bytes are not an answer.
#[unsafe(no_mangle)]
pub extern "C" fn live_gpu_answered(answer: *const u8, len: usize) -> i32 {
    match wb_abi::GpuAnswer::decode(bytes(answer, len)) {
        Ok(_) => 0,
        Err(_) => BAD_RUN_MESSAGE,
    }
}
