//! Undo history with grouping decided here, not in the page.
//!
//! A group is one net edit: at byte `start`, `removed` was replaced by `inserted`. A typing run,
//! a backspace run or one IME composition folds into a single group; a pause, a newline, a
//! paste or a replacement closes it.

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

#[derive(Clone, Debug)]
pub struct Group {
    pub start: usize,
    pub removed: String,
    pub inserted: String,
    kind: Kind,
    last: f64,
    closed: bool,
    composing: bool,
}

/// What undo or redo did to the text: replace `del` bytes at `start` with `text`.
pub struct Applied {
    pub start: usize,
    pub del: usize,
    pub text: String,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Group>,
    redo: Vec<Group>,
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

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Ends the open group: the next edit starts a new one.
    pub fn close(&mut self) {
        if let Some(g) = self.undo.last_mut() {
            g.closed = true;
            g.composing = false;
        }
    }

    /// Records an edit already applied: at byte `start`, `removed` became `inserted`.
    pub fn record(&mut self, start: usize, removed: &str, inserted: &str, now: f64, composing: bool) {
        self.redo.clear();
        let kind = classify(removed, inserted);
        if let Some(g) = self.undo.last_mut()
            && Self::merge(g, start, removed, inserted, kind, now, composing)
        {
            g.last = now;
            if g.removed.is_empty() && g.inserted.is_empty() {
                self.undo.pop();
            }
            return;
        }
        // A paste (several characters at once), a newline or a replacement closes its own group.
        let paste = !composing && inserted.chars().nth(1).is_some();
        let newline = inserted == "\n";
        self.undo.push(Group {
            start,
            removed: removed.into(),
            inserted: inserted.into(),
            kind,
            last: now,
            closed: !composing && (paste || newline || kind == Kind::Replace),
            composing,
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
        let a = Applied {
            start: g.start,
            del: g.inserted.len(),
            text: g.removed.clone(),
        };
        self.redo.push(g);
        Some(a)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        let g = self.redo.pop()?;
        let a = Applied {
            start: g.start,
            del: g.removed.len(),
            text: g.inserted.clone(),
        };
        self.undo.push(g);
        Some(a)
    }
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
}
