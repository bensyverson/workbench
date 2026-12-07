//! The run worker's session and its live views (leaves p8UBsO, uE2G9V): the exports the page calls on the run worker's
//! instance. The session (`wb_core::session_run::SessionRun`) keeps one run across settles; each export answers one
//! encoded frame at `frame_ptr()` (patches; `FRAMES` when the run starts or stops wanting display frames; for a Grip's
//! release the edit step and the hash of the text it is described against), or 0 when there is nothing to say.

use crate::{answer, bytes, with};
use bench_wasm::engine::Compiler;
use std::cell::{Cell, RefCell};
use wb_abi::schema::sentinel::NO_CARET;
use wb_abi::{EditStep, Event, Frame, Patch, Request, RunJob, RunReport};
use wb_core::live::{Live, Reply};
use wb_core::session_run::SessionRun;

thread_local! {
    /// The run worker's one session: its run lives across jobs until a text it cannot take.
    static SESSION: RefCell<SessionRun> = RefCell::new(SessionRun::new());
    /// Whether the page was last told to send display frames.
    static FRAMES_ON: Cell<bool> = const { Cell::new(false) };
}

/// A settled text, taken by the session; the report for the editor core.
pub(crate) fn take(job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> RunReport {
    SESSION.with(|s| s.borrow_mut().take(job, compiler).report)
}

/// What the session asks of the page with every answer: the tail of its log for the editor core to keep (`LOG`), `MORE`
/// while a recovery has entries left to replay, and `FRAMES` when its want of display frames changed since the page was
/// last told.
fn session_requests(s: &mut SessionRun) -> Vec<Request> {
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
    if FRAMES_ON.with(|f| f.replace(on)) != on {
        out.push(Request::Frames { on });
    }
    out.extend(s.take_routing());
    out.extend(s.live_mut().and_then(Live::take_late));
    out
}

/// Gives the live views the page's answer to a GPU request: a program that did not build becomes a finding, which goes to
/// the editor core's findings list as a `SLOTS` request (WB002 arrives after the report). 0 when there is nothing to say.
pub(crate) fn gpu_answered(answer: &wb_abi::GpuAnswer) -> i32 {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(live) = s.live_mut() {
            live.gpu_answered(answer);
        }
        Frame {
            requests: session_requests(&mut s),
            ..Frame::default()
        }
    });
    if frame.requests.is_empty() {
        return 0;
    }
    with(|s| crate::answer(s, frame))
}

fn frame_of(patches: Vec<Patch>, reply: Option<Reply>) -> Frame {
    let mut f = Frame {
        patches,
        ..Frame::default()
    };
    if let Some(r) = reply {
        f.patches = r.patches;
        if let Some(c) = r.commit {
            f.text_hash = c.base_hash;
            f.edit = Some(EditStep {
                start: c.start,
                del: c.del,
                text: c.text,
                caret: NO_CARET,
            });
        }
    }
    f
}

/// Runs `f` on the live views and answers its frame, with the request to measure strings a panel made by it (one a frame)
/// and the requests that draw the GPU surfaces it made (after its patches, which made the canvases).
fn say(f: impl FnOnce(&mut Live) -> Frame) -> i32 {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        // what an edit taken in place drew goes first: the view's later patches are made on it
        let pending = s.take_pending();
        let moves = s.moves();
        let live = s.live_mut()?;
        let mut frame = f(live);
        if frame.edit.is_some() {
            frame.edit_moves = moves;
        }
        frame.patches.splice(0..0, pending);
        frame.requests.extend(live.take_request());
        frame.requests.extend(live.take_gpu());
        frame.patches.extend(s.pane_patches());
        frame.requests.extend(session_requests(&mut s));
        Some(frame)
    });
    match frame {
        Some(f) => with(|s| answer(s, f)),
        None => 0,
    }
}

/// The views the last job offered, as `n` names then labels (not used by the page; for tests).
#[unsafe(no_mangle)]
pub extern "C" fn live_views() -> i32 {
    SESSION.with(|s| s.borrow().live().map_or(0, |l| l.views().len() as i32))
}

/// After a report: a new run's views, each drawn in its pane's host (`index` first; the page passes 0); a kept run's
/// patched where the edit changed them. With no run there is nothing to draw and the answer is empty: the editor core,
/// told the list by the report, has dropped their panes.
#[unsafe(no_mangle)]
pub extern "C" fn live_show(index: u32) -> i32 {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let mut f = frame_of(s.show(index as usize), None);
        if let Some(l) = s.live_mut() {
            f.requests.extend(l.devices());
            f.requests.extend(l.take_gpu());
        }
        // a run that is gone leaves the editor core's panes alone: nothing to draw, nothing to clear
        if s.live().is_some() {
            f.patches.extend(s.pane_patches());
        } else {
            // the Debugger steps a function of a file that holds no run too
            f.patches.extend(s.debug_patches());
        }
        f.requests.extend(session_requests(&mut s));
        f
    });
    with(|s| answer(s, frame))
}

