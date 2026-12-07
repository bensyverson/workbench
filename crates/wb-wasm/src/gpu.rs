//! The page's answer to a GPU request: a read's pixels, or the log of a program that did not
//! build, as the bytes of a `wb_abi::GpuAnswer`. It is the `live_measured` pattern: a call on the
//! run worker's instance, which asked. A failed program's log becomes a finding of the live views
//! (`Live::gpu_answered`); pixels for a parity check or the pixel debugger are the GPU leaf's, and until then are checked and
//! dropped.

use crate::{BAD_RUN_MESSAGE, bytes};

/// The page's answer to a `GPU_READ` or a failed `GPU_PROGRAM`: 0 when taken, -3 when the bytes are not an answer.
#[unsafe(no_mangle)]
pub extern "C" fn live_gpu_answered(answer: *const u8, len: usize) -> i32 {
    match wb_abi::GpuAnswer::decode(bytes(answer, len)) {
        Ok(a) => {
            crate::live::gpu_answered(&a);
            0
        }
        Err(_) => BAD_RUN_MESSAGE,
    }
}
