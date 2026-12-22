//! A command, executed: the `@<T>` prefix runs the clock first, then the verb's arm. A later leaf fills its verbs' arms
//! from a file of its own in this folder (`book_verbs.rs`, `gestures.rs`, `audio.rs`, `shot.rs`, `layouts.rs`); until then
//! each answers `not built yet`.

use super::book_verbs;
use super::codes::{NO_RUN, UNRESOLVED};
use super::host::Host;
use super::{Block, Row, Status, print};
use super::{expect, gestures};
use wb_verbs::{Command, Verb};

pub(crate) fn exec(host: &mut Host, cmd: &Command, line: Option<usize>) -> Block {
    let mut rows = Vec::new();
    let panes = print::view_hosts(host);
    host.mirror.take_touched(&[]);
    let frame = host.frame;
    host.meter.begin_look();
    // what is real waits for the script, whose first line may answer it
    let waits = host.ahead && host.live.is_some();
    if host.opening && !waits && !matches!(cmd.verb, Verb::Respond | Verb::Names) {
        host.opening = false;
        host.settle();
    }
    let status = run(host, cmd, &mut rows);
    gestures::cancel_gone(host);
    host.flush_kept();
    // a trap on the way is this command's failure, whatever else it came to
    let halts = host.run.halts();
    let new = halts.iter().find(|h| !host.halts_said.contains(h));
    host.halted = new.is_some();
    let status = new.map_or(status, |h| Status::error(&h.code, h.message.clone(), h.tip.clone()));
    host.halts_said = halts;
    // a loop that did not settle is this command's warning, not its failure: the press played, and the
    // crossings stay pending for the next input
    rows.extend(host.run.take_unsettled().into_iter().map(Row::Warn));
    host.notes.extend(host.run.take_waiting_note());
    if host.frame != frame && cmd.verb != Verb::Audio && !status.failed() {
        super::audio::after_clock_move(host, &mut rows);
    }
    // what the command changed in each view pane (a look changes nothing, and says nothing of it)
    let touched = host
        .mirror
        .take_touched(&panes.iter().map(|(_, id)| *id).collect::<Vec<_>>());
    if super::effect(cmd.verb) == super::Effect::Act || cmd.at.is_some() {
        for (pane, id) in &panes {
            if let Some(&count) = touched.get(id) {
                rows.push(Row::Changed {
                    pane: pane.clone(),
                    count,
                });
            }
        }
    }
    rows.append(&mut host.files_out.rows);
    rows.append(&mut host.kept_rows);
    rows.extend(host.notes.drain(..).map(Row::Note));
    Block {
        line,
        command: cmd.to_line(),
        rows,
        status,
    }
}

fn run(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    if let Some(at) = &cmd.at
        && let Err(e) = host.advance_to(at.seconds(), at.text())
    {
        return e;
    }
    dispatch(host, cmd, rows)
}

