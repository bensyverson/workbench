//! A part's Control with `to:` on the workbench page (leaf m38qGl, `[control.to]`): its value is written as the literal of
//! its target, as a slider's is. A move previews the composed run with the literal written; the release is one
//! [`Commit`](crate::live::Commit) for the editor core. The slider and the Control share the one gesture the page holds
//! (`Inner::drag`) and the one write (`Cache::write_at`, which a Grip's drag takes too). A target whose literal is a package
//! file's writes that file: the preview is a new version of the package files and the release is that file's edit
//! (leaf vv4Gs1, project/2026-12-07-package-file-writes-design.md).

use super::{Drag, DragBy, Inner, Owned, Version};
use crate::live_bench_views::Write;
use crate::live_host::Cache;
use bench_check::FileId;
use bench_eval::Written;
use std::collections::BTreeMap;
use wb_run::{InputKind, Phase};
use wb_ui::grips::{Basis, Refusal, apply_edits};

impl<'a> Inner<'a> {
    /// Puts what the parts' Controls wrote in the text, in order, each as the slider's moves are: a preview is in force
    /// until the release, which is the commit. A write the text refuses is said in `refused`, by address, and the Control
    /// plays nothing (it has no input to play into).
    pub(super) fn apply_writes(&mut self, writes: Vec<Write>) {
        for w in writes {
            // one gesture holds the text at a time: a Grip's preview is taken back, so this edit is described against the
            // text the editor holds
            if self.desk.is_dragging() {
                self.cancel_drag();
            }
            let by = DragBy::Control(w.to.clone());
            if self.drag.as_ref().is_some_and(|d| d.by != by) {
                self.finish_drag();
            }
            let put = match &w.literal {
                Some(literal) => self.put(by, &w.to, w.release, |cache, base| {
                    cache.write_at(base, &w.to, literal.clone())
                }),
                None => Ok(()),
            };
            match put {
                Ok(()) => {
                    self.refused.remove(&w.to);
                }
                Err(why) => {
                    // a refused write drops that preview alone: the drag lives, and its release commits the last good one
                    self.refused.insert(w.to.clone(), why);
                }
            }
            if w.release {
                self.finish_drag();
            }
        }
    }

    /// Reads what the parts' Controls with `to:` or `shows:` show: a target's literal from the text in force
    /// (`[control.record]`: their first value is the target's, and an edit, a commit or an undo moves it), a state's
    /// field from the part's state now (`[control.shows]`); whether it changed since the form last drew.
    pub(super) fn set_part_targets(&mut self) -> bool {
        let Some(pc) = &self.part_controls else {
            return false;
        };
        let controls = pc.controls().to_vec();
        let shows = pc.shows_sources();
        if controls.iter().all(|c| c.to.is_none()) && shows.is_empty() {
            return false;
        }
        let owned: &Owned = self.owned;
        let text = self.text.clone();
        if self.cache.on_text(owned.provider(), &owned.name, &text).is_err() {
            return false;
        }
        let states: Vec<_> = shows
            .iter()
            .map(|(_, part, _)| self.run.part(part).map(|r| r.state()))
            .collect();
        let mut now = BTreeMap::new();
        self.cache.with(|ck, program| {
            for c in &controls {
                if let Some(f) =
                    c.to.as_deref()
                        .and_then(|to| program.value_at(to))
                        .and_then(|v| wb_ui::controls_read::field_of(ck, &v))
                {
                    now.insert(c.name.clone(), f);
                }
            }
            for ((name, _, path), state) in shows.iter().zip(&states) {
                let Some(read) = state
                    .as_ref()
                    .and_then(|s| wb_ui::controls_read::state_field(ck, s, path))
                else {
                    continue;
                };
                // on an optional target, the state's value is the Program's pick while it is `none` (`[control.auto]`)
                let shown = match controls.iter().find(|c| c.name == *name) {
                    Some(c) => c.shown_of(now.get(name).cloned(), Some(read)),
                    None => Some(read),
                };
                if let Some(f) = shown {
                    now.insert(name.clone(), f);
                }
            }
        });
        self.part_controls.as_mut().is_some_and(|pc| pc.set_targets(now))
    }

