//! Undo history with grouping decided here, not in the page.
//!
//! One history serves every text of the open workbench. A step is one net edit of one file (at
//! byte `start`, `removed` was replaced by `inserted`), or one edit in each of several files
//! (`record_step`). A typing run, a backspace run or one IME composition folds into a single step;
//! a pause, a newline, a paste, a replacement or another file closes it. Each step has a `u32`
//! identity that names the text it leaves in force, so the same text typed again is a new id.

/// Typing runs merge while keystrokes come within this many milliseconds of each other.
pub const GAP_MS: f64 = 1000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Pure insertion.
    Typing,
    /// Pure deletion.
    Deleting,
    /// Replaced a selection.
    Replace,
}

/// One file's part of a step: at byte `start` of file `file`, `removed` became `inserted`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub file: usize,
    pub start: usize,
    pub removed: String,
    pub inserted: String,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub id: u32,
    pub file: usize,
    pub start: usize,
    pub removed: String,
    pub inserted: String,
    /// The step's edits in other files (a step of one typing run has none).
    pub more: Vec<Edit>,
    /// Some file the step changed is package code, not the Program.
    pub package: bool,
    kind: Kind,
    last: f64,
    closed: bool,
    composing: bool,
}

/// What undo or redo did to the text of `file`: replace `del` bytes at `start` with `text`. A step
/// of several files carries the rest in `more`.
pub struct Applied {
    pub id: u32,
    pub file: usize,
    pub start: usize,
    pub del: usize,
    pub text: String,
    pub more: Vec<Applied>,
    /// The step changed package code: a new run is due.
    pub package_code: bool,
}

/// A step as the timeline names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepInfo {
    pub id: u32,
    /// The files it changed, in the order the step holds them.
    pub files: Vec<usize>,
    pub package_code: bool,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Group>,
    redo: Vec<Group>,
    /// Ids already given; one is never given twice, a cleared history included.
    issued: u32,
}

fn classify(removed: &str, inserted: &str) -> Kind {
    match (removed.is_empty(), inserted.is_empty()) {
        (true, _) => Kind::Typing,
        (false, true) => Kind::Deleting,
        (false, false) => Kind::Replace,
    }
}

