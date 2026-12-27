//! The page's two cores in one process, joined as `web/relay.js` and `web/boot.js` join them: what the editor core asks
//! goes to the run worker or is answered here, and what the run worker answers goes back to the editor core. Every branch
//! is about where a request goes, never about what it means; where the page asks the browser (a timer, a width, the
//! storage, the GPU, the sound device) the answer is the headless one, said in the branch.
//!
//! The run worker's frames are the session's own (`session_run/frames.rs`), the ones `crates/wb-wasm/src/live.rs`
//! encodes for the page, so the two cannot drift.

use super::mirror::Mirror;
use crate::Session;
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

/// Reads a file's bytes by the path a script wrote.
pub(crate) type FileReader = Box<dyn Fn(&str) -> Option<Vec<u8>>>;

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
    /// Whether the run worker asked for display frames (`FRAMES`).
    pub(crate) frames_on: bool,
    /// The audio format the run worker plays (`AUDIO_FORMAT`).
    pub(crate) audio_format: Option<(u32, u32, u32)>,
    /// The blocks the clock pulled, folded into the numbers `audio` reads (the samples are not kept).
    pub(crate) meter: super::meter::Meter,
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
    /// Where `pick` reads a file's bytes from (a path as the script wrote it); `None` has no files.
    pub(crate) files: Option<FileReader>,
    /// What `Decode` and `Encode` are done with (`wb run`'s own codecs); `None` refuses them `.notOffered`.
    pub(crate) codecs: Option<Box<dyn wb_host::PictureCodecs>>,
    /// `Save`'s answers and files (`effects.rs`).
    pub(crate) files_out: super::effects::Files,
    /// The response file's rows, when there is one.
    pub(crate) responses: Option<super::responses::Responses>,
    /// What `--live` performs; `None` calls nobody.
    pub(crate) live: Option<super::live::Live>,
    /// The requests handed to `live`'s transport, over the whole run.
    pub(crate) live_sent: u32,
    /// One has been refused for being past `live`'s most.
    pub(crate) past_most: bool,
    /// An act of the script failed: what it was to do about a request may be undone, so nothing is sent from there on.
    pub(crate) script_failed: bool,
    /// The command being run is ahead of the script (`Page::exec_ahead`).
    pub(crate) ahead: bool,
    /// The writes `--policy` allows; `None` allows what the responses answer.
    pub(crate) policy: Option<super::policy::Policy>,
    /// The fetches no row answered.
    pub(crate) unmatched: Vec<String>,
    /// Until the first command that reads or moves the run: the fetches the run's opening made wait, so a response
    /// file and a `respond` can answer them.
    pub(crate) opening: bool,
    /// The run's stops a command has already failed on (`exec.rs`).
    pub(crate) halts_said: Vec<wb_abi::RunDiag>,
    /// Whether the command just run is one that ran into a stop: `diagnostics` is not cascaded by it.
    pub(crate) halted: bool,
    /// The store of `persist` values as the run last asked it kept; `None` for a headless page given none.
    pub(crate) store: Option<wb_base::Value>,
    /// The `store` rows not yet in a command's block.
    pub(crate) kept_rows: Vec<super::Row>,
}

impl Host {
    /// Opens `open` as the page's `open()` does (`init`, then `loadTexts`), and settles it: the run is asked for, taken
    /// and shown before this returns.
    pub(crate) fn open(open: Open) -> Host {
        Host::open_with(open, &wb_host::Settings::default(), None, None, Default::default())
    }

