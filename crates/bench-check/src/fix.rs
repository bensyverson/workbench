//! Applying the checker's edits: check, apply what is trusted, check again, until nothing is
//! left to apply or the pass bound is reached. No I/O: the caller gives the text and writes
//! what comes back.
//!
//! A pass applies, per file, every diagnostic whose edits are trusted enough (`FixOptions::up_to`)
//! and do not collide with an earlier one in the pass (a collision waits for the next pass, when
//! the checker has re-read the file). Edits to a file the host cannot write (a package: one
//! file named by a package name, not a path) are never applied.

use crate::checked::{Checked, FileId};
use crate::source::SourceProvider;
use std::collections::BTreeMap;
use wb_base::{Applicability, Edit, OffsetMap};

/// Passes before the loop gives up. Each pass applies every non-colliding fix, so a program
/// needs more than a few only when fixes keep uncovering new ones.
pub const MAX_PASSES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixOptions {
    /// The least trusted edits to apply: `Safe` applies only safe ones, `Suggested` both.
    pub up_to: Applicability,
    /// Bound on the passes; see [`Stop::PassLimit`].
    pub max_passes: usize,
}

impl Default for FixOptions {
    fn default() -> FixOptions {
        FixOptions {
            up_to: Applicability::Safe,
            max_passes: MAX_PASSES,
        }
    }
}

/// One diagnostic's edits that were applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedFix {
    pub file: String,
    pub code: String,
    /// The line the finding started on, from 1, in the text of the pass that fixed it.
    pub line: u32,
    pub applicability: Applicability,
}

/// A file the fixes changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedFile {
    pub path: String,
    pub before: String,
    pub after: String,
}

/// Why the loop ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// A check found no edit left to apply: the fixed point.
    NothingLeft,
    /// `max_passes` passes ran and the last check still had edits to apply. What the passes
    /// did is kept; `Fixed::remaining` is the check after the last one.
    PassLimit,
}

pub struct Fixed {
    /// The files that changed: the entry first, then imports in the order they first changed.
    pub files: Vec<FixedFile>,
    /// Every fix applied, pass by pass, each pass in source order.
    pub applied: Vec<AppliedFix>,
    /// Passes that applied something.
    pub passes: usize,
    pub stop: Stop,
    /// The check of the final text: what is still wrong.
    pub remaining: Checked,
    /// Edits `remaining` still carries that `up_to` did not allow.
    pub skipped_suggested: usize,
    /// Edits `remaining` still carries in a file that cannot be written (a package).
    pub skipped_unwritable: usize,
}

/// The program's texts as the passes have changed them, over what the caller provides.
struct Overlay<'a> {
    base: &'a dyn SourceProvider,
    changed: BTreeMap<String, String>,
}

impl SourceProvider for Overlay<'_> {
    fn file(&self, path: &str) -> Option<String> {
        self.changed.get(path).cloned().or_else(|| self.base.file(path))
    }
    fn package(&self, name: &str) -> Option<String> {
        self.base.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.base.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.base.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.base.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.base.data_glob(package, pattern)
    }
    fn package_notes(&self, name: &str) -> Vec<crate::PackageNote> {
        self.base.package_notes(name)
    }
}

/// Two edit sets that cannot both be applied in one pass: some pair overlaps or starts at one
/// offset (the order of two insertions there is not the checker's to promise across findings).
fn collide(a: &[Edit], b: &[Edit]) -> bool {
    a.iter().any(|x| {
        b.iter()
            .any(|y| x.range.start == y.range.start || (x.range.start < y.range.end && y.range.start < x.range.end))
    })
}

/// Applies edits to `text`, last first so earlier offsets stay true. The edits must not overlap
/// and must lie on character boundaries inside `text` (the checker's do; a violation panics).
fn apply(text: &str, edits: &[&Edit]) -> String {
    let mut sorted: Vec<&Edit> = edits.to_vec();
    sorted.sort_by_key(|e| (e.range.start, e.range.end));
    let mut out = text.to_string();
    for e in sorted.iter().rev() {
        out.replace_range(e.range.start..e.range.end, &e.text);
    }
    out
}

/// The program's text as the passes have changed it.
struct Run<'a> {
    entry_path: &'a str,
    provider: &'a dyn SourceProvider,
    entry: String,
    overlay: Overlay<'a>,
    /// First change of each file: its text before, in the order files first changed.
    before: Vec<(String, String)>,
    applied: Vec<AppliedFix>,
    passes: usize,
}

