//! The page's two cores in one process, joined as `web/relay.js` and `web/boot.js` join them: what the editor core asks
//! goes to the run worker or is answered here, and what the run worker answers goes back to the editor core. Every branch
//! is about where a request goes, never about what it means; where the page asks the browser (a timer, a width, the
//! storage, the GPU, the sound device) the answer is the headless one, said in the branch.
//!
//! The run worker's frames are made as `crates/wb-wasm/src/live.rs` makes them (the requests a session answer carries:
//! `session_requests`); the two are kept the same by the tests of each, not by sharing code, because wb-wasm sits above
//! wb-core.

use super::mirror::Mirror;
use crate::Session;
use crate::live::Reply;
use crate::session_run::SessionRun;
use crate::texts::Open;
use std::collections::VecDeque;
use wb_abi::schema::{event, save_outcome, store_status};
use wb_abi::{Event, Frame, LogTail, MeasureAnswer, MeasureJob, Patch, Request, RunJob, RunSlots};
use wb_panel::Measure;

/// The most frames one call may lead to before the host stops following them: a loop between the cores (a timer that
/// asks again at once, a `MORE` that never ends) is a bug, and a run that never settles must still answer.
const MOST_FRAMES: usize = 100_000;

/// The most timers the editor core may ask in a row while settling: its own debounce asks one, an answer may ask another.
const MOST_TIMERS: usize = 64;

/// What the editor core (`Core`) or the run worker (`Run`) answered, waiting to be carried.
enum Carry {
    Core(Frame),
    Run(Frame),
}

pub(crate) struct Host {
    pub(crate) editor: Session,
    pub(crate) run: SessionRun,
    pub(crate) mirror: Mirror,
    queue: VecDeque<Carry>,
    /// The editor core's clock, in ms. It moves only by the timers the core asks (its debounce): an edit settles at once
    /// and the run's T does not move while it does (the wb run design, section 4).
    editor_ms: f64,
    /// The timer the editor core asked for last (`clearTimeout` then `setTimeout` in boot.js: the latest wins).
    timer: Option<u32>,
    /// Whether the run worker asked for display frames (`FRAMES`), and whether it was told that it gets them (the
    /// session's own `FRAMES_ON` in wb-wasm).
    pub(crate) frames_on: bool,
    frames_told: bool,
    /// The audio format the run worker was last told of, and the one it plays.
    audio_told: (u32, u32, u32),
    pub(crate) audio_format: Option<(u32, u32, u32)>,
    /// The blocks the clock pulled, folded into the numbers `audio` reads (the samples are not kept).
    pub(crate) meter: super::audio::Meter,
    /// The run worker's key table (`KEYS`), as the page keeps it to route a key.
    pub(crate) run_keys: Vec<u8>,
    /// Whether the views wait for a first gesture (`LOCKED`).
    pub(crate) locked: bool,
    /// Work the run worker left (`MORE`): carried out before the clock moves on.
    more: bool,
    /// Said once each: what the page set aside (a GPU surface is not drawn headless).
    pub(crate) notes: Vec<String>,
    gpu_noted: bool,
    /// The clock: display frames since the page opened (1/60 s each), the one the run worker was last given, and the
    /// audio owed to the device, in samples times 60.
    pub(crate) frame: u64,
    pub(crate) framed: Option<u64>,
    pub(crate) audio_owed: u64,
    /// The clock's total of virtual seconds (not rounded to frames), so many small waits add up.
    pub(crate) time: f64,
    /// How many frames were carried, to stop a loop.
    carried: usize,
    /// The workbench's book, for `book` and `play`.
    pub(crate) book: wb_book::Book,
    /// The pointers held on views (`gestures.rs`).
    pub(crate) gestures: super::gestures::State,
    /// What each `expect` subject read last (`expect.rs`), for `changed=`.
    pub(crate) readings: super::expect::Readings,
}

