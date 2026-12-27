//! The run's log as the editor core keeps it (design61, question 2): the log, not the record, so a fresh run worker can
//! replay it after a watchdog's loss. Entry 0 is the text the run opened on; each logged input follows. A rebuild entry
//! carries an edit against the text in force before it, so a Grip's preview costs tens of bytes, not the whole file.
//! `LogEntry.value` is canonical JSON: `{"T": "<n>/<d>", "value": ...}`, or `{"T": ..., "edit": {start, del, insert}}`
//! for a rebuild (byte offsets of the text before it); `stamp` is T in milliseconds, for a reader.

use crate::model::diff;
use wb_abi::LogEntry;
use wb_base::{Value, canonical, parse};
use wb_run::{Input, InputKind, Phase, Seconds, Told};

/// What a `LogEntry` is (`LogEntry.kind`).
pub mod log_kind {
    /// The text the run opened on: `name` the file, `value` the text as a JSON string.
    pub const START: u32 = 0;
    pub const EVENT: u32 = 1;
    pub const VALUE: u32 = 2;
    pub const PARAM: u32 = 3;
    pub const REBUILD: u32 = 4;
    pub const FRAME: u32 = 5;
    /// Read back from a record only: the page rebuilds where an app logs a target.
    pub const TARGET: u32 = 6;
    /// A request handed to a performer (`handed.rs`), kept beside the log and never replayed.
    pub const HANDED: u32 = 7;
    /// In a tail: a branch left the history after an instant, and what was handed over after it is forgotten.
    pub const FORGET: u32 = 8;
    /// The destinations a file's run may call, kept beside the log for a worker that has no run of that file.
    pub const ALLOWED: u32 = 9;
    /// The writes a file's runs handed over, kept beside the log so that a restarted run does not repeat them
    /// (`writes.rs`).
    pub const WRITES: u32 = 10;
    /// In a tail: a run held a write back.
    pub const HELD_BACK: u32 = 11;
    /// In a tail: a person started the run anew, and a file's writes are forgotten.
    pub const FORGET_WRITES: u32 = 12;
    /// The requests counted against each destination's limit, kept beside the log (`counts.rs`).
    pub const COUNTS: u32 = 13;
    /// In a tail: a request was counted, or the clock was found set back.
    pub const COUNTED: u32 = 14;
    /// In a tail: the page says a write handed over never left it, and it is taken off the tally.
    pub const NEVER_LEFT: u32 = 15;
}

fn kind_of(k: InputKind) -> u32 {
    match k {
        InputKind::Event => log_kind::EVENT,
        InputKind::Value => log_kind::VALUE,
        InputKind::Param => log_kind::PARAM,
        InputKind::Rebuild => log_kind::REBUILD,
        InputKind::Frame => log_kind::FRAME,
        InputKind::Target => log_kind::TARGET,
    }
}

/// What the entry that opens a run's log says.
#[derive(Debug)]
pub struct Start {
    pub name: String,
    pub text: String,
    /// The destinations the run may call (`[host.destination]`): none where the entry names none, as one written before it
    /// carried them.
    pub destinations: Vec<Value>,
    /// Tells the run from the ones before it in the editor core's memory of what was handed to a performer.
    pub run: u32,
    /// The Program of the file the run plays, where the entry names one.
    pub program: Option<String>,
    /// The `RunJob::opens` of the job that started the run.
    pub opens: u32,
}

/// The entry that opens a run's log. Its value is the text alone for a run with no destinations, and else an object, so
/// that the list lives as long as the log does.
pub fn start_entry(name: &str, text: &str, destinations: &[Value], run: u32, program: &str, opens: u32) -> LogEntry {
    let value = if destinations.is_empty() && opens == 0 {
        Value::string(text)
    } else {
        Value::object([
            ("text", Value::string(text)),
            ("endpoints", Value::Array(destinations.to_vec())),
            ("run", Value::Number(f64::from(run))),
            ("program", Value::string(program)),
            ("opens", Value::Number(f64::from(opens))),
        ])
    };
    LogEntry {
        stamp: 0,
        kind: log_kind::START,
        name: name.to_owned(),
        value: canonical(&value),
    }
}

