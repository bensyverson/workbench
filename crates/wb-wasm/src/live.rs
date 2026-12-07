//! The run worker's live views (leaf p8UBsO): the exports the page calls on the instance that ran the settled job. Each
//! answers one encoded frame at `frame_ptr()` (patches, a timer request while a drag is in flight, and for a Grip's
//! release the edit step and the hash of the text it is described against), or 0 when there is nothing to say.

use crate::{answer, bytes, with};
use std::cell::RefCell;
use wb_abi::schema::sentinel::NO_CARET;
use wb_abi::{EditStep, Event, Frame, Patch, Request};
use wb_core::live::{FRAME_MS, Live, Reply};

thread_local! {
    /// The live views of the job this instance ran last, replaced by the next job.
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// Keeps `live` as the one the page's events reach, dropping the last job's.
pub(crate) fn keep(live: Option<Live>) {
    LIVE.with(|l| *l.borrow_mut() = live);
}

/// Gives the live views the page's answer to a GPU request: a program that did not build becomes a finding.
pub(crate) fn gpu_answered(answer: &wb_abi::GpuAnswer) {
    LIVE.with(|l| {
        if let Some(live) = l.borrow_mut().as_mut() {
            live.gpu_answered(answer);
        }
    });
}

fn frame_of(patches: Vec<Patch>, reply: Option<Reply>) -> Frame {
    let mut f = Frame {
        patches,
        ..Frame::default()
    };
    if let Some(r) = reply {
        f.patches = r.patches;
        if r.wake {
            f.requests.push(Request::Timer { ms: FRAME_MS });
        }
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
    let frame = LIVE.with(|l| {
        l.borrow_mut().as_mut().map(|live| {
            let mut frame = f(live);
            frame.requests.extend(live.take_request());
            frame.requests.extend(live.take_gpu());
            frame
        })
    });
    match frame {
        Some(f) => with(|s| answer(s, f)),
        None => 0,
    }
}

/// The views the last job offered, as `n` names then labels (not used by the page; for tests).
#[unsafe(no_mangle)]
pub extern "C" fn live_views() -> i32 {
    LIVE.with(|l| l.borrow().as_ref().map_or(0, |l| l.views().len() as i32))
}

/// Makes the views section and shows view `index`. When the last job holds no views (or none opened), the answer clears
/// the section: the page must not keep the last file's views, whose handles would do nothing.
#[unsafe(no_mangle)]
pub extern "C" fn live_show(index: u32) -> i32 {
    let shown = LIVE.with(|l| {
        l.borrow_mut().as_mut().map(|l| {
            let mut f = frame_of(l.show(index as usize), None);
            f.requests.extend(l.devices());
            f.requests.extend(l.take_gpu());
            f
        })
    });
    let frame = shown.unwrap_or_else(|| {
        frame_of(
            vec![Patch::Clear {
                id: wb_core::live::SECTION,
            }],
            None,
        )
    });
    with(|s| answer(s, frame))
}

/// The chooser changed (a chrome event on a node the live made).
#[unsafe(no_mangle)]
pub extern "C" fn live_choose(node: u32, kind: u32, value: u32) -> i32 {
    say(|l| frame_of(l.choose(node, kind, value), None))
}

/// An encoded `wb_abi::Event` from a node a view made.
#[unsafe(no_mangle)]
pub extern "C" fn live_event(event: *const u8, len: usize) -> i32 {
    let Ok(ev) = Event::decode(bytes(event, len)) else {
        return 0;
    };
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

/// A frame passed: a drag's preview.
#[unsafe(no_mangle)]
pub extern "C" fn live_tick() -> i32 {
    say(|l| frame_of(Vec::new(), Some(l.tick())))
}

/// The editor core's side of a Grip's release: applies `del` units at `start` as `text`, one undo step, if the text is
/// still the one with `hash` (a frame with the step, or -2 when it is refused).
#[unsafe(no_mangle)]
pub extern "C" fn commit(start: u32, del: u32, text: *const u16, len: usize, hash: u32, now: f64) -> i32 {
    let with_text = crate::units(text, len);
    with(
        |s| match s.session.commit(start as usize, del as usize, with_text, hash, now) {
            Some(f) => answer(s, f),
            None => crate::code::NOTHING,
        },
    )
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
