//! The edit the page has made for the editor core and not yet handed over. One event can end more than one gesture (two
//! Controls released together, a click that ends a drag): each is described against the text it began on, and the editor
//! takes one edit, so a second release composes with the first rather than replacing it.

use crate::live::{Commit, commit_of};

#[derive(Default)]
pub(super) struct PendingCommit {
    /// The text the first edit since the last take began on, and the edit from it to the text now.
    held: Option<(String, Commit)>,
}

impl PendingCommit {
    /// Records the edit from `base` to `text`. Against a pending one, the edit runs from the pending one's base, so it
    /// carries both; nothing is left pending when the two undo each other.
    pub fn record(&mut self, base: &str, text: &str) {
        let from = self.held.take().map_or_else(|| base.to_owned(), |(from, _)| from);
        if from != text {
            self.held = Some((from.clone(), commit_of(&from, text)));
        }
    }

    pub fn take(&mut self) -> Option<Commit> {
        self.held.take().map(|(_, c)| c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applied(base: &str, c: &Commit) -> String {
        let (start, del) = (c.start as usize, c.del as usize);
        let text = String::from_utf16(&c.text).expect("text");
        format!("{}{}{}", &base[..start], text, &base[start + del..])
    }

    #[test]
    fn two_edits_in_one_event_are_one_commit_from_the_first_base() {
        let mut p = PendingCommit::default();
        p.record("a=1 b=1", "a=2 b=1");
        p.record("a=2 b=1", "a=2 b=3");
        let c = p.take().expect("a commit");
        assert_eq!(applied("a=1 b=1", &c), "a=2 b=3");
        assert!(p.take().is_none(), "taken once");
    }

    #[test]
    fn an_edit_with_no_change_leaves_nothing_and_two_that_undo_each_other_leave_nothing() {
        let mut p = PendingCommit::default();
        p.record("a", "a");
        assert!(p.take().is_none());
        p.record("a", "b");
        p.record("b", "a");
        assert!(p.take().is_none());
    }
}
