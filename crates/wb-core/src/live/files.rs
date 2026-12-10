//! Files given to a single Program's `.file` Control (bench/HOST.md `[host.file-control]`): the files of one pick or
//! drop are taken or refused together; each taken one is an input of its own, and the form names the last or says why
//! none was taken.

use super::{Inner, Reply};
use crate::files::{GivenFile, refused};
use wb_ui::controls::Field;

impl Inner<'_> {
    /// Plays `files` into the `.file` Control `control`; the second value is why nothing was played, or why the run
    /// stopped on one.
    pub(super) fn give_files(&mut self, control: &str, files: Vec<GivenFile>) -> (Reply, Option<String>) {
        let mut why = refused(&self.controls, control, &files);
        if why.is_none() {
            let mut last = None;
            for file in files {
                let name = file.name.clone();
                match self.give_file(control, file) {
                    Ok(()) => last = Some(name),
                    Err(e) => {
                        why = Some(e);
                        break;
                    }
                }
            }
            if let Some(name) = last {
                self.shown.insert((control.to_owned(), None), Field::Str(name));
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

    fn give_file(&mut self, control: &str, file: GivenFile) -> Result<(), String> {
        let value = file.record();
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
        Ok(())
    }
}