impl History {
    pub fn depths(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The step in force: the last one not undone, or 0 before any.
    pub fn current(&self) -> u32 {
        self.undo.last().map_or(0, |g| g.id)
    }

    /// The ids of the steps in force, newest first.
    pub fn ids_top_down(&self) -> Vec<u32> {
        self.undo.iter().rev().map(|g| g.id).collect()
    }

    /// The step in force, as the timeline names it.
    pub fn top(&self) -> Option<StepInfo> {
        self.undo.last().map(info)
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    fn fresh(&mut self) -> u32 {
        self.issued = self.issued.wrapping_add(1).max(1);
        self.issued
    }

    /// Ends the open group: the next edit starts a new one.
    pub fn close(&mut self) {
        if let Some(g) = self.undo.last_mut() {
            g.closed = true;
            g.composing = false;
        }
    }

    /// Records an edit of file 0 already applied: at byte `start`, `removed` became `inserted`.
    pub fn record(&mut self, start: usize, removed: &str, inserted: &str, now: f64, composing: bool) {
        self.record_in(0, false, start, removed, inserted, now, composing);
    }

    /// Records an edit of file `file` already applied. `package` says the file is package code.
    #[allow(clippy::too_many_arguments, reason = "one edit's facts, each a plain value")]
    pub fn record_in(
        &mut self,
        file: usize,
        package: bool,
        start: usize,
        removed: &str,
        inserted: &str,
        now: f64,
        composing: bool,
    ) {
        self.redo.clear();
        let kind = classify(removed, inserted);
        let id = self.fresh();
        if let Some(g) = self.undo.last_mut()
            && g.file == file
            && g.more.is_empty()
            && Self::merge(g, start, removed, inserted, kind, now, composing)
        {
            g.last = now;
            g.id = id;
            if g.removed.is_empty() && g.inserted.is_empty() {
                self.undo.pop();
            }
            return;
        }
        // A paste (several characters at once), a newline or a replacement closes its own group.
        let paste = !composing && inserted.chars().nth(1).is_some();
        let newline = inserted == "\n";
        self.undo.push(Group {
            id,
            file,
            start,
            removed: removed.into(),
            inserted: inserted.into(),
            more: Vec::new(),
            package,
            kind,
            last: now,
            closed: !composing && (paste || newline || kind == Kind::Replace),
            composing,
        });
    }

    /// Rewrites the step in force, which is a single edit of `file`, as the net edit `start`, `removed` to `inserted`
    /// and gives it a new identity (an agent's request folds each later write into its one step). An empty net edit
    /// takes the step away. `None`, with nothing changed, when no single-file step is in force.
    pub fn amend_top(&mut self, file: usize, start: usize, removed: &str, inserted: &str) -> Option<u32> {
        let id = self.issued.wrapping_add(1).max(1);
        let g = self.undo.last_mut().filter(|g| g.file == file && g.more.is_empty())?;
        self.issued = id;
        // A step waiting in redo was made on the text this one replaces, so it goes, as in `record_in`.
        self.redo.clear();
        if removed.is_empty() && inserted.is_empty() {
            self.undo.pop();
            return Some(0);
        }
        g.id = id;
        g.start = start;
        g.removed = removed.into();
        g.inserted = inserted.into();
        g.kind = classify(removed, inserted);
        g.closed = true;
        g.composing = false;
        Some(id)
    }

    /// Records one step of edits in several files (or one), already applied, each file once. It
    /// closes the open run before and after, so typing never merges into it. `package` says some
    /// file in it is package code. Nothing is recorded for no edits.
    pub fn record_step(&mut self, mut edits: Vec<Edit>, package: bool) {
        if edits.is_empty() {
            return;
        }
        self.close();
        self.redo.clear();
        let first = edits.remove(0);
        let id = self.fresh();
        self.undo.push(Group {
            id,
            file: first.file,
            start: first.start,
            kind: classify(&first.removed, &first.inserted),
            removed: first.removed,
            inserted: first.inserted,
            more: edits,
            package,
            last: 0.0,
            closed: true,
            composing: false,
        });
    }

    fn merge(
        g: &mut Group,
        start: usize,
        removed: &str,
        inserted: &str,
        kind: Kind,
        now: f64,
        composing: bool,
    ) -> bool {
        if g.closed {
            return false;
        }
        let end = g.start + g.inserted.len();
        if composing || g.composing {
            // Inside one composition every update rewrites the composed text.
            if !(composing && g.composing) || start < g.start || start + removed.len() > end {
                return false;
            }
            let (a, b) = (start - g.start, start + removed.len() - g.start);
            g.inserted.replace_range(a..b, inserted);
            return true;
        }
        if now - g.last > GAP_MS {
            return false;
        }
        match (g.kind, kind) {
            // Typing at the end of the run.
            (Kind::Typing, Kind::Typing) if start == end && inserted != "\n" && inserted.chars().nth(1).is_none() => {
                g.inserted.push_str(inserted);
                true
            }
            // Backspacing over what this run typed.
            (Kind::Typing, Kind::Deleting) if start >= g.start && start + removed.len() == end => {
                g.inserted.truncate(start - g.start);
                true
            }
            // Backspace and forward-delete runs.
            (Kind::Deleting, Kind::Deleting) if start + removed.len() == g.start => {
                g.removed.insert_str(0, removed);
                g.start = start;
                true
            }
            (Kind::Deleting, Kind::Deleting) if start == g.start => {
                g.removed.push_str(removed);
                true
            }
            _ => false,
        }
    }

    pub fn undo(&mut self) -> Option<Applied> {
        let mut g = self.undo.pop()?;
        g.closed = true;
        g.composing = false;
        let a = applied(&g, false);
        self.redo.push(g);
        Some(a)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        let g = self.redo.pop()?;
        let a = applied(&g, true);
        self.undo.push(g);
        Some(a)
    }

    /// Moves the history to the step `id` names (0: before any step) by undoing or redoing, and answers what each
    /// move did, in order, for the texts to take. A step makes nothing: the timeline moved the text, not an edit.
    /// `None`, with nothing moved, when no step the history holds has that id.
    pub fn move_to(&mut self, id: u32) -> Option<Vec<Applied>> {
        let holds = |stack: &[Group]| stack.iter().any(|g| g.id == id);
        let back = id == 0 || holds(&self.undo);
        if !back && !holds(&self.redo) {
            return None;
        }
        let mut moves = Vec::new();
        while self.current() != id {
            moves.push(if back { self.undo()? } else { self.redo()? });
        }
        Some(moves)
    }
}

fn info(g: &Group) -> StepInfo {
    StepInfo {
        id: g.id,
        files: std::iter::once(g.file).chain(g.more.iter().map(|e| e.file)).collect(),
        package_code: g.package,
    }
}

/// The group's edits as what to do to each text: forward (a redo) or back (an undo).
fn applied(g: &Group, forward: bool) -> Applied {
    let one = |file, start, removed: &str, inserted: &str| Applied {
        id: g.id,
        file,
        start,
        del: if forward { removed.len() } else { inserted.len() },
        text: if forward { inserted } else { removed }.to_string(),
        more: Vec::new(),
        package_code: g.package,
    };
    let mut a = one(g.file, g.start, &g.removed, &g.inserted);
    a.more = g
        .more
        .iter()
        .map(|e| one(e.file, e.start, &e.removed, &e.inserted))
        .collect();
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_run_merges_and_pause_splits() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        h.record(1, "", "b", 100.0, false);
        h.record(2, "", "c", 200.0, false);
        assert_eq!(h.depths().0, 1);
        h.record(3, "", "d", 5000.0, false);
        assert_eq!(h.depths().0, 2);
    }

    #[test]
    fn newline_and_paste_close_groups() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        h.record(1, "", "\n", 10.0, false);
        h.record(2, "", "b", 20.0, false);
        assert_eq!(h.depths().0, 3);
        h.record(3, "", "pasted", 30.0, false);
        h.record(9, "", "x", 40.0, false);
        assert_eq!(h.depths().0, 5);
    }

