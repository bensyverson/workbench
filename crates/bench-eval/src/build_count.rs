//! How many Programs this thread has built, for tests that must show a check builds nothing (the render check's
//! "no build per send value", `[render.check]`). A thread-local, so tests running in parallel do not see each
//! other's builds; a build is counted on the thread that asked for it, whatever stack it then runs on.

use std::cell::Cell;

thread_local! {
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn note_build() {
    BUILDS.with(|b| b.set(b.get() + 1));
}

/// The Programs built (`Program::new`, `build` and their variants) on this thread so far.
pub fn builds_on_this_thread() -> usize {
    BUILDS.with(Cell::get)
}