impl Host {
    /// Opens `open` as the page's `open()` does (`init`, then `loadTexts`), and settles it: the run is asked for, taken
    /// and shown before this returns.
    pub(crate) fn open(open: Open) -> Host {
        let mut h = Host {
            editor: Session::new().with_remote_runs(),
            run: SessionRun::new(),
            mirror: Mirror::default(),
            queue: VecDeque::new(),
            editor_ms: 0.0,
            timer: None,
            frames_on: false,
            frames_told: false,
            audio_told: (0, 0, 0),
            audio_format: None,
            meter: super::audio::Meter::default(),
            run_keys: Vec::new(),
            locked: false,
            more: false,
            notes: Vec::new(),
            gpu_noted: false,
            frame: 0,
            framed: None,
            audio_owed: 0,
            time: 0.0,
            carried: 0,
            book: wb_book::Book::default(),
            gestures: Default::default(),
            readings: Default::default(),
        };
        let f = h.editor.init();
        h.queue.push_back(Carry::Core(f));
        let f = h.editor.load_texts(open, 0.0);
        h.queue.push_back(Carry::Core(f));
        h.settle();
        h
    }

    /// Carries every frame waiting, then the editor core's timers at once (an edit settles at once), then the run worker's
    /// left work, until nothing is left.
    pub(crate) fn settle(&mut self) {
        self.carried = 0;
        let mut timers = 0;
        loop {
            while let Some(c) = self.queue.pop_front() {
                self.carried += 1;
                if self.carried > MOST_FRAMES {
                    self.queue.clear();
                    self.notes
                        .push("the page's cores kept answering each other; stopped following".into());
                    return;
                }
                match c {
                    Carry::Core(f) => self.carry_core(f),
                    Carry::Run(f) => self.carry_run_frame(f),
                }
            }
            if self.more {
                self.more = false;
                let f = self.continue_frame();
                self.queue.push_back(Carry::Run(f));
                continue;
            }
            if let Some(ms) = self.timer.take()
                && timers < MOST_TIMERS
            {
                timers += 1;
                self.editor_ms += f64::from(ms);
                if let Some(f) = self.editor.tick(self.editor_ms) {
                    self.queue.push_back(Carry::Core(f));
                }
                continue;
            }
            self.timer = None;
            return;
        }
    }