/// One arm per verb. Every verb of the table is named, so a verb added to it does not compile until it has an arm here.
fn dispatch(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    match cmd.verb {
        Verb::Wait => wait(host, cmd, rows),
        Verb::Seek => seek(host, cmd, rows),
        Verb::Pause => {
            host.run.pause();
            host.pane_frame(Vec::new());
            rows.push(Row::At(run_t(host)));
            Status::Ok
        }
        Verb::Resume => {
            host.run.resume();
            host.pane_frame(Vec::new());
            host.reprime();
            rows.push(Row::At(run_t(host)));
            Status::Ok
        }
        Verb::Print => {
            let status = print::print(host, cmd.get("pane"), cmd.get("tab"), rows);
            expect::remember_printed(host, cmd.get("pane"), cmd.get("tab"));
            status
        }
        Verb::Diagnostics => print::diagnostics(host, rows),
        Verb::Names => super::names::names(host, rows),
        Verb::Record => record(host, cmd, rows),
        Verb::Now => now(host, cmd, rows),
        Verb::Pick => super::pick::pick(host, cmd),
        Verb::Drop => super::pick::drop(host, cmd),
        Verb::Respond => super::effects::respond(host, cmd),
        Verb::Ask => Status::Note("not run headless: there is no model to ask".into()),
        // the book's verbs: book_verbs.rs
        Verb::Open
        | Verb::Set
        | Verb::Control
        | Verb::Show
        | Verb::Reveal
        | Verb::Book
        | Verb::Edit
        | Verb::Action
        | Verb::Play => book_verbs::exec(host, cmd, rows),
        // gestures on views (leaf "Gestures on views"): gestures.rs
        Verb::Press => gestures::press(host, cmd, rows),
        Verb::Hold => gestures::hold(host, cmd, rows),
        Verb::Release => gestures::release(host, cmd, rows),
        Verb::Drag => gestures::drag(host, cmd, rows),
        Verb::Key => gestures::key(host, cmd, rows),
        Verb::Audio => super::audio::audio(host, rows),
        Verb::Shot => super::shot::shot(host, cmd, rows),
        Verb::Layouts => super::layouts::layouts(host, cmd.get("size"), rows),
        // `expect audio=` is audio.rs's; the other subjects are expect.rs's
        Verb::Expect if cmd.has("audio") => super::audio::expect(host, cmd, rows),
        Verb::Expect => expect::expect(host, cmd, rows),
    }
}

/// The most rounds of answers a script's end gives a Program that asks again with each: a round answers all that waits,
/// however much that is, and another follows only where those answers brought new requests.
const LAST_ROUNDS: usize = 8;

/// The most new requests answered then: a Program that asks several times with each answer grows past any number of
/// rounds' worth.
const MOST_LAST_NEW: u32 = 20_000;

/// The end of a script: what was asked and not answered yet is answered now, so that every request gets its outcome
/// (`[host.headless]`). `None` when nothing waited.
pub(crate) fn finish(host: &mut Host) -> Option<Block> {
    if host.files_out.held.is_empty() && host.run.waiting_answers() == 0 {
        return None;
    }
    host.opening = false;
    answer_rounds(host);
    // what the run answers itself is a further round each time: what waits goes on, and then what it asked for
    for _ in 0..LAST_ROUNDS {
        // past a live run's most, what waits is left: a Program that asks again would only be refused again
        if host.past_most || !host.run.release_answers() {
            break;
        }
        let f = host.run.continue_frame();
        host.carry_run_later(f);
        host.settle();
        answer_rounds(host);
    }
    host.flush_kept();
    let left = host.files_out.held.len() + host.run.waiting_answers();
    let status = if left == 0 {
        Status::Ok
    } else {
        Status::error(
            UNRESOLVED,
            format!("{left} fetches, asks and tool calls were still unanswered when the script ended"),
            "the Program asks again with every answer: end the script with a command that stops it, or make it stop",
        )
    };
    let mut rows = std::mem::take(&mut host.files_out.rows);
    rows.append(&mut host.kept_rows);
    host.notes.extend(host.run.take_waiting_note());
    rows.extend(host.notes.drain(..).map(Row::Note));
    Some(Block {
        line: None,
        command: "end of script".to_owned(),
        rows,
        status,
    })
}

/// Answers what is held, round by round. Requests are tagged in the order made, so a round is over once no held tag is
/// as old as the newest one it began with.
fn answer_rounds(host: &mut Host) {
    let newest = |host: &Host| host.files_out.held.iter().copied().max();
    let Some(first) = newest(host) else {
        return;
    };
    let mut mark = first;
    for _ in 0..LAST_ROUNDS {
        while host.files_out.held.iter().any(|&tag| tag <= mark) {
            let before = host.files_out.held.clone();
            host.settle();
            // nothing answered: waiting longer would not help
            if host.files_out.held == before {
                return;
            }
        }
        match newest(host) {
            Some(next) if next - first <= MOST_LAST_NEW => mark = next,
            _ => return,
        }
    }
}

