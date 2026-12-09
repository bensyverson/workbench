//! The findings list as the retired JS core module's slots: one list, written by several sources, in a fixed order.
//!
//! `host` (problems the host or a tool reported, appended to and never emptied), `tests` (the
//! package tests'), `load` (what the texts in force produced: the parser's findings, then the
//! checker's), `halted` (why the frame loop stopped) and `run` (the run's). There is no page slot:
//! the run worker's halts go to `halted`. The run worker writes `tests`, `halted` and `run`.
//!
//! A writer writes every slot it has, then calls [`Diagnostics::notify`] once, so a reader never
//! sees half of a change. Nothing here groups, sorts or removes duplicates: that is the viewer's.

use wb_base::Severity;

/// A slot, in the order the list shows them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Host,
    Tests,
    Load,
    Halted,
    Run,
}

/// Every slot, in the order [`Diagnostics::list`] gives them.
pub const SLOTS: [Slot; 5] = [Slot::Host, Slot::Tests, Slot::Load, Slot::Halted, Slot::Run];

/// One listed diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Who found it: `parser`, `checker`, `run`, `tests`, `host`.
    pub source: String,
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub fix: String,
    /// The file it is in, as the picker names it.
    pub file: Option<String>,
    /// The 1-based line in that file.
    pub line: Option<u32>,
    /// The 1-based column on that line.
    pub column: Option<u32>,
    /// Where it starts in that file, in UTF-16 units: what a click reveals.
    pub offset: Option<u32>,
}

impl Entry {
    pub fn new(source: &str, code: &str, severity: Severity, message: &str, fix: &str) -> Entry {
        Entry {
            source: source.into(),
            code: code.into(),
            severity,
            message: message.into(),
            fix: fix.into(),
            file: None,
            line: None,
            column: None,
            offset: None,
        }
    }

    pub fn at(mut self, file: &str, line: Option<u32>) -> Entry {
        self.file = Some(file.into());
        self.line = line;
        self
    }

    /// Where the finding is within its file: the 1-based column and the UTF-16 offset.
    pub fn within(mut self, column: Option<u32>, offset: Option<u32>) -> Entry {
        self.column = column;
        self.offset = offset;
        self
    }

    /// Where it is, as the pane shows it: `<file> <line>:<column>`, or what part of that is known.
    pub fn place(&self) -> String {
        match (&self.file, self.line, self.column) {
            (Some(f), Some(l), Some(c)) => format!("{f} {l}:{c}"),
            (None, Some(l), Some(c)) => format!("{l}:{c}"),
            (Some(f), Some(l), None) => format!("{f} {l}"),
            (Some(f), None, _) => f.clone(),
            _ => String::new(),
        }
    }

    /// The message and its fix, as one text.
    pub fn message_and_fix(&self) -> String {
        if self.fix.is_empty() {
            self.message.clone()
        } else {
            format!("{} {}", self.message, self.fix)
        }
    }

    /// The row as one line for the browser console: `<place> <code> <severity>: <message> <fix>` (what the page prints, once,
    /// when the row appears).
    pub fn console_line(&self) -> String {
        let place = self.place();
        let at = if place.is_empty() {
            String::new()
        } else {
            format!("{place} ")
        };
        format!(
            "{at}{} {}: {}",
            self.code,
            self.severity.as_str(),
            self.message_and_fix()
        )
    }

    /// The entry as the retired JS core module prints it: `<code> <message>`, then the fix on its own line. What
    /// "differs" compares (the retired JS core module's `listedDiagnostic` text, without the run's `at T=`).
    pub fn text(&self) -> String {
        let mut t = format!("{} {}", self.code, self.message);
        if !self.fix.is_empty() {
            t.push_str("\n  fix: ");
            t.push_str(&self.fix);
        }
        t
    }
}

/// What the run worker's `SLOTS` message holds: the three slots it writes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunSlots {
    pub tests: Vec<Entry>,
    pub halted: Vec<Entry>,
    pub run: Vec<Entry>,
}

#[derive(Default)]
pub struct Diagnostics {
    host: Vec<Entry>,
    tests: Vec<Entry>,
    load: Vec<Entry>,
    halted: Vec<Entry>,
    run: Vec<Entry>,
    /// The texts of the list the last notice told; `None` before the first.
    told: Option<Vec<String>>,
}

impl Diagnostics {
    /// Appends to the `host` slot.
    pub fn report(&mut self, list: Vec<Entry>) {
        self.host.extend(list);
    }

    /// Replaces one of the other slots. `host` is only ever appended to, so it is refused (false).
    pub fn replace(&mut self, slot: Slot, list: Vec<Entry>) -> bool {
        let to = match slot {
            Slot::Host => return false,
            Slot::Tests => &mut self.tests,
            Slot::Load => &mut self.load,
            Slot::Halted => &mut self.halted,
            Slot::Run => &mut self.run,
        };
        *to = list;
        true
    }

    /// Writes the three slots the run worker owns, all together.
    pub fn write_run(&mut self, slots: RunSlots) {
        self.tests = slots.tests;
        self.halted = slots.halted;
        self.run = slots.run;
    }

    /// The entries of one slot.
    pub fn slot(&self, slot: Slot) -> &[Entry] {
        match slot {
            Slot::Host => &self.host,
            Slot::Tests => &self.tests,
            Slot::Load => &self.load,
            Slot::Halted => &self.halted,
            Slot::Run => &self.run,
        }
    }

    /// The slots one after another, in [`SLOTS`]' order.
    pub fn list(&self) -> Vec<Entry> {
        SLOTS.iter().flat_map(|s| self.slot(*s).iter().cloned()).collect()
    }

