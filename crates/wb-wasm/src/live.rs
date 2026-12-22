//! The run worker's session and its live views (leaves p8UBsO, uE2G9V): the exports the page calls on the run worker's
//! instance. The session (`wb_core::session_run::SessionRun`) keeps one run across settles; each export answers one
//! encoded frame at `frame_ptr()` (patches; `FRAMES` when the run starts or stops wanting display frames; for a Grip's
//! release the edit step and the hash of the text it is described against), or 0 when there is nothing to say. The
//! session makes each frame (`session_run/frames.rs`), as it makes the headless page's: this file only encodes them.

use crate::{answer, bytes, with};
use bench_wasm::engine::Compiler;
use std::cell::RefCell;
use wb_abi::{Event, Frame, RunJob, RunReport};
use wb_core::session_run::SessionRun;

thread_local! {
    /// The run worker's one session: its run lives across jobs until a text it cannot take.
    static SESSION: RefCell<SessionRun> = RefCell::new(new_session());
}

/// The run worker's session: in the page's wasm, a workbench's parts play their hooks compiled.
fn new_session() -> SessionRun {
    crate::install_beat();
    #[cfg(target_arch = "wasm32")]
    return crate::RUNNER.with(|c| {
        SessionRun::new()
            .with_performer()
            .with_model_performer()
            .with_tool_performer()
            .with_compiler(c)
    });
    #[cfg(not(target_arch = "wasm32"))]
    SessionRun::new()
        .with_performer()
        .with_model_performer()
        .with_tool_performer()
}

/// A settled text, taken by the session; the report for the editor core.
pub(crate) fn take(job: &RunJob, compiler: Option<&RefCell<Compiler>>) -> RunReport {
    SESSION.with(|s| s.borrow_mut().take(job, compiler).report)
}

/// Runs `f` on the session.
pub(crate) fn session<T>(f: impl FnOnce(&mut SessionRun) -> T) -> T {
    SESSION.with(|s| f(&mut s.borrow_mut()))
}

/// Answers `frame`, or 0 when there is none.
fn say(frame: Option<Frame>) -> i32 {
    frame.map_or(0, |f| with(|s| answer(s, f)))
}

/// Answers `frame` when it draws, commits or asks something; 0 when it says nothing.
fn say_if_any(frame: Frame) -> i32 {
    if frame.patches.is_empty() && frame.requests.is_empty() && frame.commits.is_empty() {
        return 0;
    }
    with(|s| answer(s, frame))
}

/// Gives the live views the page's answer to a GPU request: a program that did not build becomes a finding, which goes to
/// the editor core's findings list as a `SLOTS` request (WB002 arrives after the report). 0 when there is nothing to say.
pub(crate) fn gpu_answered(answer: &wb_abi::GpuAnswer) -> i32 {
    say_if_any(session(|s| s.gpu_answered_frame(answer)))
}

/// The device asks for `blocks` blocks (`web/audio.js`, when its ring runs low): the run makes the next ones on its
/// grid and they go back as one `AudioBlocks` request. 0 when it made none (paused, stopped, no sound).
pub(crate) fn audio_pull(blocks: u32) -> i32 {
    session(|s| s.audio_pull_frame(blocks as usize)).map_or(0, |(f, _)| say_if_any(f))
}

/// The page's count of underruns so far (`[audio.underrun]`); the status line says it.
pub(crate) fn audio_underruns(total: f64) -> i32 {
    session(|s| s.underruns_frame(total as u64)).map_or(0, say_if_any)
}

/// The page's answer to a save the run worker asked for (an action's file): 0 when the tag is not its own.
pub(crate) fn saved(tag: u32, outcome: u32, code: &str) -> i32 {
    say(session(|s| s.saved_frame(tag, outcome, code)))
}

/// The page's answer to a `DECODE` or `ENCODE` request: `outcome` is a `schema::picture_outcome`, `width` and `height`
/// a decoded picture's, `data` the pixels, the file's bytes or why not. 0 when the tag is not the run's.
#[unsafe(no_mangle)]
pub extern "C" fn live_pictured(tag: u32, outcome: u32, width: u32, height: u32, data: *const u8, len: usize) -> i32 {
    let data = bytes(data, len);
    say(session(|s| s.pictured_frame(tag, outcome, width, height, data)))
}