    #[test]
    fn backspace_run_merges() {
        let mut h = History::default();
        h.record(4, "d", "", 0.0, false);
        h.record(3, "c", "", 50.0, false);
        h.record(2, "b", "", 90.0, false);
        assert_eq!(h.depths().0, 1);
        let a = h.undo().unwrap();
        assert_eq!((a.start, a.del, a.text.as_str()), (2, 0, "bcd"));
    }

    #[test]
    fn composition_is_one_group() {
        let mut h = History::default();
        h.record(0, "", "k", 0.0, true);
        h.record(0, "k", "ki", 10.0, true);
        h.record(0, "ki", "\u{6f22}", 20.0, true);
        h.close();
        h.record(3, "", "a", 30.0, false);
        assert_eq!(h.depths().0, 2);
        h.undo();
        let a = h.undo().unwrap();
        assert_eq!((a.del, a.text.as_str()), (3, ""));
    }

    #[test]
    fn undo_redo_round_trip_and_new_edit_clears_redo() {
        let mut h = History::default();
        h.record(0, "", "abc", 0.0, false);
        let u = h.undo().unwrap();
        assert_eq!((u.start, u.del, u.text.as_str()), (0, 3, ""));
        let r = h.redo().unwrap();
        assert_eq!((r.start, r.del, r.text.as_str()), (0, 0, "abc"));
        h.undo();
        h.record(0, "", "z", 10.0, false);
        assert_eq!(h.depths(), (1, 0));
    }

    #[test]
    fn every_step_has_a_u32_id_and_the_same_text_again_is_a_new_step() {
        let mut h = History::default();
        assert_eq!(h.current(), 0, "no step yet");
        h.record(0, "", "a", 0.0, false);
        let first = h.current();
        assert_ne!(first, 0);
        h.undo();
        assert_eq!(h.current(), 0);
        h.record(0, "", "a", 10.0, false);
        assert_ne!(h.current(), first, "the same edit again is a new step");
    }