    /// Another workbench was opened: its tests, halts and run are not this one's. The host's
    /// problems stay; the load slot is the loader's to write.
    pub fn open_another(&mut self) {
        self.tests.clear();
        self.halted.clear();
        self.run.clear();
    }

    /// The list, when it is to be told: the first notice always tells (an empty list included);
    /// after that, when the entries' text differs, in order. A change of only a severity, a
    /// source or a line is not told.
    pub fn notify(&mut self) -> Option<Vec<Entry>> {
        let list = self.list();
        let now: Vec<String> = list.iter().map(Entry::text).collect();
        if self.told.as_ref() == Some(&now) {
            return None;
        }
        self.told = Some(now);
        Some(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(code: &str, message: &str) -> Entry {
        Entry::new("test", code, Severity::Error, message, "")
    }

    #[test]
    fn the_slots_are_host_tests_load_halted_run_and_the_list_follows_that_order() {
        assert_eq!(SLOTS, [Slot::Host, Slot::Tests, Slot::Load, Slot::Halted, Slot::Run]);
        let mut d = Diagnostics::default();
        d.replace(Slot::Run, vec![e("R", "run")]);
        d.replace(Slot::Halted, vec![e("H", "halted")]);
        d.replace(Slot::Load, vec![e("L", "load")]);
        d.replace(Slot::Tests, vec![e("T", "tests")]);
        d.report(vec![e("O", "host")]);
        let codes: Vec<String> = d.list().into_iter().map(|x| x.code).collect();
        assert_eq!(codes, ["O", "T", "L", "H", "R"]);
    }

    #[test]
    fn report_appends_to_host_and_host_is_never_emptied_or_replaced() {
        let mut d = Diagnostics::default();
        d.report(vec![e("A", "one")]);
        d.report(vec![e("B", "two")]);
        assert_eq!(d.slot(Slot::Host).len(), 2);
        assert!(!d.replace(Slot::Host, vec![]));
        d.open_another();
        assert_eq!(d.slot(Slot::Host).len(), 2);
    }

    #[test]
    fn replace_replaces_its_slot_alone_and_a_list_is_a_copy() {
        let mut d = Diagnostics::default();
        d.replace(Slot::Load, vec![e("L1", "a"), e("L2", "b")]);
        d.replace(Slot::Run, vec![e("R", "c")]);
        d.replace(Slot::Load, vec![e("L3", "d")]);
        let mut list = d.list();
        assert_eq!(list.len(), 2);
        list.clear();
        assert_eq!(d.list().len(), 2, "the caller's list is its own");
    }

    #[test]
    fn nothing_is_grouped_sorted_or_deduplicated() {
        let mut d = Diagnostics::default();
        d.replace(Slot::Halted, vec![e("H004", "stopped")]);
        d.replace(Slot::Run, vec![e("H004", "stopped"), e("E1", "z"), e("E0", "a")]);
        let codes: Vec<String> = d.list().into_iter().map(|x| x.code).collect();
        assert_eq!(codes, ["H004", "H004", "E1", "E0"]);
    }

    #[test]
    fn the_first_notify_tells_even_an_empty_list_then_only_a_difference_in_text() {
        let mut d = Diagnostics::default();
        assert_eq!(d.notify(), Some(vec![]), "the first notice tells, empty or not");
        assert_eq!(d.notify(), None);
        d.replace(Slot::Load, vec![e("L1", "x")]);
        assert_eq!(d.notify().unwrap().len(), 1);
        assert_eq!(d.notify(), None);
        // Severity, source and line are not text: not told.
        let mut changed = e("L1", "x");
        changed.severity = Severity::Warning;
        changed.source = "other".into();
        changed.line = Some(9);
        d.replace(Slot::Load, vec![changed]);
        assert_eq!(d.notify(), None);
        // Order is part of the text.
        d.replace(Slot::Load, vec![e("A", "1"), e("B", "2")]);
        assert!(d.notify().is_some());
        d.replace(Slot::Load, vec![e("B", "2"), e("A", "1")]);
        assert!(d.notify().is_some());
    }

    #[test]
    fn a_writer_writes_all_then_notifies_once_so_no_half_change_is_told() {
        let mut d = Diagnostics::default();
        d.notify();
        d.write_run(RunSlots {
            tests: vec![e("T", "t")],
            halted: vec![e("H", "h")],
            run: vec![e("R", "r")],
        });
        let told = d.notify().expect("one notice");
        assert_eq!(told.len(), 3, "all three slots arrive in the one notice");
        assert_eq!(d.notify(), None);
    }

    #[test]
    fn text_is_the_code_the_message_and_the_fix() {
        let x = Entry::new("s", "E001", Severity::Error, "bad", "fix it");
        assert_eq!(x.text(), "E001 bad\n  fix: fix it");
        assert_eq!(Entry::new("s", "E2", Severity::Warning, "bare", "").text(), "E2 bare");
    }

    #[test]
    fn opening_another_workbench_empties_tests_halted_and_run_but_not_host_or_load() {
        let mut d = Diagnostics::default();
        d.report(vec![e("O", "host")]);
        d.replace(Slot::Load, vec![e("L", "l")]);
        d.write_run(RunSlots {
            tests: vec![e("T", "t")],
            halted: vec![e("H", "h")],
            run: vec![e("R", "r")],
        });
        d.open_another();
        let codes: Vec<String> = d.list().into_iter().map(|x| x.code).collect();
        assert_eq!(codes, ["O", "L"]);
    }
}
