//! The run worker's answers as frames (leaf poT0Vw): what the page's run worker (`crates/wb-wasm/src/live.rs`) and the
//! headless page (`crate::headless`) both send back for each call, made here once so the two cannot drift. Each method
//! is one of wb-wasm's exports without its encoding: the patches the call drew, the commits it made, and the requests every
//! answer carries (`requests`).

use super::SessionRun;
use crate::live::{AudioBlock, Live, Reply};
use wb_abi::{Event, Frame, GpuAnswer, MeasureDecodeError, Patch, Request, Seen};

/// What the page was last told, so a request goes out only when it changes.
#[derive(Default)]
pub(super) struct Told {
    /// Whether the page was last told to send display frames.
    frames: bool,
    /// The audio format the page was last told (rate, channels, block; all 0 for none).
    audio: (u32, u32, u32),
}

/// The most blocks one pull makes: a page that asks for more is held to a bounded call.
pub const MOST_BLOCKS_A_PULL: usize = 64;

/// A frame of `patches` alone.
pub(super) fn patches_frame(patches: Vec<Patch>) -> Frame {
    Frame {
        patches,
        ..Frame::default()
    }
}

/// A live views' reply as a frame: its patches and its commit.
pub(super) fn reply_frame(r: Reply) -> Frame {
    Frame {
        patches: r.patches,
        commits: r.commit.into_iter().collect(),
        ..Frame::default()
    }
}

impl SessionRun {
    /// `kept_loaded`, and the frame that answers it (`live_kept`).
    pub fn kept_frame_after(&mut self, documents_json: Option<&[u8]>) -> Frame {
        self.kept_loaded(documents_json);
        let mut f = patches_frame(self.pane_patches());
        self.close_frame(&mut f);
        f
    }

    /// `kept_saved`, and the frame that carries what it released.
    pub fn kept_saved_frame(&mut self, seq: u32, outcome: Result<(), &str>) -> Frame {
        self.kept_saved(seq, outcome);
        self.effects_frame()
    }

    /// What the run has to keep, what its steps asked and its slots, taken at once (`headless`'s end of a command, which
    /// may have stepped the run through no frame).
    pub fn kept_frame(&mut self) -> Frame {
        self.collect_kept(true);
        self.collect_effects();
        let mut requests = self.keeper.take_requests();
        requests.append(&mut self.effects.out);
        requests.extend(self.take_slots());
        if self.has_answers() {
            requests.push(Request::More);
        }
        Frame {
            requests,
            ..Frame::default()
        }
    }

    /// What the session asks of the page with every answer: the tail of its log for the editor core to keep (`LOG`), a
    /// report that waited, `MORE` while a recovery has entries left to replay, the step, `FRAMES` when its want of display
    /// frames changed since the page was last told, the routing, the slots, and the audio format when it changed.
    pub fn requests(&mut self) -> Vec<Request> {
        self.collect_kept(false);
        self.collect_effects();
        let mut out = self.keeper.take_requests();
        // the tail goes first: what it says to forget is what was handed over before this frame's
        if let Some(tail) = self.take_log_tail() {
            out.push(Request::Log { bytes: tail.encode() });
        }
        out.append(&mut self.effects.out);
        if let Some(report) = self.take_report() {
            out.push(Request::Report { bytes: report.encode() });
        }
        if self.has_more() {
            out.push(Request::More);
        }
        if let Some((step, moves)) = self.take_step() {
            out.push(Request::Step { step, moves });
        }
        let on = self.wants_frames();
        if std::mem::replace(&mut self.told.frames, on) != on {
            out.push(Request::Frames { on });
        }
        out.extend(self.take_routing());
        out.extend(self.take_slots());
        // what the run plays, told when it changes (a new run, a rebuild that changes the rate or the channels, no sound)
        let format = self.audio_format().map_or((0, 0, 0), |f| (f.rate, f.channels, f.block));
        if std::mem::replace(&mut self.told.audio, format) != format {
            out.push(Request::AudioFormat {
                rate: format.0,
                channels: format.1,
                block: format.2,
            });
        }
        out
    }

    /// An action's finished edits, or a workbench's releases, as the frame's commits for the editor core (one undo step),
    /// with the timeline moves they were made after.
    fn attach_commits(&mut self, f: &mut Frame) {
        let commits = self.take_action_commits();
        if !commits.is_empty() {
            f.commits = commits;
            f.commit_moves = self.moves();
        }
    }