/// A number of seconds an argument names, or the refusal that says so.
pub(crate) fn seconds(cmd: &Command, arg: &str) -> Result<f64, Status> {
    let text = cmd.get(arg).unwrap_or("");
    let parsed = match text.split_once('/') {
        Some((n, d)) => n.parse::<f64>().ok().zip(d.parse::<f64>().ok()).map(|(n, d)| n / d),
        None => text.parse::<f64>().ok(),
    };
    match parsed {
        Some(s) if s.is_finite() && s >= 0.0 => Ok(s),
        _ => Err(Status::error(
            UNRESOLVED,
            format!("`{arg}={text}` is not a number of seconds"),
            format!("write seconds: `{arg}=1.5` or `{arg}=3/4`"),
        )),
    }
}

/// Where the run stands, in seconds: the Timeline's T, a workbench's T, or the clock when there is no run.
pub(crate) fn run_t(host: &Host) -> f64 {
    host.run
        .timeline()
        .map(|t| t.t)
        .or_else(|| host.run.bench().map(|b| b.t()))
        .unwrap_or_else(|| host.clock_seconds())
}

fn wait(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let s = match seconds(cmd, "for") {
        Ok(s) => s,
        Err(e) => return e,
    };
    // a wait on a page that opens no run (a file that does not build, or a Program with no views) moves a clock
    // nothing reads, so it fails where it happens instead of answering ok (rB0VT2)
    if host.run.live().is_none() && host.run.bench().is_none() {
        return Status::error(
            NO_RUN,
            "there is no run to wait on: the file does not build, or holds no Program with views",
            "run `diagnostics` to see why; a `wait` moves the clock only for a run",
        );
    }
    if let Err(e) = host.advance(s) {
        return e;
    }
    rows.push(Row::At(run_t(host)));
    Status::Ok
}

/// The Timeline scrubber's move: the run pauses where it lands (scrubbing is looking), as the pane's `Seek` does.
fn seek(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let t = match seconds(cmd, "t") {
        Ok(t) => t,
        Err(e) => return e,
    };
    if host.run.timeline().is_none() {
        return Status::Note("the run has no timeline to seek (a demand run, or none)".into());
    }
    host.run.pause();
    let patches = host.run.seek(t);
    host.pane_frame(patches);
    rows.push(Row::At(run_t(host)));
    Status::Ok
}

/// `now at=<instant>`: the wall clock reads the instant from here on (`[host.headless]`).
fn now(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let text = cmd.get("at").unwrap_or("");
    let at = match wb_host::parse_instant(text) {
        Ok(at) => at,
        Err(message) => {
            return Status::error(
                UNRESOLVED,
                message,
                "write `at=2026-01-01T12:00:00Z`, or a zone as `-05:00`",
            );
        }
    };
    if !host.run.set_now(at) {
        return Status::Note("the place does not offer `host.date`: the clock stays at its fixed date".into());
    }
    rows.push(Row::Wall(at.text()));
    Status::Ok
}

/// The run's record, handed to the executable as a file to write: a Program's `RunRecord`, a workbench's
/// `WorkbenchRecord`, in the format `wb play --replay` and `wb bench play --replay` read.
fn record(host: &mut Host, cmd: &Command, rows: &mut Vec<Row>) -> Status {
    let path = cmd.get("file").unwrap_or("").to_owned();
    let text = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => l.record().file_text(),
        (None, Some(b)) => b.record().file_text(),
        (None, None) => {
            return Status::error(
                NO_RUN,
                "there is no run to record",
                "run `diagnostics` to see why the file did not open a run",
            );
        }
    };
    let text = match text {
        Ok(text) => text,
        Err(why) => {
            return Status::error(
                crate::files::CAP_CODE,
                format!("the record is not written: {why}"),
                "record a run that takes fewer or smaller files",
            );
        }
    };
    rows.push(Row::File {
        path,
        bytes: text.into_bytes(),
    });
    Status::Ok
}
