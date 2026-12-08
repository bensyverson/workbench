//! The edits the page has made for the editor core and not yet handed over. One event can end more than one gesture (two
//! Controls released together, a click that ends a drag): each is described against the text it began on, and the editor
//! takes the event's edits as one step, so a second release in the same file composes with the first rather than
//! replacing it, and a release in another file joins the step as that file's edit
//! (project/2026-12-07-package-file-writes-design.md).

use crate::live::{Commit, commit_of};

#[derive(Default)]
pub(super) struct PendingCommit {
    /// Per file (`None`: the Program), in the order first written: the text the first edit since the last take began on,
    /// and the edit from it to the text now.
    held: Vec<(Option<String>, String, Commit)>,
}

impl PendingCommit {
    /// Records the edit of `file` from `base` to `text`. Against a pending one of the same file, the edit runs from the
    /// pending one's base, so it carries both; nothing is left pending for a file when the two undo each other.
    pub fn record(&mut self, file: Option<&str>, base: &str, text: &str) {
        let at = self.held.iter().position(|(f, ..)| f.as_deref() == file);
        let from = match at {
            Some(i) => self.held.remove(i).1,
            None => base.to_owned(),
        };
        if from != text {
            let c = commit_of(file.map(str::to_owned), &from, text);
            let entry = (file.map(str::to_owned), from, c);
            match at {
                Some(i) => self.held.insert(i, entry),
                None => self.held.push(entry),
            }
        }
    }

    /// The pending edits, one per file, for the editor core to take as one step.
    pub fn take(&mut self) -> Vec<Commit> {
        std::mem::take(&mut self.held).into_iter().map(|(_, _, c)| c).collect()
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
        p.record(None, "a=1 b=1", "a=2 b=1");
        p.record(None, "a=2 b=1", "a=2 b=3");
        let c = p.take();
        assert_eq!(c.len(), 1);
        assert_eq!(applied("a=1 b=1", &c[0]), "a=2 b=3");
        assert!(p.take().is_empty(), "taken once");
    }

    #[test]
    fn an_edit_with_no_change_leaves_nothing_and_two_that_undo_each_other_leave_nothing() {
        let mut p = PendingCommit::default();
        p.record(None, "a", "a");
        assert!(p.take().is_empty());
        p.record(None, "a", "b");
        p.record(None, "b", "a");
        assert!(p.take().is_empty());
    }

    #[test]
    fn edits_of_two_files_are_one_step_each_files_edit_named_and_composed_alone() {
        let mut p = PendingCommit::default();
        p.record(None, "x=1", "x=2");
        p.record(Some("lens/a.bench"), "r=60 t=6", "r=55 t=6");
        p.record(Some("lens/a.bench"), "r=55 t=6", "r=55 t=4");
        let c = p.take();
        assert_eq!(c.len(), 2, "{c:?}");
        assert_eq!((c[0].file.as_deref(), applied("x=1", &c[0])), (None, "x=2".to_owned()));
        assert_eq!(c[1].file.as_deref(), Some("lens/a.bench"));
        assert_eq!(applied("r=60 t=6", &c[1]), "r=55 t=4");
        assert_eq!(c[1].base_hash, wb_abi::text_hash("r=60 t=6".encode_utf16()));
    }

    #[test]
    fn a_file_whose_edits_undo_each_other_leaves_the_other_files_edit() {
        let mut p = PendingCommit::default();
        p.record(Some("lens/a.bench"), "r=60", "r=55");
        p.record(None, "x=1", "x=2");
        p.record(Some("lens/a.bench"), "r=55", "r=60");
        let c = p.take();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].file, None);
    }
}