    /// Runs `f` on the live views and finishes its frame: what an edit taken in place drew goes first, then the live views'
    /// measure request (one a frame) and the requests that draw the GPU surfaces it made (after its patches, which made the
    /// canvases), the panes and the session's requests. `None` when there are no live views.
    pub fn live_frame(&mut self, f: impl FnOnce(&mut Live) -> Frame) -> Option<Frame> {
        // what an edit taken in place drew goes first: the view's later patches are made on it
        let pending = self.take_pending();
        let moves = self.moves();
        let live = self.live_mut()?;
        let mut frame = f(live);
        if !frame.commits.is_empty() {
            frame.commit_moves = moves;
        }
        frame.patches.splice(0..0, pending);
        frame.requests.extend(live.take_request());
        frame.requests.extend(live.take_gpu());
        frame.patches.extend(self.pane_patches());
        self.close_frame(&mut frame);
        Some(frame)
    }

    /// After a report (`live_show`): a new run's views, each drawn in its pane's host (`index` first; the page passes 0);
    /// a kept run's patched where the edit changed them.
    pub fn show_frame(&mut self, index: usize) -> Frame {
        let mut f = patches_frame(self.show(index));
        // a seek replaying is not this call's to finish: it only takes the views' requests
        if let Some(l) = self.live.as_mut() {
            f.requests.extend(l.devices());
            f.requests.extend(l.take_gpu());
        }
        // a run that is gone leaves the editor core's panes alone: nothing to draw, nothing to clear; a workbench file's
        // run has panes too (the parts' Actions), and no display frame to draw them when it sets `.clock(.none)`
        if self.live().is_some() || self.bench().is_some() || self.host_held() {
            f.patches.extend(self.pane_patches());
        } else {
            // the Debugger steps a function of a file that holds no run too
            f.patches.extend(self.debug_patches());
        }
        self.close_frame(&mut f);
        f
    }

    /// The next slice of a recovery's replay, and the patches that draw where it got to (`live_continue`).
    pub fn continue_frame(&mut self) -> Frame {
        let mut f = patches_frame(self.continue_work());
        self.attach_commits(&mut f);
        f.patches.extend(self.pane_patches());
        self.close_frame(&mut f);
        f
    }

    /// A display frame at the page's clock `wall_ms` (`live_frame`): a clocked run advances, a drag's preview is flushed.
    pub fn display_frame(&mut self, wall_ms: f64) -> Frame {
        self.sync_wall_for_frame();
        let since = self
            .last_wall
            .map_or(super::book::TAP_SECONDS, |w| ((wall_ms - w) / 1000.0).max(0.0));
        let reply = self.frame(wall_ms);
        let mut f = reply_frame(reply);
        // what a played control left for later (a button's release, a trigger's end) goes when its time has come
        if !self.book_pending.is_empty() {
            let due = self.release_due(since);
            f.patches.extend(due.patches);
            f.requests.extend(due.requests);
            if !due.commits.is_empty() {
                f.commits.extend(due.commits);
            }
        }
        if !f.commits.is_empty() {
            f.commit_moves = self.moves();
        }
        f.patches.extend(self.pane_patches());
        // the views' requests only: the frame's one seek slice was `frame` above, and the rest replays as slices
        if let Some(l) = self.live.as_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        // a workbench's panels solved again by a preview ask for the widths they lack
        f.requests.extend(self.bench_request());
        self.close_frame(&mut f);
        f
    }

    /// An event on a node a workbench's pane made, with what the page sees of the view when it is a pointer-up; `None`
    /// when the session holds no workbench.
    fn bench_event_frame(&mut self, ev: &Event, seen: Option<&Seen>) -> Option<Frame> {
        let patches = match seen {
            Some(seen) => self.bench_event_seen(ev, seen)?,
            None => self.bench_event(ev)?,
        };
        let mut f = patches_frame(patches);
        // a Grip's release is the editor core's edit, as the single Program's is
        self.attach_commits(&mut f);
        // a panel's size or a preview asks the page to measure what it has not
        f.requests.extend(self.bench_request());
        self.close_frame(&mut f);
        Some(f)
    }

    /// An event on a node the run worker made (`live_event`): the Timeline and package panes take it first, then a
    /// workbench's panes, else the single Program's views. `None` when nothing took it.
    pub fn event_frame(&mut self, ev: &Event) -> Option<Frame> {
        self.sync_wall();
        // before a scrub or a new run, what the run stepped to is asked for
        self.collect_kept(true);
        self.collect_effects();
        if let Some(patches) = self.pane_event(ev) {
            let mut f = patches_frame(patches);
            self.attach_commits(&mut f);
            self.close_frame(&mut f);
            return Some(f);
        }
        if let Some(f) = self.bench_event_frame(ev, None) {
            return Some(f);
        }
        self.live_frame(|l| reply_frame(l.event(ev)))
    }