/// The next slice of a recovery's replay, and the patches that draw where it got to (`MORE` while entries are left).
pub(crate) fn continue_work() -> i32 {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let mut f = frame_of(s.continue_work(), None);
        f.patches.extend(s.pane_patches());
        f.requests.extend(session_requests(&mut s));
        f
    });
    if frame.patches.is_empty() && frame.requests.is_empty() {
        return 0;
    }
    with(|s| answer(s, frame))
}

/// A display frame at the page's clock `wall_ms`: a clocked run advances, a drag's preview is flushed. 0 when nothing
/// changed.
pub(crate) fn frame(wall_ms: f64) -> i32 {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let reply = s.frame(wall_ms);
        let mut f = frame_of(Vec::new(), Some(reply));
        if f.edit.is_some() {
            f.edit_moves = s.moves();
        }
        f.patches.extend(s.pane_patches());
        if let Some(l) = s.live_mut() {
            f.requests.extend(l.take_request());
            f.requests.extend(l.take_gpu());
        }
        f.requests.extend(session_requests(&mut s));
        f
    });
    if frame.patches.is_empty() && frame.requests.is_empty() && frame.edit.is_none() {
        return 0;
    }
    with(|s| answer(s, frame))
}

/// An event on a node a workbench's pane made (leaf 4jWnye), answered as a frame; `None` when the session holds no
/// workbench, so the event is the single Program's views'.
fn bench_event(ev: &Event) -> Option<i32> {
    let frame = SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let patches = s.bench_event(ev)?;
        let mut f = frame_of(patches, None);
        f.requests.extend(session_requests(&mut s));
        Some(f)
    })?;
    Some(with(|s| answer(s, frame)))
}

/// An encoded `wb_abi::Event` from a node a view made.
#[unsafe(no_mangle)]
pub extern "C" fn live_event(event: *const u8, len: usize) -> i32 {
    let Ok(ev) = Event::decode(bytes(event, len)) else {
        return 0;
    };
    if let Some(patches) = SESSION.with(|s| s.borrow_mut().pane_event(&ev)) {
        let frame = SESSION.with(|s| {
            let mut s = s.borrow_mut();
            let mut f = frame_of(patches, None);
            f.requests.extend(session_requests(&mut s));
            f
        });
        return with(|s| answer(s, frame));
    }
    if let Some(n) = bench_event(&ev) {
        return n;
    }
    say(|l| frame_of(Vec::new(), Some(l.event(&ev))))
}

/// A pointer-up and what the page sees of the view (an encoded `wb_abi::Event` and `wb_abi::Seen`): a release outside what
/// is seen cancels. Bytes that are not a `Seen` are taken as an event alone.
#[unsafe(no_mangle)]
pub extern "C" fn live_event_seen(event: *const u8, len: usize, seen: *const u8, seen_len: usize) -> i32 {
    let Ok(ev) = Event::decode(bytes(event, len)) else {
        return 0;
    };
    let seen = wb_abi::Seen::decode(bytes(seen, seen_len)).ok();
    if let Some(n) = bench_event(&ev) {
        return n;
    }
    say(|l| {
        frame_of(
            Vec::new(),
            Some(match &seen {
                Some(s) => l.event_seen(&ev, s),
                None => l.event(&ev),
            }),
        )
    })
}

/// The editor core's side of a Grip's release: applies `del` units at `start` as `text`, one undo step, if the text is
/// still the one with `hash` (a frame with the step, or -2 when it is refused).
#[unsafe(no_mangle)]
pub extern "C" fn commit(start: u32, del: u32, text: *const u16, len: usize, hash: u32, moves: u32, now: f64) -> i32 {
    let with_text = crate::units(text, len);
    with(|s| {
        match s
            .session
            .commit(start as usize, del as usize, with_text, hash, moves, now)
        {
            Some(f) => answer(s, f),
            None => crate::code::NOTHING,
        }
    })
}

/// The page's answer to a measure request (the encoded `wb_abi::MeasureAnswer`): the patches that draw the shown panel
/// when it was the answer to the ask in flight. -3 when the bytes are not an answer.
#[unsafe(no_mangle)]
pub extern "C" fn live_measured(answer: *const u8, len: usize) -> i32 {
    let mut refused = false;
    let n = say(|l| match l.measured(bytes(answer, len)) {
        Ok(patches) => frame_of(patches, None),
        Err(_) => {
            refused = true;
            Frame::default()
        }
    });
    if refused { crate::BAD_RUN_MESSAGE } else { n }
}