/// The performer's answer to the fetch under `tag`: `reply` as JSON (`web/fetch.js`) and the response's `body`. 0 when
/// the tag is no fetch's.
#[unsafe(no_mangle)]
pub extern "C" fn live_fetched(tag: u32, reply: *const u8, reply_len: usize, body: *const u8, body_len: usize) -> i32 {
    let reply = String::from_utf8_lossy(bytes(reply, reply_len));
    let body = bytes(body, body_len).to_vec();
    say(session(|s| s.fetched_frame(tag, &reply, body)))
}

/// Whether the page holds a value for the key asked about under `tag` (`web/secrets.js`): `held` is not 0. 0 when no
/// run waits on it.
#[unsafe(no_mangle)]
pub extern "C" fn live_keyed(tag: u32, held: u32) -> i32 {
    say(session(|s| s.keyed_frame(tag, held != 0)))
}

/// What was said of the ask or the tool call under `tag`, as JSON (`web/model.js`, `web/tools.js`). 0 when the tag is
/// neither's.
#[unsafe(no_mangle)]
pub extern "C" fn live_performed(tag: u32, reply: *const u8, len: usize) -> i32 {
    let reply = String::from_utf8_lossy(bytes(reply, len));
    say(session(|s| s.performed_frame(tag, &reply)))
}

/// What the page said of the listing under `tag`, as JSON (`web/tools.js`). 0 when no run waits on it.
#[unsafe(no_mangle)]
pub extern "C" fn live_listed(tag: u32, reply: *const u8, len: usize) -> i32 {
    let reply = String::from_utf8_lossy(bytes(reply, len));
    say(session(|s| s.listed_frame(tag, &reply)))
}

/// Where the page runs (`page` or `artifact`) and what `?deny=` took away (capability names, comma-separated): the session
/// compares a new run's host capabilities with them up front (`wb_host`). A word that names no place or capability is not
/// ignored: the session refuses every run, with a finding listing the known names, until the host gives good ones. The
/// finding is the session's, not this call's, because only a run's report reaches the page's findings list; the return is 0.
#[unsafe(no_mangle)]
pub extern "C" fn live_host(place: *const u8, place_len: usize, deny: *const u8, deny_len: usize) -> i32 {
    let place = String::from_utf8_lossy(bytes(place, place_len)).into_owned();
    let deny = String::from_utf8_lossy(bytes(deny, deny_len)).into_owned();
    session(|s| s.set_host_words(&place, &deny));
    0
}

/// The browser's wall clock and zone (bench/HOST.md `[host.date]`): `epoch_ms` is `Date.now()` and `offset_minutes` the zone's
/// offset from UTC, east positive (`-new Date().getTimezoneOffset()`). The page calls it before each job, frame and event the
/// run worker is given, so a run's `WallTime` follows the person's own clock; the session logs it once and again only on a
/// drift past a second (`wb_core::session_run::SessionRun::set_wall_browser`). The return is 0.
#[unsafe(no_mangle)]
pub extern "C" fn live_wall(epoch_ms: f64, offset_minutes: f64) -> i32 {
    session(|s| s.set_wall_browser(epoch_ms, offset_minutes as i32));
    0
}

/// The page's answer to `KEPT_LOAD`: what it keeps, one JSON object by Program, or that it could not read it (`status` a
/// `store_status`). The held run starts, and the frame carries its report as it does a waiting job's. 0 when it says
/// nothing.
#[unsafe(no_mangle)]
pub extern "C" fn live_kept(status: u32, found: *const u8, len: usize) -> i32 {
    let found = bytes(found, len);
    let read = (status == wb_abi::schema::store_status::FOUND).then_some(found);
    say_if_any(session(|s| s.kept_frame_after(read)))
}

/// The page's answer to a `KEPT_SAVE` that asked for one: stored (`why` empty), or why it was not. The frame carries
/// what waited on it. 0 when it says nothing.
#[unsafe(no_mangle)]
pub extern "C" fn live_kept_saved(seq: u32, why: *const u8, len: usize) -> i32 {
    let why = String::from_utf8_lossy(bytes(why, len));
    let outcome = if why.is_empty() { Ok(()) } else { Err(why.as_ref()) };
    say_if_any(session(|s| s.kept_saved_frame(seq, outcome)))
}