impl Run<'_> {
    /// A file the host can write: the entry, or a file the provider answers for by path.
    fn writable(&self, c: &Checked, id: FileId) -> bool {
        let path = &c.file(id).path;
        id != c.core_file && (path == self.entry_path || self.provider.file(path).is_some())
    }

    fn text_of(&self, path: &str) -> String {
        if path == self.entry_path {
            self.entry.clone()
        } else {
            self.overlay.file(path).unwrap_or_default()
        }
    }

    /// The diagnostics to apply, per file in source order, minus the colliding ones.
    fn picks(&self, c: &Checked, opts: &FixOptions) -> BTreeMap<FileId, Vec<usize>> {
        let mut picks: BTreeMap<FileId, Vec<usize>> = BTreeMap::new();
        for (i, d) in c.diagnostics.iter().enumerate() {
            let dg = &d.diagnostic;
            if dg.edits.is_empty() || dg.applicability > opts.up_to || !self.writable(c, d.file) {
                continue;
            }
            let chosen = picks.entry(d.file).or_default();
            if !chosen
                .iter()
                .any(|&j| collide(&c.diagnostics[j].diagnostic.edits, &dg.edits))
            {
                chosen.push(i);
            }
        }
        picks
    }

    fn apply_pass(&mut self, c: &Checked, picks: BTreeMap<FileId, Vec<usize>>) {
        self.passes += 1;
        for (file, chosen) in picks {
            let path = c.file(file).path.clone();
            let text = self.text_of(&path);
            let map = OffsetMap::new(&text);
            for &i in &chosen {
                let dg = &c.diagnostics[i].diagnostic;
                self.applied.push(AppliedFix {
                    file: path.clone(),
                    code: dg.code.clone(),
                    line: map.position(dg.range.start).map_or(1, |p| p.line),
                    applicability: dg.applicability,
                });
            }
            let edits: Vec<&Edit> = chosen
                .iter()
                .flat_map(|&i| c.diagnostics[i].diagnostic.edits.iter())
                .collect();
            let fixed = apply(&text, &edits);
            if !self.before.iter().any(|(p, _)| *p == path) {
                self.before.push((path.clone(), text));
            }
            if path == self.entry_path {
                self.entry = fixed;
            } else {
                self.overlay.changed.insert(path, fixed);
            }
        }
    }

    fn finish(self, remaining: Checked, stop: Stop, opts: &FixOptions) -> Fixed {
        let (mut skipped_suggested, mut skipped_unwritable) = (0, 0);
        for d in remaining.diagnostics.iter().filter(|d| !d.diagnostic.edits.is_empty()) {
            if d.diagnostic.applicability > opts.up_to {
                skipped_suggested += 1;
            } else if !self.writable(&remaining, d.file) {
                skipped_unwritable += 1;
            }
        }
        let files = self
            .before
            .iter()
            .map(|(path, was)| FixedFile {
                path: path.clone(),
                before: was.clone(),
                after: self.text_of(path),
            })
            .collect();
        Fixed {
            files,
            applied: self.applied,
            passes: self.passes,
            stop,
            remaining,
            skipped_suggested,
            skipped_unwritable,
        }
    }
}

/// Checks `entry_text` and its imports, applies the edits `opts` allows, and repeats.
pub fn fix(entry_path: &str, entry_text: &str, provider: &dyn SourceProvider, opts: &FixOptions) -> Fixed {
    let mut run = Run {
        entry_path,
        provider,
        entry: entry_text.to_string(),
        overlay: Overlay {
            base: provider,
            changed: BTreeMap::new(),
        },
        before: Vec::new(),
        applied: Vec::new(),
        passes: 0,
    };
    loop {
        let checked = crate::check(entry_path, &run.entry, &run.overlay);
        let picks = run.picks(&checked, opts);
        if picks.is_empty() {
            return run.finish(checked, Stop::NothingLeft, opts);
        }
        if run.passes == opts.max_passes {
            return run.finish(checked, Stop::PassLimit, opts);
        }
        run.apply_pass(&checked, picks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_base::Span;

    fn e(a: usize, b: usize, t: &str) -> Edit {
        Edit {
            range: Span::new(a, b),
            text: t.into(),
        }
    }

    #[test]
    fn edits_that_overlap_or_start_together_collide() {
        assert!(collide(&[e(0, 5, "")], &[e(3, 8, "")]));
        assert!(collide(&[e(2, 2, "try ")], &[e(2, 2, "try ")]));
        assert!(collide(&[e(0, 9, "")], &[e(2, 4, "")]));
    }

    #[test]
    fn edits_that_touch_or_are_apart_do_not() {
        assert!(!collide(&[e(0, 5, "")], &[e(5, 8, "")]));
        assert!(!collide(&[e(0, 2, "")], &[e(4, 4, "x")]));
        assert!(!collide(&[e(5, 5, "x")], &[e(0, 5, "")]));
    }

    #[test]
    fn edits_apply_from_the_back() {
        let edits = [e(0, 1, "AA"), e(3, 3, "-")];
        let refs: Vec<&Edit> = edits.iter().collect();
        assert_eq!(apply("abcd", &refs), "AAbc-d");
    }
}
