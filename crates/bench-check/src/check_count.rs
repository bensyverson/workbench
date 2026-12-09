//! How many checks this thread has made, for tests that hold an operation (a workbench open, an edit) to the checks it
//! needs. A thread-local, so tests running in parallel do not see each other's checks.

use std::cell::Cell;

thread_local! {
    static CHECKS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn note_check() {
    CHECKS.with(|c| c.set(c.get() + 1));
}

/// The checks made (`check` and `check_with_core`) on this thread so far.
pub fn checks_on_this_thread() -> usize {
    CHECKS.with(Cell::get)
}