/// The entry that says which destinations the run of file `name` may call (none is a list too).
pub fn allowed_entry(name: &str, destinations: &[Value]) -> LogEntry {
    LogEntry {
        stamp: 0,
        kind: log_kind::ALLOWED,
        name: name.to_owned(),
        value: canonical(&Value::Array(destinations.to_vec())),
    }
}

/// The list an `ALLOWED` entry holds.
pub fn allowed_of(e: &LogEntry) -> Option<Vec<Value>> {
    if e.kind != log_kind::ALLOWED {
        return None;
    }
    Some(parse(&e.value).ok()?.as_array()?.to_vec())
}

/// What a `START` entry says.
pub fn start_of(e: &LogEntry) -> Option<Start> {
    if e.kind != log_kind::START {
        return None;
    }
    let value = parse(&e.value).ok()?;
    let (text, destinations, run) = match value.as_str() {
        Some(text) => (text.to_owned(), Vec::new(), 0),
        None => (
            value.get("text")?.as_str()?.to_owned(),
            value.get("endpoints")?.as_array()?.to_vec(),
            value.get("run").and_then(Value::as_f64).unwrap_or(0.0) as u32,
        ),
    };
    Some(Start {
        name: e.name.clone(),
        text,
        destinations,
        run,
        program: value
            .get("program")
            .and_then(Value::as_str)
            .filter(|p| !p.is_empty())
            .map(str::to_owned),
        opens: value.get("opens").and_then(Value::as_f64).unwrap_or(0.0) as u32,
    })
}