    /// A pointer-up and what the page sees of the view (`live_event_seen`): a release outside what is seen cancels. With
    /// no `seen` the event is taken alone. `None` when nothing took it.
    pub fn event_seen_frame(&mut self, ev: &Event, seen: Option<&Seen>) -> Option<Frame> {
        self.sync_wall();
        if let Some(f) = self.bench_event_frame(ev, seen) {
            return Some(f);
        }
        self.live_frame(|l| {
            reply_frame(match seen {
                Some(s) => l.event_seen(ev, s),
                None => l.event(ev),
            })
        })
    }

    /// The page's answer to a measure request (the encoded `wb_abi::MeasureAnswer`): a workbench's panels take it, else
    /// the single Program's live views. `Ok(None)` when there is no one to take it; an error when the bytes are not an
    /// answer.
    pub fn measured_frame(&mut self, answer: &[u8]) -> Result<Option<Frame>, MeasureDecodeError> {
        // the panels of a workbench's panes ask for their own widths
        if let Some(patches) = self.bench_measured(answer) {
            let mut f = patches_frame(patches?);
            f.requests.extend(self.bench_request());
            self.close_frame(&mut f);
            return Ok(Some(f));
        }
        let mut refused = None;
        let frame = self.live_frame(|l| match l.measured(answer) {
            Ok(patches) => patches_frame(patches),
            Err(e) => {
                refused = Some(e);
                Frame::default()
            }
        });
        match refused {
            Some(e) => Err(e),
            None => Ok(frame),
        }
    }

    /// The page's answer to a save the run worker asked for (an action's file); `None` when the tag is not its own.
    pub fn saved_frame(&mut self, tag: u32, outcome: u32, code: &str) -> Option<Frame> {
        if !self.saved(tag, outcome, code) {
            return None;
        }
        Some(self.effects_frame())
    }

    /// The page's answer to a picture a step asked for (`schema::picture_outcome`); `None` when the tag is not its own.
    pub fn pictured_frame(&mut self, tag: u32, outcome: u32, width: u32, height: u32, data: &[u8]) -> Option<Frame> {
        if !self.effect_pictured(tag, outcome, width, height, data) {
            return None;
        }
        Some(self.effects_frame())
    }

    /// The device asks for `blocks` blocks (at most [`MOST_BLOCKS_A_PULL`]): the run makes the next ones on its grid,
    /// which go back as one `AudioBlocks` request and are answered beside the frame. `None` when there is no run.
    pub fn audio_pull_frame(&mut self, blocks: usize) -> Option<(Frame, Vec<AudioBlock>)> {
        if self.live().is_none() && self.bench().is_none() {
            return None;
        }
        self.sync_wall_for_frame();
        let made = self.pull_audio(blocks.min(MOST_BLOCKS_A_PULL));
        let mut f = Frame::default();
        if let Some(first) = made.first() {
            f.requests.push(Request::AudioBlocks {
                channels: first.channels.len() as u32,
                block: first.channels.first().map_or(0, Vec::len) as u32,
                samples: made.iter().flat_map(|b| b.channels.iter().flatten().copied()).collect(),
            });
        }
        self.close_frame(&mut f);
        Some((f, made))
    }

    /// The page's count of underruns so far (`[audio.underrun]`), which the status line says. `None` when there is no run.
    pub fn underruns_frame(&mut self, total: u64) -> Option<Frame> {
        if self.live().is_none() && self.bench().is_none() {
            return None;
        }
        self.set_audio_underruns(total);
        let mut f = patches_frame(self.pane_patches());
        self.close_frame(&mut f);
        Some(f)
    }

    /// Gives the live views the page's answer to a GPU request: a program that did not build becomes a finding, which goes
    /// to the editor core's findings list as a `SLOTS` request.
    pub fn gpu_answered_frame(&mut self, answer: &GpuAnswer) -> Frame {
        // the page's answer is booked, not a call that replays: a seek still owed stays owed
        if let Some(live) = self.live.as_mut() {
            live.gpu_answered(answer);
        }
        let mut f = Frame::default();
        self.close_frame(&mut f);
        f
    }

    /// Ends the frame of a call: what every answer asks of the page, then the dialog, which what was just asked for
    /// may have put up.
    pub(super) fn close_frame(&mut self, f: &mut Frame) {
        f.requests.extend(self.requests());
        f.patches.extend(self.held_patches());
    }
}