    /// `open` with the headless host's simulator settings (`wb run --deny`).
    pub(crate) fn open_with(
        open: Open,
        settings: &wb_host::Settings,
        store: Option<wb_base::Value>,
        c: Option<&'static dyn bench_lir::session::Backend>,
        reads: crate::session_run::LiveReads,
    ) -> Host {
        // the book the page's texts carry is the one `book` and `play` read, until a caller gives another
        let book_files: Vec<(String, String)> = open
            .book
            .iter()
            .map(|d| (d.path.clone(), String::from_utf8_lossy(&d.bytes).into_owned()))
            .collect();
        let mut h = Host {
            editor: Session::new().with_remote_runs(),
            run: SessionRun::new()
                .with_c_engine(c)
                .with_live_reads(reads)
                .with_host(wb_host::Place::Headless, settings.denied().collect())
                .with_wall(crate::session_run::WallSource::Simulated {
                    epoch_at_zero_ms: settings.now_epoch_ms,
                    offset_minutes: settings.now_offset_minutes,
                }),
            mirror: Mirror::default(),
            queue: VecDeque::new(),
            editor_ms: 0.0,
            timer: None,
            frames_on: false,
            audio_format: None,
            meter: super::meter::Meter::default(),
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
            book: wb_book::Book::new(&book_files),
            gestures: Default::default(),
            readings: Default::default(),
            files: None,
            codecs: None,
            files_out: Default::default(),
            responses: None,
            policy: None,
            live: None,
            live_sent: 0,
            past_most: false,
            script_failed: false,
            ahead: false,
            unmatched: Vec::new(),
            opening: true,
            halts_said: Vec::new(),
            halted: false,
            store: store.clone(),
            kept_rows: Vec::new(),
        };
        if let Some(document) = store {
            h.run = std::mem::take(&mut h.run).with_store(document);
        }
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
        self.files_out.count = 0;
        self.files_out.fetches = 0;
        self.answer_held_fetches();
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
                // `live_continue`: the next slice of the work a call left
                let f = self.run.continue_frame();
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
                | Request::SampleAbort { .. }
                // headless reads its keys from the settings, by name and origin, and holds none that was typed
                | Request::ForgetKeys { .. } => {}
                // a book link's command for the run worker: done on what it drew, as the page's relay hands it over
                Request::Book { url } => {
                    let f = self.run.book_url_frame(&url);
                    self.queue.push_back(Carry::Run(f));
                }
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
                // `live_show(0)`: a new run's views drawn afresh, a kept run's patched
                let f = self.run.show_frame(0);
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
                // a book link the run worker could not do: the pane says why
                Request::BookRefused { message } => {
                    if let Some(f) = self.editor.book_refused_by_run(&message, now) {
                        self.queue.push_back(Carry::Core(f));
                    }
                }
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
                // a step's `Save` is answered here (`effects.rs`); an action's file (its tag is no step Save's) is
                // written by the same writer, kept for `expect saved=`, and its line answered beside its button
                Request::Download { tag, name, bytes, .. } => {
                    if self.save_file(tag, &name, &bytes).is_none() {
                        self.save_action_file(tag, &name, &bytes);
                    }
                }
                Request::Decode { bytes, fit, tag } => self.decode_picture(tag, &bytes, fit),
                Request::Encode {
                    rgba,
                    width,
                    height,
                    format,
                    quality,
                    tag,
                } => self.encode_picture(tag, wb_host::Picture { width, height, rgba }, format, quality),
                Request::Frames { on } => self.frames_on = on,
                Request::KeptSave { bytes, seq, .. } => {
                    self.keep(&bytes);
                    if seq != 0 {
                        // the store here is what this holds: stored as it is taken
                        let f = self.run.kept_saved_frame(seq, Ok(()));
                        self.carry_run_later(f);
                    }
                }
                Request::KeptRefused { message } => self.notes.push(message),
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
        self.take_effect_rows();
        self.answer_fetches();
        if !f.commits.is_empty()
            && let Some(f) = self.editor.commit(&f.commits, f.commit_moves, now)
        {
            self.queue.push_back(Carry::Core(f));
        }
    }

    /// A frame to carry in this settle, after those waiting.
    pub(super) fn carry_run_later(&mut self, f: Frame) {
        self.queue.push_back(Carry::Run(f));
    }

    /// The page writes its store: here it is held, for `wb run` to write to `--store`'s file, and each field that
    /// changed is said.
    fn keep(&mut self, bytes: &[u8]) {
        let Some(wb_base::Value::Object(new)) = std::str::from_utf8(bytes).ok().and_then(|t| wb_base::parse(t).ok())
        else {
            return;
        };
        for (field, value) in new.iter() {
            if self.store.as_ref().and_then(|s| s.get(field)) != Some(value) {
                self.kept_rows.push(super::Row::Store {
                    field: field.clone(),
                    value: wb_base::canonical(value),
                });
            }
        }
        self.store = Some(wb_base::Value::Object(new));
    }

    /// What the run has yet to keep, asked now: a playing run is asked only so often, and a command's rows say what it did.
    pub(crate) fn flush_kept(&mut self) {
        let f = self.run.kept_frame();
        self.queue.push_back(Carry::Run(f));
        self.settle();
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
        if let Ok(Some(f)) = self.run.measured_frame(&answer) {
            self.queue.push_back(Carry::Run(f));
        }
    }

    /// `live_frame(wall_ms)`: a display frame, carried.
    pub(crate) fn display_frame(&mut self, wall_ms: f64) {
        let f = self.run.display_frame(wall_ms);
        self.queue.push_back(Carry::Run(f));
        self.settle();
    }

    /// `live_audio_pull(blocks)`: the device's pull, its blocks kept for the audio leaf.
    pub(crate) fn pull_audio(&mut self, blocks: usize) -> usize {
        let Some((f, made)) = self.run.audio_pull_frame(blocks) else {
            return 0;
        };
        for b in &made {
            self.meter.push(b);
        }
        self.queue.push_back(Carry::Run(f));
        made.len()
    }

    /// `live_event(bytes)`: an event on a node the run worker made (or none, as `GESTURE`), routed as wb-wasm routes it: the
    /// Timeline and package panes first, then a workbench's panes, else the single Program's views.
    pub(crate) fn live_event(&mut self, ev: &Event) -> Frame {
        self.run.event_frame(ev).unwrap_or_default()
    }

    /// A click on the live link of the Book pane whose target is `target`, as the page forwards it. False when the pane
    /// draws no such link.
    pub(crate) fn activate_book_link(&mut self, target: &str) -> bool {
        let Some(node) = self.editor.book_link_node(target) else {
            return false;
        };
        let ev = super::book_world::ev(node, wb_abi::schema::event::ACTIVATE, "");
        if let Some(f) = self.editor.chrome_event(&ev, self.editor_ms) {
            self.carry_editor(f);
        }
        true
    }

    /// The editor core's clock, in ms (a call the caller makes on it is made at this time).
    pub(crate) fn editor_ms(&self) -> f64 {
        self.editor_ms
    }

    /// A frame the editor core made (a call the caller made on it), carried and settled.
    pub(crate) fn carry_editor(&mut self, f: Frame) {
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
        f.requests.extend(self.run.requests());
        self.carry_run(f);
    }

    /// Seconds of display time since the page opened.
    pub(crate) fn clock_seconds(&self) -> f64 {
        self.frame as f64 / super::clock::FPS as f64
    }
}