/// An entry's JSON fields: a commit writes no `phase`.
fn fields(base: [(&'static str, Value); 2], phase: Phase) -> Vec<(&'static str, Value)> {
    let mut f = base.to_vec();
    if phase != Phase::Commit {
        f.push(("phase", Value::string(phase.as_str())));
    }
    f
}

/// The field an entry marks `told` with.
fn told_field(told: Told) -> Option<&'static str> {
    match told {
        Told::First => None,
        Told::Unsent => Some(UNSENT),
        Told::Again => Some(AGAIN),
    }
}

const UNSENT: &str = "unsent";
const AGAIN: &str = "again";

/// What an entry's value, read, marks its input as.
pub(crate) fn told_of(entry: &Value) -> Told {
    let marked = |key| matches!(entry.get(key), Some(Value::Bool(true)));
    if marked(UNSENT) {
        Told::Unsent
    } else if marked(AGAIN) {
        Told::Again
    } else {
        Told::First
    }
}

/// `input` as an entry; a rebuild is an edit against `text`, which then becomes the rebuild's text.
pub fn entry_of(input: &Input, text: &mut String) -> LogEntry {
    let t = ("T", Value::string(input.t.text()));
    let value = match (input.kind, input.rebuild_source()) {
        (InputKind::Rebuild, Some(new)) => {
            let new: &str = &new;
            let (start, old_end, new_end) = diff(text, new, 0);
            let edit = Value::object([
                ("start", Value::Number(start as f64)),
                ("del", Value::Number((old_end - start) as f64)),
                ("insert", Value::string(&new[start..new_end])),
            ]);
            *text = new.to_owned();
            Value::object(fields([t, ("edit", edit)], input.phase))
        }
        _ => {
            let json = input.json_value().into_owned();
            // a file is logged by its blob's hash: the entry carries the bytes, for a run worker that holds none
            let blobs = wb_run::blobs::of_value(&json);
            let mut f = fields([t, ("value", json)], input.phase);
            f.extend(blobs.map(|b| ("blobs", b)));
            f.extend(told_field(input.told).map(|k| (k, Value::Bool(true))));
            Value::object(f)
        }
    };
    LogEntry {
        stamp: (input.t.as_f64() * 1000.0).round().max(0.0) as u64,
        kind: kind_of(input.kind),
        name: input.name.clone(),
        value: canonical(&value),
    }
}

/// The input an entry holds; a rebuild's edit is applied to `text`, which then becomes the rebuild's text. An entry that
/// does not read (or an edit off `text`) is the message.
pub fn input_of(e: &LogEntry, text: &mut String) -> Result<Input, String> {
    let j = parse(&e.value).map_err(|_| "a log entry is not JSON".to_string())?;
    let t = j
        .get("T")
        .and_then(Value::as_str)
        .and_then(Seconds::parse)
        .ok_or("a log entry has no T")?;
    wb_run::blobs::read_json(j.get("blobs"))?;
    let value = || j.get("value").cloned().unwrap_or(Value::Null);
    // the record's own reader refuses a phase that is neither one
    let phase = match j.get("phase") {
        None | Some(Value::Null) => Phase::default(),
        Some(p) => p
            .as_str()
            .and_then(Phase::parse)
            .ok_or("a log entry's phase is neither commit nor preview")?,
    };
    let kind = match e.kind {
        log_kind::EVENT => InputKind::Event,
        log_kind::VALUE => InputKind::Value,
        log_kind::PARAM => InputKind::Param,
        log_kind::FRAME => InputKind::Frame,
        log_kind::TARGET => InputKind::Target,
        log_kind::REBUILD => {
            let edit = j.get("edit").ok_or("a rebuild entry has no edit")?;
            let num = |k: &str| edit.get(k).and_then(Value::as_f64).map(|x| x as usize);
            let (Some(start), Some(del), Some(insert)) =
                (num("start"), num("del"), edit.get("insert").and_then(Value::as_str))
            else {
                return Err("a rebuild entry's edit does not read".into());
            };
            let end = start.checked_add(del).filter(|&end| end <= text.len());
            let (Some(end), true) = (end, text.is_char_boundary(start)) else {
                return Err("a rebuild entry's edit is off the text".into());
            };
            if !text.is_char_boundary(end) {
                return Err("a rebuild entry's edit is off the text".into());
            }
            text.replace_range(start..end, insert);
            return Ok(Input::rebuild_in(t, &e.name, text).with_phase(phase));
        }
        _ => return Err(format!("a log entry of kind {} is not an input", e.kind)),
    };
    Ok(Input {
        t,
        kind,
        name: e.name.clone(),
        payload: wb_run::Payload::Value(value()),
        phase,
        replayed: Vec::new(),
        told: told_of(&j),
    })
}

/// The text in force after `entries` (a log without its `START`) replay on `start`: only the rebuild entries are read.
/// An entry that does not read ends the walk where the replay would end.
pub fn last_text(entries: &std::collections::VecDeque<LogEntry>, start: &str) -> String {
    let mut text = start.to_owned();
    for e in entries.iter().filter(|e| e.kind == log_kind::REBUILD) {
        if input_of(e, &mut text).is_err() {
            break;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rebuild entry carries the version of the package files it was built against (its name): reading it back
    /// keeps it, so a recovered run builds the text against the same files.
    #[test]
    fn a_rebuild_entry_keeps_its_package_version_through_the_log() {
        let mut text = String::from("bench 1\n");
        let at = Seconds::parse("1").expect("a time");
        let input = Input::rebuild_in(at, "files-abc", "bench 1\nlet x = 1\n");
        let e = entry_of(&input, &mut text);
        assert_eq!(e.name, "files-abc");
        let mut base = String::from("bench 1\n");
        let back = input_of(&e, &mut base).expect("reads");
        assert_eq!(back.name, "files-abc");
        let old = entry_of(
            &Input::rebuild(at, "bench 1\nlet y = 2\n"),
            &mut String::from("bench 1\n"),
        );
        let mut base = String::from("bench 1\n");
        assert_eq!(input_of(&old, &mut base).expect("reads").name, "");
    }

    /// A preview's phase goes through the log the run worker's host keeps, so a recovered run counts as it did; an entry
    /// written without one is a commit.
    #[test]
    fn a_previews_phase_goes_through_the_log_and_an_entry_without_one_is_a_commit() {
        let at = Seconds::parse("1").expect("a time");
        let preview = Input::param(at, "x", Value::Number(2.0)).with_phase(Phase::Preview);
        let e = entry_of(&preview, &mut String::new());
        assert!(e.value.contains("preview"), "{}", e.value);
        assert_eq!(input_of(&e, &mut String::new()).expect("reads"), preview);
        let mut text = String::from("bench 1\n");
        let rebuild = Input::rebuild(at, "bench 1\nlet x = 1\n").with_phase(Phase::Preview);
        let e = entry_of(&rebuild, &mut text);
        let back = input_of(&e, &mut String::from("bench 1\n")).expect("reads");
        assert_eq!(back.phase, Phase::Preview);
        let commit = entry_of(&Input::param(at, "x", Value::Number(2.0)), &mut String::new());
        assert!(!commit.value.contains("phase"), "{}", commit.value);
        assert_eq!(
            input_of(&commit, &mut String::new()).expect("reads").phase,
            Phase::Commit
        );
    }

    /// An entry with a phase that is no phase does not read, as the record's reader refuses it.
    #[test]
    fn an_entry_with_an_unknown_phase_is_refused() {
        let at = Seconds::parse("1").expect("a time");
        let mut e = entry_of(&Input::param(at, "x", Value::Number(2.0)), &mut String::new());
        e.value = e.value.replacen('}', r#","phase":"draft"}"#, 1);
        let err = input_of(&e, &mut String::new()).expect_err("refused");
        assert!(err.contains("phase"), "{err}");
    }

    /// The record's reader (`Input::from_json`) takes a null phase as none: an entry that says null reads as a commit
    /// there and so must here, or a log one reader accepts stops the replay in the other.
    #[test]
    fn an_entry_with_a_null_phase_reads_as_a_commit_as_the_records_reader_does() {
        let at = Seconds::parse("1").expect("a time");
        let mut e = entry_of(&Input::param(at, "x", Value::Number(2.0)), &mut String::new());
        e.value = e.value.replacen('}', r#","phase":null}"#, 1);
        assert_eq!(input_of(&e, &mut String::new()).expect("reads").phase, Phase::Commit);
        e.value = e.value.replace("null", "3");
        assert!(input_of(&e, &mut String::new()).is_err(), "a number is no phase");
    }

    /// The mark of a write never handed over goes through the kept log, so that a recovery's replay, which logs the
    /// inputs it read, keeps it (`[host.outcome]`).
    #[test]
    fn an_outcome_of_a_write_never_handed_over_keeps_its_mark_through_the_log() {
        let at = Seconds::parse("1").expect("a time");
        let mut input = Input::event(at, "got", Value::Null);
        for told in [Told::Unsent, Told::Again, Told::First] {
            input.told = told;
            let e = entry_of(&input, &mut String::new());
            assert_eq!(e.value.contains("unsent"), told == Told::Unsent, "{}", e.value);
            assert_eq!(e.value.contains("again"), told == Told::Again, "{}", e.value);
            assert_eq!(input_of(&e, &mut String::new()).expect("reads"), input);
        }
    }

    /// A picked file is logged by its blob's hash, and the run worker that replays the log after a loss holds no blob:
    /// the entry carries the bytes, and reading it holds them (`[host.blob]`: a record stores every blob it names).
    #[test]
    fn an_entry_that_names_a_blob_carries_it_to_a_worker_that_holds_none() {
        let (hash, size) = bench_rt::blob::put(b"carried in the log".to_vec());
        let value = Value::object([(
            "blob",
            Value::object([
                ("size", Value::Number(size as f64)),
                ("hash", Value::string(hash.clone())),
            ]),
        )]);
        let at = Seconds::parse("1").expect("a time");
        let e = entry_of(&Input::event(at, "files", value.clone()), &mut String::new());
        assert!(e.value.contains("blobs"), "{}", e.value);
        let back = input_of(&e, &mut String::new())
            .expect("reads")
            .json_value()
            .into_owned();
        assert_eq!(canonical(&back), canonical(&value));

        // an entry whose bytes this process never held: reading it holds them
        let bytes = b"only in the entry".to_vec();
        let other = wb_base::sha256_hex(&bytes);
        assert!(!bench_rt::blob::holds(&other));
        let e = LogEntry {
            stamp: 1000,
            kind: log_kind::EVENT,
            name: "files".into(),
            value: format!(
                r#"{{"T":"1","blobs":{{"{other}":"{}"}},"value":{{}}}}"#,
                wb_base::base64::encode(&bytes)
            ),
        };
        input_of(&e, &mut String::new()).expect("reads");
        assert!(bench_rt::blob::holds(&other));
    }
}