    #[test]
    fn a_step_keeps_its_id_through_undo_and_redo_and_ids_are_never_reused() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        h.close();
        h.record(1, "", "b", 5000.0, false);
        let (one, two) = (h.depths().0 as u32, h.current());
        assert_eq!(one, 2);
        let undone = h.undo().unwrap();
        assert_eq!(undone.id, two, "an undo names the step it took back");
        assert_ne!(h.current(), two);
        h.redo();
        assert_eq!(h.current(), two);
        let before = h.current();
        h.clear();
        assert_eq!(h.current(), 0);
        h.record(0, "", "z", 0.0, false);
        assert!(h.current() > before, "clearing the history never reuses an id");
    }

    #[test]
    fn moving_to_a_step_by_id_undoes_or_redoes_to_it_and_names_each_move() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        let one = h.current();
        h.close();
        h.record(1, "", "b", 5000.0, false);
        h.close();
        h.record(2, "", "c", 9000.0, false);
        let three = h.current();
        let back = h.move_to(one).expect("a step it holds");
        assert_eq!(back.len(), 2, "two undone");
        assert_eq!((back[0].id, back[0].text.as_str()), (three, ""));
        assert_eq!((h.current(), h.depths()), (one, (1, 2)));
        let fwd = h.move_to(three).expect("a step on the redo side");
        assert_eq!(fwd.len(), 2);
        assert_eq!((fwd[1].id, fwd[1].text.as_str()), (three, "c"));
        assert_eq!(h.depths(), (3, 0));
        assert_eq!(
            h.move_to(three).map(|m| m.len()),
            Some(0),
            "already there: nothing moves"
        );
        assert_eq!(h.move_to(0).map(|m| m.len()), Some(3), "0 is before any step");
        assert_eq!(h.current(), 0);
    }

    #[test]
    fn moving_to_a_step_it_no_longer_holds_moves_nothing() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        let one = h.current();
        h.undo();
        h.record(0, "", "z", 10.0, false);
        assert!(
            h.move_to(one).is_none(),
            "an edit made after an undo took the redo side away"
        );
        assert!(h.move_to(999).is_none());
        assert_eq!(h.depths(), (1, 0));
    }

    #[test]
    fn a_merged_typing_run_is_one_step_with_a_fresh_id_for_each_text() {
        let mut h = History::default();
        h.record(0, "", "a", 0.0, false);
        let a = h.current();
        h.record(1, "", "b", 10.0, false);
        assert_eq!(h.depths().0, 1);
        assert_ne!(
            h.current(),
            a,
            "the id names the text, so a text that grew is another id"
        );
    }

    #[test]
    fn a_step_names_the_files_it_changed_and_whether_one_is_package_code() {
        let mut h = History::default();
        h.record_in(0, false, 0, "", "x", 0.0, false);
        h.close();
        h.record_in(2, true, 0, "", "y", 5000.0, false);
        let s = h.top().unwrap();
        assert_eq!(s.files, vec![2]);
        assert!(s.package_code);
        let u = h.undo().unwrap();
        assert_eq!((u.file, u.package_code), (2, true));
        let u = h.undo().unwrap();
        assert_eq!((u.file, u.package_code), (0, false));
    }

    #[test]
    fn typing_in_two_files_never_merges_into_one_step() {
        let mut h = History::default();
        h.record_in(0, false, 0, "", "a", 0.0, false);
        h.record_in(1, true, 0, "", "b", 10.0, false);
        assert_eq!(h.depths().0, 2);
    }

    #[test]
    fn one_step_can_change_several_files_and_undoes_all_of_them() {
        let mut h = History::default();
        h.record_step(
            vec![
                Edit {
                    file: 0,
                    start: 0,
                    removed: "a".into(),
                    inserted: "A".into(),
                },
                Edit {
                    file: 3,
                    start: 4,
                    removed: "".into(),
                    inserted: "zz".into(),
                },
            ],
            true,
        );
        assert_eq!(h.depths(), (1, 0));
        assert_eq!(h.top().unwrap().files, vec![0, 3]);
        let u = h.undo().unwrap();
        assert_eq!((u.file, u.start, u.del, u.text.as_str()), (0, 0, 1, "a"));
        assert_eq!(u.more.len(), 1);
        assert_eq!((u.more[0].file, u.more[0].start, u.more[0].del), (3, 4, 2));
        let r = h.redo().unwrap();
        assert_eq!(r.more[0].text, "zz");
    }

    #[test]
    fn a_multi_file_step_closes_the_typing_run_before_and_after_it() {
        let mut h = History::default();
        h.record_in(0, false, 0, "", "a", 0.0, false);
        h.record_step(
            vec![Edit {
                file: 1,
                start: 0,
                removed: "".into(),
                inserted: "q".into(),
            }],
            true,
        );
        h.record_in(0, false, 1, "", "b", 20.0, false);
        assert_eq!(h.depths().0, 3);
    }
}