    /// A frame from the editor core: its patches drawn, its requests carried (`relayFromCore`, then boot.js's `handle`).
    fn carry_core(&mut self, f: Frame) {
        self.mirror.apply(&f.patches);
        let mut job = None;
        for r in f.requests {
            match r {
                // boot.js: the latest timer replaces the one before
                Request::Timer { ms } => self.timer = Some(ms),
                // the run worker takes the job; the last one of a frame is the one in force
                Request::Run { bytes, .. } => job = Some(bytes),
                // a headless page has no storage: every key is missing, as a fresh browser's is
                Request::StorageGet { tag, .. } => {
                    if let Some(f) = self.editor.stored(tag, store_status::MISSING, &[], self.editor_ms) {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                // a save the headless page cannot make (`wb bundle`'s download): refused, so the core is not left waiting
                Request::Download { tag, .. } => {
                    if let Some(f) = self
                        .editor
                        .saved(tag, save_outcome::REFUSED, "headless", self.editor_ms)
                    {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                // the core's key table (Undo, Redo), the storage it writes, the console lines (`diagnostics` reads the
                // list itself), the wasm for a bundle and the agent's model calls: nothing for a headless page to do
                Request::Keys { .. }
                | Request::StorageSet { .. }
                | Request::Console { .. }
                | Request::NeedWasm
                | Request::Sample { .. }
                | Request::SampleAbort { .. } => {}
                // the run worker's own kinds never come from the editor core
                _ => {}
            }
        }
        if let Some(bytes) = job {
            self.start_run(&bytes);
        }
    }

    /// boot.js's `startRun`: the run worker takes the job, the editor core the report, and a report that painted gets its
    /// views drawn (`liveshow`).
    fn start_run(&mut self, bytes: &[u8]) {
        let Ok(job) = RunJob::decode(bytes) else {
            return;
        };
        let report = self.run.take(&job, None).report;
        self.report(&report.encode());
    }

    /// A report for the editor core (the job's answer, or `REPORT` after a recovery): shown, then the views drawn.
    fn report(&mut self, bytes: &[u8]) {
        match self.editor.apply_report(bytes) {
            Ok(Some(f)) => {
                self.queue.push_back(Carry::Core(f));
                let f = self.show_frame();
                self.queue.push_back(Carry::Run(f));
            }
            Ok(None) => {}
            Err(_) => {
                if let Some(f) = self.editor.run_unreadable() {
                    self.queue.push_back(Carry::Core(f));
                }
            }
        }
    }

    /// A frame from the run worker: its patches drawn, its requests carried (`relayFromRun`, then boot.js's `applyLive`),
    /// its commits handed to the editor core as one step.
    fn carry_run_frame(&mut self, f: Frame) {
        self.mirror.apply(&f.patches);
        let now = self.editor_ms;
        for r in f.requests {
            match r {
                Request::Mark { file, start, end, hash } => {
                    if let Some(f) = self.editor.mark(&file, start, end, hash, now) {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                Request::Step { step, moves } => {
                    if let Some(f) = self.editor.at_step(step, moves, now) {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                Request::Log { bytes } => {
                    if let Ok(tail) = LogTail::decode(&bytes) {
                        self.editor.log_tail(tail);
                    }
                }
                Request::Slots { bytes } => {
                    if let Ok(slots) = RunSlots::decode(&bytes) {
                        let f = self.editor.apply_run_slots(&slots, now);
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                Request::Report { bytes } => self.report(&bytes),
                Request::Open { label, pkg, path } => {
                    if let Some(f) = self.editor.open_file(&label, pkg as usize, &path, now) {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
                Request::Keys { bytes } => self.run_keys = bytes,
                Request::GpuProgram { .. } | Request::GpuDraw { .. } | Request::GpuRead { .. } => {
                    if !std::mem::replace(&mut self.gpu_noted, true) {
                        self.notes
                            .push("a GPU surface is not drawn headless; its view's other nodes are".into());
                    }
                }
                Request::AudioFormat { rate, channels, block } => {
                    self.audio_format = (rate > 0 && block > 0).then_some((rate, channels, block));
                }
                // the blocks a pull made are taken where the clock pulls them; none come unasked
                Request::AudioBlocks { .. } => {}
                // an action's file: the headless page saves nothing itself, so the save is refused and the run told
                Request::Download { tag, .. } => {
                    if self.run.saved(tag, save_outcome::REFUSED, "headless") {
                        let mut f = Frame {
                            patches: self.run.pane_patches(),
                            ..Frame::default()
                        };
                        f.requests.extend(self.session_requests());
                        self.queue.push_back(Carry::Run(f));
                    }
                }
                Request::Frames { on } => self.frames_on = on,
                Request::Locked { on } => {
                    self.locked = on;
                    if on {
                        self.first_gesture();
                    }
                }
                Request::Measure { bytes, .. } => self.measure(&bytes),
                Request::More => self.more = true,
                // the page listens to the devices a Control takes; a headless page has none
                Request::Devices { .. } => {}
                _ => {}
            }
        }
        if !f.commits.is_empty()
            && let Some(f) = self.editor.commit(&f.commits, f.commit_moves, now)
        {
            self.queue.push_back(Carry::Core(f));
        }
    }

    /// The page's first gesture, which a headless page has had when it opens: a script is the person, present from the
    /// start. It unlocks a Control that takes a key and starts the sound (boot.js forwards it as `GESTURE`).
    fn first_gesture(&mut self) {
        let ev = Event {
            node: 0,
            target: 0,
            kind: event::GESTURE,
            mods: 0,
            pointer: 0,
            x: 0.0,
            y: 0.0,
            box_w: 0.0,
            box_h: 0.0,
            value: String::new(),
            under: Vec::new(),
        };
        let f = self.live_event(&ev);
        self.queue.push_back(Carry::Run(f));
    }

    /// The page's text widths, headless: the monospace bound wb-panel's CLI uses, which is never narrower than the page's.
    fn measure(&mut self, bytes: &[u8]) {
        let Ok(job) = MeasureJob::decode(bytes) else {
            return;
        };
        let widths = job
            .asks
            .iter()
            .map(|a| wb_panel::Monospace.width(&a.text) as f32)
            .collect();
        let answer = MeasureAnswer { job: job.job, widths }.encode();
        // a workbench's panels ask for their own widths; a single Program's views ask through the live views
        let patches = match self.run.bench_measured(&answer) {
            Some(r) => r.unwrap_or_default(),
            None => self
                .run
                .live_mut()
                .and_then(|l| l.measured(&answer).ok())
                .unwrap_or_default(),
        };
        let mut f = Frame {
            patches,
            ..Frame::default()
        };
        f.requests.extend(self.run.bench_request());
        let f = self.finish_live(f);
        self.queue.push_back(Carry::Run(f));
    }

    /// What every answer of the run worker carries (wb-wasm's `session_requests`): the log's tail, a waiting report,
    /// `MORE`, the step, `FRAMES` when its want changed, the routing, the slots and the audio format when it changed.
    pub(crate) fn session_requests(&mut self) -> Vec<Request> {
        let s = &mut self.run;
        let mut out = Vec::new();
        if let Some(tail) = s.take_log_tail() {
            out.push(Request::Log { bytes: tail.encode() });
        }
        if let Some(report) = s.take_report() {
            out.push(Request::Report { bytes: report.encode() });
        }
        if s.has_more() {
            out.push(Request::More);
        }
        if let Some((step, moves)) = s.take_step() {
            out.push(Request::Step { step, moves });
        }
        let on = s.wants_frames();
        if std::mem::replace(&mut self.frames_told, on) != on {
            out.push(Request::Frames { on });
        }
        out.extend(s.take_routing());
        out.extend(s.take_slots());
        let format = s.audio_format().map_or((0, 0, 0), |f| (f.rate, f.channels, f.block));
        if std::mem::replace(&mut self.audio_told, format) != format {
            out.push(Request::AudioFormat {
                rate: format.0,
                channels: format.1,
                block: format.2,
            });
        }
        out
    }

    /// wb-wasm's `say` without its call: the patches an edit taken in place drew first, the live views' measure and GPU
    /// requests, the panes and the session's requests, added to `f`.
    fn finish_live(&mut self, mut f: Frame) -> Frame {
        let pending = self.run.take_pending();
        f.patches.splice(0..0, pending);
        if let Some(l) = self.run.live_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        f.patches.extend(self.run.pane_patches());
        f.requests.extend(self.session_requests());
        f
    }

    /// `live_show(0)`: a new run's views drawn afresh, a kept run's patched.
    fn show_frame(&mut self) -> Frame {
        let mut f = Frame {
            patches: self.run.show(0),
            ..Frame::default()
        };
        if let Some(l) = self.run.live_mut() {
            f.requests.extend(l.devices());
            f.requests.extend(l.take_gpu());
        }
        if self.run.live().is_some() || self.run.bench().is_some() {
            f.patches.extend(self.run.pane_patches());
        } else {
            f.patches.extend(self.run.debug_patches());
        }
        f.requests.extend(self.session_requests());
        f
    }

    /// `live_continue`: the next slice of the work a call left.
    fn continue_frame(&mut self) -> Frame {
        let mut f = Frame {
            patches: self.run.continue_work(),
            ..Frame::default()
        };
        self.attach_commits(&mut f);
        f.patches.extend(self.run.pane_patches());
        f.requests.extend(self.session_requests());
        f
    }

    /// An action's or a workbench release's edits, as the frame's commits for the editor core.
    fn attach_commits(&mut self, f: &mut Frame) {
        let commits = self.run.take_action_commits();
        if !commits.is_empty() {
            f.commits = commits;
            f.commit_moves = self.run.moves();
        }
    }

    /// `live_frame(wall_ms)`: a display frame, carried.
    pub(crate) fn display_frame(&mut self, wall_ms: f64) {
        let reply = self.run.frame(wall_ms);
        let mut f = reply_frame(reply);
        if !f.commits.is_empty() {
            f.commit_moves = self.run.moves();
        }
        f.patches.extend(self.run.pane_patches());
        if let Some(l) = self.run.live_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        f.requests.extend(self.run.bench_request());
        f.requests.extend(self.session_requests());
        self.queue.push_back(Carry::Run(f));
        self.settle();
    }

    /// `live_audio_pull(blocks)`: the device's pull, its blocks kept for the audio leaf.
    pub(crate) fn pull_audio(&mut self, blocks: usize) -> usize {
        let made = self.run.pull_audio(blocks);
        let n = made.len();
        for b in &made {
            self.meter.push(b);
        }
        let f = Frame {
            requests: self.session_requests(),
            ..Frame::default()
        };
        self.queue.push_back(Carry::Run(f));
        n
    }

    /// `live_event(bytes)`: an event on a node the run worker made (or none, as `GESTURE`), routed as wb-wasm routes it: the
    /// Timeline and package panes first, then a workbench's panes, else the single Program's views.
    pub(crate) fn live_event(&mut self, ev: &Event) -> Frame {
        if let Some(patches) = self.run.pane_event(ev) {
            let mut f = Frame {
                patches,
                ..Frame::default()
            };
            self.attach_commits(&mut f);
            f.requests.extend(self.session_requests());
            return f;
        }
        if let Some(patches) = self.run.bench_event(ev) {
            let mut f = Frame {
                patches,
                ..Frame::default()
            };
            self.attach_commits(&mut f);
            f.requests.extend(self.run.bench_request());
            f.requests.extend(self.session_requests());
            return f;
        }
        let moves = self.run.moves();
        let Some(live) = self.run.live_mut() else {
            return Frame::default();
        };
        let mut f = reply_frame(live.event(ev));
        if !f.commits.is_empty() {
            f.commit_moves = moves;
        }
        self.finish_live(f)
    }

    /// A frame the editor core made (a call the caller made on it), carried and settled.
    fn carry_editor(&mut self, f: Frame) {
        self.queue.push_back(Carry::Core(f));
        self.settle();
    }

    /// An event on a node of the editor core's own chrome (a tab, the function picker), as the page forwards it.
    pub(crate) fn editor_event(&mut self, node: u32, kind: u32, value: u32) {
        let f = self.editor.event(node, kind, value, self.editor_ms);
        self.carry_editor(f);
    }

    /// Edits the editor core's text as a commit does (a Control's release, a Grip's): one undo step, then settled, so the
    /// run takes the new text in place at its T.
    pub(crate) fn commit_edit(&mut self, commits: &[wb_abi::Commit]) {
        if let Some(f) = self.editor.commit(commits, self.run.moves(), self.editor_ms) {
            self.carry_editor(f);
        }
    }

    /// The page's recovery of a lost run worker, which replays the editor core's copy of the log (the run's, or one a caller
    /// put there with `Session::log_tail`) on a fresh run.
    pub(crate) fn recover(&mut self) {
        if let Some(f) = self.editor.run_lost(self.editor_ms) {
            self.carry_editor(f);
        }
    }

    /// The editor core's text becomes `text`, as the box hands over a whole text: one edit, settled.
    pub(crate) fn set_editor_text(&mut self, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        let f = self.editor.replace_text(&units, units.len(), self.editor_ms);
        self.carry_editor(f);
    }

    /// The editor core shows text `i` (the Editor's picker).
    pub(crate) fn show_text(&mut self, i: usize) {
        if let Some(f) = self.editor.show_text(i, self.editor_ms) {
            self.carry_editor(f);
        }
    }

    /// A frame the caller made on the run worker (a later leaf's call), carried and settled.
    pub(crate) fn carry_run(&mut self, f: Frame) {
        self.queue.push_back(Carry::Run(f));
        self.settle();
    }

    /// The Timeline pane's patches and the session's requests, after a call that moved the run (pause, resume, seek).
    pub(crate) fn pane_frame(&mut self, mut patches: Vec<Patch>) {
        patches.extend(self.run.pane_patches());
        let mut f = Frame {
            patches,
            ..Frame::default()
        };
        f.requests.extend(self.session_requests());
        self.carry_run(f);
    }

    /// Seconds of display time since the page opened.
    pub(crate) fn clock_seconds(&self) -> f64 {
        self.frame as f64 / super::clock::FPS as f64
    }
}

fn reply_frame(r: Reply) -> Frame {
    Frame {
        patches: r.patches,
        commits: r.commit.into_iter().collect(),
        ..Frame::default()
    }
}
