//! The page core's exports (version 9), kept apart from the rest so each leaf that fills one
//! touches only its own function. Every one but `stored`, `chrome_event` (the dock's) and `mark` (the Debugger's) is a stub that answers 0
//! (nothing to paint) until its leaf decides what it does; the page already calls them, so a leaf adds no word to the
//! boundary.
//!
//! The editor core takes `stored`, `saved`, `mark`, `at_step`, `log_tail`, `run_slots`,
//! `open_file`, `chrome_event`, `run_lost`, `run_replaced` and `run_gave_up`; the run worker takes `live_frame`, `live_continue`
//! and, for a download it asked, `saved`. One wasm holds both, so `saved` is one export.

/// A storage read's answer: `tag` is the request's, `status` a `schema::store_status`, the bytes what was found. The dock
/// asked for its saved arrangement at `init`: the answer is the frame that shows it, or 0 when it changes nothing (missing,
/// refused, unreadable, or an arrangement made since the question).
#[unsafe(no_mangle)]
pub extern "C" fn stored(tag: u32, status: u32, bytes: *const u8, len: usize) -> i32 {
    crate::with(|s| {
        s.session
            .stored(tag, status, crate::bytes(bytes, len), 0.0)
            .map_or(0, |f| crate::answer(s, f))
    })
}

/// A download's outcome: `tag` is the request's, `outcome` a `schema::save_outcome`, `code` the host's reason as UTF-8 text.
#[unsafe(no_mangle)]
pub extern "C" fn saved(tag: u32, outcome: u32, code: *const u8, len: usize) -> i32 {
    let code = String::from_utf8_lossy(crate::bytes(code, len)).into_owned();
    let editor = crate::with(|s| s.session.saved(tag, outcome, &code, 0.0).map(|f| crate::answer(s, f)));
    // the run worker's answer arrives at the same export: its own session knows its tags
    editor.unwrap_or_else(|| crate::live::saved(tag, outcome, &code))
}

/// The source range a run's step named, forwarded from the run worker: `file` (UTF-8), UTF-16 `start` and `end`, and the hash of the text they are against.
#[unsafe(no_mangle)]
pub extern "C" fn mark(file: *const u8, len: usize, start: u32, end: u32, hash: u32) -> i32 {
    let file = String::from_utf8_lossy(crate::bytes(file, len)).into_owned();
    crate::with(|s| {
        s.session
            .mark(&file, start, end, hash, 0.0)
            .map_or(0, |f| crate::answer(s, f))
    })
}

/// The run moved to history step `step` after `moves` timeline moves.
#[unsafe(no_mangle)]
pub extern "C" fn at_step(step: u32, moves: u32) -> i32 {
    crate::with(|s| s.session.at_step(step, moves, 0.0).map_or(0, |f| crate::answer(s, f)))
}

/// What the run worker handed over for performing (a `PERFORM` request's bytes), for the editor core to remember before
/// anything performs it: 0 when the performer may, which it may once, else `code::NOTHING`.
#[unsafe(no_mangle)]
pub extern "C" fn handed(bytes: *const u8, len: usize) -> i32 {
    let took = crate::with(|s| s.session.handed(crate::bytes(bytes, len)));
    if took { 0 } else { crate::code::NOTHING }
}

/// The page dropped `job` unposted, as made for a run worker since thrown away (`replaced` of them by the page's count):
/// the frame holds the job made again. 0 when none is out.
#[unsafe(no_mangle)]
pub extern "C" fn run_dropped(job: u32, replaced: u32, now: f64) -> i32 {
    crate::with(|s| {
        s.session
            .run_dropped(job, replaced, now)
            .map_or(0, |f| crate::answer(s, f))
    })
}

/// An encoded `wb_abi::LogTail` from the run worker.
#[unsafe(no_mangle)]
pub extern "C" fn log_tail(bytes: *const u8, len: usize) -> i32 {
    if let Ok(tail) = wb_abi::LogTail::decode(crate::bytes(bytes, len)) {
        crate::with(|s| s.session.log_tail(tail));
    }
    0
}

/// An encoded `wb_abi::RunSlots` from the run worker.
#[unsafe(no_mangle)]
pub extern "C" fn run_slots(bytes: *const u8, len: usize) -> i32 {
    let Ok(slots) = wb_abi::RunSlots::decode(crate::bytes(bytes, len)) else {
        return crate::BAD_RUN_MESSAGE;
    };
    crate::with(|s| {
        let f = s.session.apply_run_slots(&slots, 0.0);
        crate::answer(s, f)
    })
}

/// The run worker asked to open file `path` (UTF-8) of package number `pkg` (1 for the first), named `label` (UTF-8).
#[unsafe(no_mangle)]
pub extern "C" fn open_file(label: *const u8, label_len: usize, path: *const u8, path_len: usize, pkg: u32) -> i32 {
    let label = String::from_utf8_lossy(crate::bytes(label, label_len)).into_owned();
    let path = String::from_utf8_lossy(crate::bytes(path, path_len)).into_owned();
    crate::with(|s| {
        s.session
            .open_file(&label, pkg as usize, &path, 0.0)
            .map_or(0, |f| crate::answer(s, f))
    })
}

/// An encoded `wb_abi::Event` from a node the chrome made (a key a table matched, a pointer, input or resize on the dock),
/// and the page's clock. A key the editor core's table matched is Undo or Redo (`wb_core::keys`): the answer is the frame
/// with the edit step, as `undo` and `redo` answer. 0 when there is nothing to paint: bytes that are not an event, an event
/// the dock does not take, or nothing to undo or redo.
#[unsafe(no_mangle)]
pub extern "C" fn chrome_event(bytes: *const u8, len: usize, now: f64) -> i32 {
    let Ok(ev) = wb_abi::Event::decode(crate::bytes(bytes, len)) else {
        return 0;
    };
    crate::with(|s| s.session.chrome_event(&ev, now).map_or(0, |f| crate::answer(s, f)))
}

/// The run worker was lost (it hung and the page replaced it): the core answers with a recovery job.
#[unsafe(no_mangle)]
pub extern "C" fn run_lost() -> i32 {
    crate::with(|s| s.session.run_lost(0.0).map_or(0, |f| crate::answer(s, f)))
}

/// The run worker was thrown away, for whatever reason (a trap, `onerror`, the watchdog).
#[unsafe(no_mangle)]
pub extern "C" fn run_replaced() -> i32 {
    crate::with(|s| s.session.run_replaced().map_or(0, |f| crate::answer(s, f)))
}

/// The page stopped recovering lost runs (its loss cap).
#[unsafe(no_mangle)]
pub extern "C" fn run_gave_up() -> i32 {
    crate::with(|s| s.session.run_gave_up());
    0
}

/// The run worker's frame loop ticked; `wall_ms` is the page's clock.
#[unsafe(no_mangle)]
pub extern "C" fn live_frame(wall_ms: f64) -> i32 {
    crate::live::frame(wall_ms)
}

/// The audio device wants `blocks` more blocks (see `live::audio_pull`).
#[unsafe(no_mangle)]
pub extern "C" fn live_audio_pull(blocks: u32) -> i32 {
    crate::live::audio_pull(blocks)
}

/// The audio device's underruns so far.
#[unsafe(no_mangle)]
pub extern "C" fn live_audio_underruns(total: f64) -> i32 {
    crate::live::audio_underruns(total)
}

/// The run worker has work left from a call that asked for `MORE`: it does the next slice.
#[unsafe(no_mangle)]
pub extern "C" fn live_continue() -> i32 {
    crate::live::continue_work()
}
