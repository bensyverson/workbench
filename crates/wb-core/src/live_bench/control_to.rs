//! A part's Control with `to:` on the workbench page (leaf m38qGl, `[control.to]`): its value is written as the literal of
//! its target, as a slider's is. A move previews the composed run with the literal written; the release is one
//! [`Commit`](crate::live::Commit) for the editor core. The slider and the Control share the one gesture the page holds
//! (`Inner::drag`) and the one write (`Cache::write_at`, which a Grip's drag takes too).

use super::{Drag, DragBy, Inner, Owned};
use crate::live_bench_views::Write;
use crate::live_host::Cache;
use bench_check::FileId;
use bench_eval::Written;
use std::collections::BTreeMap;
use wb_ui::grips::{Refusal, apply_edits};

impl Inner<'_> {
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
                Some(literal) => self.put(by, &w.to, |cache, base| cache.write_at(base, &w.to, literal.clone())),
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

    /// Reads what the parts' Controls with `to:` show, from the text in force (`[control.record]`: their first value is the
    /// target's literal, and an edit, a commit or an undo moves it); whether it changed since the form last drew.
    pub(super) fn set_part_targets(&mut self) -> bool {
        let Some(pc) = &self.part_controls else {
            return false;
        };
        let controls = pc.controls().to_vec();
        if controls.iter().all(|c| c.to.is_none()) {
            return false;
        }
        let owned: &Owned = self.owned;
        let text = self.text.clone();
        if self.cache.on_text(owned.provider(), &owned.name, &text).is_err() {
            return false;
        }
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
        });
        self.part_controls.as_mut().is_some_and(|pc| pc.set_targets(now))
    }

    /// Writes into the text its gesture began on (or the text in force, for a new gesture) with `write`, and puts the
    /// result in force. Why not, when it cannot be.
    pub(super) fn put(
        &mut self,
        by: DragBy,
        what: &str,
        write: impl FnOnce(&Cache<'_>, &str) -> Result<Written, Refusal>,
    ) -> Result<(), String> {
        let base = match &self.drag {
            Some(d) => d.base.clone(),
            None => self.text.clone(),
        };
        let owned: &Owned = self.owned;
        self.cache.on_text(owned.provider(), &owned.name, &base)?;
        let written = write(&self.cache, &base).map_err(|r| format!("{} {}", r.code, r.message))?;
        // a literal the workbench file does not hold is in a package file, which is not the run's text (as a Grip's is not)
        if written.file != FileId(0) {
            return Err(format!(
                "H012 `{what}` is written in the package file `{}`, which the page does not take yet",
                self.cache.checked().file(written.file).path
            ));
        }
        let text = apply_edits(&base, &[written.edit]);
        if text != self.text {
            self.preview_text(&text)?;
        }
        self.drag = Some(Drag { by, base });
        Ok(())
    }

    /// Ends the gesture: its preview, if the text in force differs from the one it began on, is the commit.
    pub(super) fn finish_drag(&mut self) {
        if let Some(d) = self.drag.take()
            && d.base != self.text
        {
            self.commit.record(&d.base, &self.text);
        }
    }
}
