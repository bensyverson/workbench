//! A person's files in the run worker (bench/HOST.md `[host.file-control]`, `[host.gestures]`): the page stages the
//! files of one pick or drop and then gives them to the Control the element named; `wb run`'s `pick` and `drop` give
//! them directly. A refusal is noted beside the Control in the form; one on an element of a view is also said over the
//! page, since the form may not be on it.

use super::SessionRun;
use super::frames::patches_frame;
use crate::files::GivenFile;
use wb_abi::{Frame, Patch, Request};

impl SessionRun {
    /// A workbench's half of [`give_files`](Self::give_files): the patches, why nothing was played, and whether the
    /// element was the form's.
    fn bench_files(&mut self, node: u32, control: &str, files: Vec<GivenFile>) -> (Vec<Patch>, Option<String>, bool) {
        let mut patches = std::mem::take(&mut self.pending);
        let Some(bench) = self.bench.as_mut() else {
            return (patches, Some("there is no run".to_owned()), false);
        };
        let in_form = bench.in_form(node);
        let (more, why) = bench.give_files(node, control, files);
        patches.extend(more);
        self.bench_commit();
        (patches, why, in_form)
    }

    /// Holds one file of a pick or drop until [`files_frame`](Self::files_frame) gives them.
    pub fn add_file(&mut self, name: &str, media: &str, bytes: Vec<u8>) {
        self.staged.push(GivenFile {
            name: name.to_owned(),
            media: media.to_owned(),
            bytes,
        });
    }

    /// Gives the staged files to `control`, as the element at `node` named it; `None` when there is no run.
    pub fn files_frame(&mut self, node: u32, control: &str) -> Option<Frame> {
        let files = std::mem::take(&mut self.staged);
        if files.is_empty() || (self.live().is_none() && self.bench().is_none()) {
            return None;
        }
        Some(self.give_files(node, control, files).0)
    }

    /// Plays `files` into `control`: the frame that shows what came of it, and why they were not played (or why the run
    /// stopped on one). `node` is the element picked or dropped on (0 for none).
    pub fn give_files(&mut self, node: u32, control: &str, files: Vec<GivenFile>) -> (Frame, Option<String>) {
        self.sync_wall();
        let (mut frame, why, in_form) = if self.bench().is_some() {
            let (patches, why, in_form) = self.bench_files(node, control, files);
            let mut frame = patches_frame(patches);
            frame.requests.extend(self.bench_request());
            frame.requests.extend(self.requests());
            (frame, why, in_form)
        } else {
            let in_form = self.live().is_some_and(|l| l.in_form(node));
            let mut why = None;
            let frame = self.live_frame(|l| {
                let (reply, w) = l.give_files(control, files);
                why = w;
                super::frames::reply_frame(reply)
            });
            match frame {
                Some(frame) => (frame, why, in_form),
                None => return (Frame::default(), Some("there is no run".to_owned())),
            }
        };
        if let Some(why) = &why
            && node != 0
            && !in_form
        {
            frame.requests.push(Request::Say { text: why.clone() });
        }
        (frame, why)
    }
}
