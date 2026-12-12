//! Files given to a single Program's `.file` Control (bench/HOST.md `[host.file-control]`): the files of one pick or
//! drop are taken or refused together; each taken one is an input of its own, and the form names the last or says why
//! none was taken.

use super::{Inner, Reply};
use crate::files::{GivenFile, Picked, refused};
use wb_run::StateFate;
use wb_ui::controls::Field;

impl Inner<'_> {
    /// Plays `files` into the `.file` Control `control`; the second value is why nothing was played, or why the run
    /// stopped on one.
    pub(super) fn give_files(&mut self, control: &str, files: Vec<GivenFile>) -> (Reply, Option<String>) {
        let held = wb_run::blobs::recorded_bytes(&self.run.log().inputs);
        let mut why = refused(&self.controls, control, &files, held);
        if why.is_none() {
            let mut last = None;
            for file in files {
                match self.give_file(control, file) {
                    Ok(picked) => last = Some(picked),
                    Err(e) => {
                        why = Some(e);
                        break;
                    }
                }
            }
            if let Some(picked) = last {
                self.shown
                    .insert((control.to_owned(), None), Field::Str(picked.name.clone()));
                self.picked.insert(control.to_owned(), picked);
            }
        }
        match &why {
            Some(w) => self.file_notes.insert(control.to_owned(), w.clone()),
            None => self.file_notes.remove(control),
        };
        let mut reply = Reply {
            patches: self.render_all(self.chosen),
            ..Reply::default()
        };
        reply.patches.extend(self.mark_held());
        (reply, why)
    }

    /// Stops naming a file the state no longer holds, after an edit that ran `init` (`[host.keep]`). A state kept
    /// whole leaves the names as they are.
    pub(super) fn forget_dropped_files(&mut self) {
        let events = self.run.build_events();
        let fresh = &events[self.built.min(events.len())..];
        let ran_init = fresh.iter().any(|e| e.state == Some(StateFate::Init));
        self.built = events.len();
        if !ran_init || self.picked.is_empty() {
            return;
        }
        let state = self.run.state_json();
        let shown = &mut self.shown;
        self.picked.retain(|control, picked| {
            let held = picked.held_by(&state);
            if !held {
                shown.remove(&(control.clone(), None));
            }
            held
        });
    }

    fn give_file(&mut self, control: &str, file: GivenFile) -> Result<Picked, String> {
        let value = file.record();
        let picked = Picked::of(&value);
        let input = self.stamped(control, value.clone());
        if let Some(e) = self.run.refusal(&input) {
            return Err(format!("{} {}", e.code, e.message));
        }
        let at = input.t;
        self.deliver_value(control, value);
        // a clock the device paces runs its own instants; any other is run to the one the file lands at, so what the
        // state holds is there when this returns
        if !matches!(self.run.clock(), wb_run::Clock::Audio { .. }) {
            while self.run.t() <= at {
                match self.run.step() {
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(e) => return Err(format!("{} {}", e.code, e.message)),
                }
            }
        }
        Ok(picked)
    }
}