    /// Writes into the text and package files its gesture began on (or those in force, for a new gesture) with `write`,
    /// and puts the result in force: a literal of the workbench file changes the text, one of a package file a new
    /// version of the files (project/2026-12-07-package-file-writes-design.md). Why not, when it cannot be.
    pub(super) fn put(
        &mut self,
        by: DragBy,
        what: &str,
        release: bool,
        write: impl FnOnce(&Cache<'_>, &str) -> Result<Written, Refusal>,
    ) -> Result<(), String> {
        let owned: &'a Owned = self.owned;
        let (base, files) = match &self.drag {
            Some(d) => (d.base.clone(), d.files),
            None => (self.text.clone(), owned.now()),
        };
        self.cache.on_text(files, &owned.name, &base)?;
        let written = write(&self.cache, &base).map_err(|r| format!("{} {}", r.code, r.message))?;
        let (text, now) = if written.file == FileId(0) {
            (apply_edits(&base, &[written.edit]), files)
        } else {
            let (path, held) = self.package_file(written.file, files).map_err(|file| {
                format!("H012 `{what}` is written in the file `{file}`, which is not a package file the page holds")
            })?;
            let changed = apply_edits(&held, &[written.edit]);
            let cand = owned.candidate(files.with_file(&path, &changed));
            (base.clone(), owned.hold(&cand))
        };
        // the entry the run logs for the write: a preview, which the count skips, or the release's own, which is the drag's
        let (mut last_preview, mut release_logged) = match self.drag.as_ref() {
            Some(d) if d.by == by => (d.last_preview, d.release_logged),
            _ => (None, false),
        };
        if text != self.text || !std::ptr::eq(now, owned.now()) {
            self.preview_in(now, &text)?;
            let at = self.run.log().len() - 1;
            if release {
                release_logged = true;
            } else {
                self.run.set_phase(at, Phase::Preview);
                last_preview = Some(at);
            }
        }
        self.drag = Some(Drag {
            by,
            base,
            files,
            last_preview,
            release_logged,
        });
        Ok(())
    }

    /// The run path (`<package label>/<path in the package>`) and text of the package file `file` of the checked text the
    /// cache is on, as the version `files` holds it; the file's path when it is no package file of theirs, or theirs moved
    /// from the text that was checked.
    fn package_file(&self, file: FileId, files: &Version) -> Result<(String, String), String> {
        let ck = self.cache.checked();
        let f = ck.file(file);
        let path = f.pkg.as_ref().map(|label| format!("{label}/{}", f.path));
        match path.as_deref().and_then(|p| Some((p, files.file(p)?))) {
            Some((p, text)) if text == f.text.as_str() => Ok((p.to_owned(), text.into_owned())),
            _ => Err(f.path.clone()),
        }
    }

    /// Ends a Control's gesture with no commit (a panel's drag a redraw lost, gO9SUj): the text and files it began on
    /// are put in force again, logged as a preview, so the drag leaves neither an edit nor an input behind.
    pub(super) fn abandon_drag(&mut self) {
        if !matches!(self.drag.as_ref().map(|d| &d.by), Some(DragBy::Control(_))) {
            return;
        }
        let Some(d) = self.drag.take() else { return };
        if (d.base != self.text || !std::ptr::eq(d.files, self.owned.now()))
            && self.preview_in(d.files, &d.base).is_ok()
        {
            let at = self.run.log().len() - 1;
            self.run.set_phase(at, Phase::Preview);
        }
    }

    /// Ends the gesture: what its preview changed from the text and files it began on is the commit, one edit per file.
    pub(super) fn finish_drag(&mut self) {
        let Some(d) = self.drag.take() else {
            return;
        };
        // a release at the value the text already holds logs no rebuild: the drag's last preview stands for its commit
        if !d.release_logged
            && let Some(at) = d.last_preview
            && self.run.log().get(at).is_some_and(|i| i.kind == InputKind::Rebuild)
        {
            self.run.set_phase(at, Phase::Commit);
        }
        self.record_from(&d.base, d.files);
    }

    /// Records what changed from `base`, a text and the version of the package files it was built on, to the text and
    /// files in force, as the commit: one edit per file. A version no longer held records the text's edit alone.
    pub(super) fn record_since(&mut self, base: &Basis) {
        let owned: &'a Owned = self.owned;
        match owned.find(&base.version) {
            Some(files) => self.record_from(&base.text, files),
            None => {
                if base.text != self.text {
                    self.commit.record(None, &base.text, &self.text);
                }
            }
        }
    }

    fn record_from(&mut self, text: &str, files: &Version) {
        if text != self.text {
            self.commit.record(None, text, &self.text);
        }
        let now = self.owned.now();
        if std::ptr::eq(files, now) {
            return;
        }
        for f in now.files() {
            let text = String::from_utf8_lossy(&f.bytes);
            if let Some(was) = files.file(&f.path).as_deref()
                && was != text
            {
                self.commit.record(Some(&f.path), was, &text);
            }
        }
    }
}