/// What the run has to keep, asked at once as the page is hidden: a playing run is otherwise asked only so often. 0 when
/// it says nothing.
#[unsafe(no_mangle)]
pub extern "C" fn live_keep() -> i32 {
    say_if_any(session(|s| s.kept_frame()))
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
    let frame = session(|s| s.show_frame(index as usize));
    with(|s| answer(s, frame))
}

/// The next slice of a recovery's replay, and the patches that draw where it got to (`MORE` while entries are left).
pub(crate) fn continue_work() -> i32 {
    say_if_any(session(SessionRun::continue_frame))
}

/// A display frame at the page's clock `wall_ms`: a clocked run advances, a drag's preview is flushed. 0 when nothing
/// changed.
pub(crate) fn frame(wall_ms: f64) -> i32 {
    say_if_any(session(|s| s.display_frame(wall_ms)))
}

/// An encoded `wb_abi::Event` from a node a view made.
#[unsafe(no_mangle)]
pub extern "C" fn live_event(event: *const u8, len: usize) -> i32 {
    let Ok(ev) = Event::decode(bytes(event, len)) else {
        return 0;
    };
    say(session(|s| s.event_frame(&ev)))
}

/// A book link's command for the run worker (a `wb:` URL: `control`, `action`, `seek`, `pause` or `resume`; the editor core
/// resolved and checked it): done as a person would, on what the run drew. A command the run could not do (a form not drawn
/// yet, an action while it starts, a hold too long) or bytes that are no command answer a frame whose one request,
/// `BOOK_REFUSED`, says why for the editor core's `book_refused`. 0 when it changed nothing.
#[unsafe(no_mangle)]
pub extern "C" fn live_book(url: *const u8, len: usize) -> i32 {
    let text = String::from_utf8_lossy(bytes(url, len)).into_owned();
    say_if_any(session(|s| s.book_url_frame(&text)))
}

/// A pointer-up and what the page sees of the view (an encoded `wb_abi::Event` and `wb_abi::Seen`): a release outside what
/// is seen cancels. Bytes that are not a `Seen` are taken as an event alone.
#[unsafe(no_mangle)]
pub extern "C" fn live_event_seen(event: *const u8, len: usize, seen: *const u8, seen_len: usize) -> i32 {
    let Ok(ev) = Event::decode(bytes(event, len)) else {
        return 0;
    };
    let seen = wb_abi::Seen::decode(bytes(seen, seen_len)).ok();
    say(session(|s| s.event_seen_frame(&ev, seen.as_ref())))
}

/// The editor core's side of a live frame's commits (the bytes `wb_abi::encode_commits` wrote, which the page passes on
/// untouched): each file's edit applied, all of them one undo step, if each file is still the text it was made on (a
/// frame with the shown file's step). -3 when the bytes are not commits.
#[unsafe(no_mangle)]
pub extern "C" fn commit(commits: *const u8, len: usize, moves: u32, now: f64) -> i32 {
    let Some(list) = wb_abi::decode_commits(bytes(commits, len)) else {
        return -3;
    };
    with(|s| match s.session.commit(&list, moves, now) {
        Some(f) => answer(s, f),
        None => crate::code::NOTHING,
    })
}

/// The editor core's side of a `BOOK_REFUSED` request the run worker made: the Book pane says why the link did nothing.
#[unsafe(no_mangle)]
pub extern "C" fn book_refused(why: *const u8, len: usize, now: f64) -> i32 {
    let why = String::from_utf8_lossy(bytes(why, len)).into_owned();
    with(|s| match s.session.book_refused_by_run(&why, now) {
        Some(f) => answer(s, f),
        None => crate::code::NOTHING,
    })
}

/// The page's answer to a measure request (the encoded `wb_abi::MeasureAnswer`): the patches that draw the shown panel
/// when it was the answer to the ask in flight. -3 when the bytes are not an answer.
#[unsafe(no_mangle)]
pub extern "C" fn live_measured(answer: *const u8, len: usize) -> i32 {
    match session(|s| s.measured_frame(bytes(answer, len))) {
        Ok(frame) => say(frame),
        Err(_) => crate::BAD_RUN_MESSAGE,
    }
}
