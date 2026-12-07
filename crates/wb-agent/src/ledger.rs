//! Undo by request: the history steps a request's writes made. A step is told apart by its identity (wb-core's `u32` id,
//! which names the text it leaves in force), so the person's undo and redo of one leaves it the request's, and an equal
//! text applied anew is the person's.

/// The ids of the history steps one request made, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    steps: Vec<u32>,
}

impl Ledger {
    /// A write made the step `id`.
    pub fn note(&mut self, id: u32) {
        self.steps.push(id);
    }

    /// A later write was folded into step `old`, which is now `new`.
    pub fn amend(&mut self, old: u32, new: u32) {
        if let Some(s) = self.steps.iter_mut().find(|s| **s == old) {
            *s = new;
        }
    }

    /// Step `id` is gone (an amendment left nothing of it).
    pub fn remove(&mut self, id: u32) {
        self.steps.retain(|s| *s != id);
    }

    /// The newest step the request made.
    pub fn last(&self) -> Option<u32> {
        self.steps.last().copied()
    }

    /// How many history steps to undo to take the request back, or why not. `history` is every id in force, newest
    /// first. A step that has left the history (undone, then written over) is not asked for; the rest must be the
    /// newest steps with none between.
    pub fn plan_undo(&self, history: &[u32]) -> Result<usize, String> {
        let present: Vec<u32> = self.steps.iter().copied().filter(|s| history.contains(s)).collect();
        let n = present.len();
        if n == 0 {
            return Ok(0);
        }
        let top: Vec<u32> = history.iter().take(n).rev().copied().collect();
        if top == present {
            return Ok(n);
        }
        // the newest step of the request is not on top: something was made since; otherwise something is between
        if history.first() != present.last() {
            Err("another step is in force since this request, so undoing it would also take that back".to_string())
        } else {
            Err("another step came between this request's changes, so undoing it would also take that back".to_string())
        }
    }
}
