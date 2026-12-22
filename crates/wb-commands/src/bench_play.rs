//! `wb bench play`: a Program run from a scripted input log (`wb-run`'s `RunLog`), printed step by
//! step; its record written; a record replayed. All the run's decisions are `wb-run`'s; this reads
//! the arguments and the files, and prints.

use crate::bench::{findings_json, findings_text, plural, unreadable};
use crate::help;
use crate::play_args::{Args, parse_play_args, usage};
use crate::play_print::{
    Snapshot, at, clock_text, error_json, failure, hash_text, inputs_line, pushed_requests, snapshot, snapshot_json,
    snapshot_rows, unperformed_note,
};
use crate::{Exit, Host, Output};
use bench_check::Checked;
use bench_eval::{Budget, Program};
use wb_base::{Value, canonical, parse};
use wb_run::{
    Clock, EngineKind, EngineUse, Interval, LOG_FORMAT, Run, RunError, RunLog, RunOptions, RunRecord, Seconds, bisect,
    replay, replay_start,
};

/// The most steps one play runs and keeps rows for (`wb play`'s cap too): a clock with a huge `--until` is a run with no
/// end in sight, and a snapshot is kept for each step.
const MAX_STEPS: usize = 100_000;

pub(crate) fn read_json(host: &dyn Host, path: &str, what: &str, cmd: &str) -> Result<Value, Output> {
    let bytes = host.read_bytes(path).map_err(|e| {
        Output::fail(
            Exit::Target,
            format!("cannot read {what} `{path}`: {e}. Check the path, then run `{cmd}` again.\n"),
        )
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Output::fail(
            Exit::Target,
            format!("{what} `{path}` is not text: it should be JSON. See `{cmd} --help`.\n"),
        )
    })?;
    parse(&text).map_err(|_| {
        Output::fail(
            Exit::Target,
            format!("{what} `{path}` is not JSON. A log is one JSON object, `\"format\": \"{LOG_FORMAT}\"`; see `{cmd} --help` for its shape.\n"),
        )
    })
}

fn bad_shape(path: &str, what: &str, why: &str) -> Output {
    Output::fail(
        Exit::Target,
        format!("{what} `{path}` is not a run {what}: {why}. See `wb bench play --help` for the shape.\n"),
    )
}

fn start_remedy(code: &str, file: &str) -> String {
    match code {
        "N009" => "Name one of those with --program (or the log's \"program\").".to_string(),
        "N022" => {
            format!("`wb bench build {file}` shows why it does not build; a Program needs a `language` with `init`.")
        }
        _ => format!("Fix the language's `clock` or `init`; `wb bench build {file}` runs the same build."),
    }
}

pub(crate) fn play_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse_play_args(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    if a.help {
        return Output::ok(help::PLAY_HELP);
    }
    let file = a.file.unwrap_or_default();
    let text = match host.read_entry(file) {
        Ok(t) => t,
        Err(e) => return unreadable(file, &e, "play"),
    };
    // The log or record is read before the file is checked: a missing one is the quicker mistake.
    let doc = match a.replay.or(a.log) {
        Some(path) => match read_json(
            host,
            path,
            if a.replay.is_some() { "record" } else { "log" },
            "wb bench play",
        ) {
            Ok(v) => Some((path, v)),
            Err(o) => return o,
        },
        None => None,
    };
    let c = bench_check::check(file, &text, host);
    if !c.ok() {
        let stdout = if a.json {
            findings_json(&c, host, &text, false)
        } else {
            findings_text(&c, host, &text, file)
        };
        return Output {
            stdout,
            stderr: format!(
                "`{file}` does not check, so it does not play. Fix the findings above; `wb bench check {file}` shows them again.\n"
            ),
            exit: Exit::No,
        };
    }
    if let Some(rec_path) = a.replay {
        let (_, v) = doc.expect("read above");
        return match RunRecord::from_json(&v) {
            Ok(record) => replay_record(
                &c,
                file,
                &record,
                (a.engine.unwrap_or_default(), a.bisect),
                a.json,
                host,
            ),
            Err(why) => bad_shape(rec_path, "record", &why),
        };
    }
    let log = match doc {
        Some((path, v)) => match RunLog::from_json(&v) {
            Ok(l) => l,
            Err(why) => return bad_shape(path, "log", &why),
        },
        None => {
            let Some(program) = a.program else {
                let names = Program::build(&c, Budget::default())
                    .map(|b| b.program.programs().join(", "))
                    .unwrap_or_default();
                let held = if names.is_empty() {
                    String::new()
                } else {
                    format!(" The file's Programs: {names}.")
                };
                return usage(format!(
                    "with no log, name the Program to run with --program <name>.{held}"
                ));
            };
            RunLog {
                program: program.to_string(),
                seed: a.seed.unwrap_or(0),
                inputs: Vec::new(),
            }
        }
    };
    play(&c, file, &log, &a, host)
}

fn replay_record(
    c: &Checked,
    file: &str,
    record: &RunRecord,
    (engine, want_bisect): (EngineKind, bool),
    json: bool,
    host: &dyn Host,
) -> Output {
    let program = &record.log.program;
    let backend = match crate::c_backend(host, engine) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let options = RunOptions {
        engine,
        compiler: host.compiler().map(wb_run::CompilerRef),
        c: backend,
        ..RunOptions::default()
    };
    match replay(c, record, options) {
        Err(e) => failure(
            json,
            &e,
            &format!(
                "The record's log has an input this source refuses, so it cannot be replayed; play the log again with `wb bench play {file} <log.json>` to see which."
            ),
            None,
            Exit::No,
        ),
        Ok(r) => {
            let steps = r.run.hashes().len();
            let ran = r.run.engine().clone();
            let note = fallback_note(&ran);
            match r.diverged {
                None if json => {
                    let mut said = vec![
                        ("ok", Value::Bool(true)),
                        ("program", Value::string(program.clone())),
                        ("steps", Value::Number(steps as f64)),
                        ("diverged", Value::Null),
                    ];
                    if ran.reason.is_some() {
                        said.push(("engine", engine_json(&ran)));
                    }
                    let mut out = Output::ok(canonical(&Value::object(said)) + "\n");
                    out.stderr.push_str(&note);
                    out
                }
                None => Output::ok(format!(
                    "replayed {file}: Program `{program}`, {}, same state hashes (init and each kept hash: the record's `hashEvery` is `{}`)\n{note}",
                    plural(steps, "step"),
                    record.hash_every.as_str()
                )),
                Some(e) => {
                    let found = want_bisect
                        .then(|| r.interval.map(|i| bisect_note(c, record, engine, i, host)))
                        .map(|n| {
                            n.unwrap_or_else(|| {
                                (
                                    "nothing to bisect",
                                    Value::string("the difference is not in a step's state hash"),
                                )
                            })
                        });
                    match (json, found) {
                        (true, found) => {
                            let mut out = failure(true, &e, "", found.map(|(_, v)| ("bisect", v)), Exit::No);
                            out.stderr.push_str(&note);
                            out
                        }
                        (false, found) => Output::fail(
                            Exit::No,
                            format!(
                                "replay diverged: {}{}: {}. The source changed since the record was written, or the record was edited. If the change is intended, play the log again with --record to write a new record.\n{}{note}",
                                e.code,
                                at(&e),
                                e.message,
                                found.map_or(String::new(), |(_, v)| format!(
                                    "bisect: {}\n",
                                    v.as_str().unwrap_or_default()
                                ))
                            ),
                        ),
                    }
                }
            }
        }
    }
}

/// `--bisect`: reruns the interval per step on the engine asked for and on a reference (the tree walker, or the IR
/// interpreter when the tree walker is the one asked for), and says the first step they differ at. A sparse record
/// keeps no hash between its checkpoints, so one engine alone cannot name the step.
fn bisect_note(
    c: &Checked,
    record: &RunRecord,
    engine: EngineKind,
    interval: Interval,
    host: &dyn Host,
) -> (&'static str, Value) {
    let reference = if engine == EngineKind::Tree {
        EngineKind::Ir
    } else {
        EngineKind::Tree
    };
    let start = |engine| {
        let options = RunOptions {
            engine,
            compiler: host.compiler().map(wb_run::CompilerRef),
            // asked for before the replay that diverged, so it is there
            c: host.c_engine().ok(),
            ..RunOptions::default()
        };
        replay_start(c, record, options).map(|run| (run, record))
    };
    let after = interval.after.map_or("the start".to_string(), |t| t.text());
    let said = match (start(engine), start(reference)) {
        (Ok(a), Ok(b)) => match bisect(a, b, interval) {
            Ok(Some(d)) => format!(
                "`{}` and `{}` first differ at step {} (T {}): {} and {}. The interval was after {after} through {}.",
                engine.as_str(),
                reference.as_str(),
                d.index + 1,
                d.t.text(),
                wb_run::hex(&d.first),
                wb_run::hex(&d.second),
                interval.through.text()
            ),
            Ok(None) => format!(
                "`{}` and `{}` agree at every step after {after} through {}: the record's hash there comes from another build or source, or the record was edited.",
                engine.as_str(),
                reference.as_str(),
                interval.through.text()
            ),
            Err(e) => format!("the interval could not be rerun: {} {}", e.code, e.message),
        },
        (Err(e), _) | (_, Err(e)) => format!("the interval could not be rerun: {} {}", e.code, e.message),
    };
    ("bisect", Value::string(said))
}

fn play(c: &Checked, file: &str, log: &RunLog, a: &Args, host: &dyn Host) -> Output {
    let backend = match crate::c_backend(host, a.engine.unwrap_or_default()) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let mut run = match Run::start(
        c,
        &log.program,
        RunOptions {
            seed: log.seed,
            budget: Budget::default(),
            engine: a.engine.unwrap_or_default(),
            compiler: host.compiler().map(wb_run::CompilerRef),
            c: backend,
            hash_every: a.hash_every.unwrap_or_default(),
            ..RunOptions::default()
        },
    ) {
        Ok(r) => r,
        Err(e) => return failure(a.json, &e, &start_remedy(e.code, file), None, Exit::No),
    };
    for (i, input) in log.inputs.iter().enumerate() {
        if let Err(e) = run.input(input.clone()) {
            let what = format!(
                "input {i} (`{} {}` at {})",
                input.kind.as_str(),
                input.name,
                input.t.text()
            );
            let e = RunError {
                message: format!("{what}: {}", e.message),
                ..e
            };
            let remedy = match e.code {
                "N011" | "N012" | "N008" => format!("Fix the log entry. {}", inputs_line(&run)),
                _ => "Fix the log entry: stamps must come after the last instant run.".to_string(),
            };
            return failure(a.json, &e, &remedy, Some(("input", Value::Number(i as f64))), Exit::No);
        }
    }
    let until = a
        .until
        .or_else(|| log.inputs.iter().map(|i| i.t).max())
        .unwrap_or(Seconds::ZERO);
    let clock = run.clock();
    // A demand clock's instants all come from the log (a stamp, or a carry a millisecond after one
    // for records past a max), so with no --until it runs until none is due.
    let open_ended = a.until.is_none() && clock == Clock::Demand;
    let program = &log.program;
    let engine = run.engine().clone();
    let hash = run.init_hash();
    let init = match snapshot(&mut run, c, Some(&hash), 0) {
        Ok(s) => s,
        Err(e) => return failure(a.json, &e, "Fix the `text` hook.", None, Exit::No),
    };
    // (instant, applied inputs, what it left)
    let mut steps: Vec<(Seconds, Vec<usize>, Snapshot)> = Vec::new();
    let mut stopped: Option<RunError> = None;
    let mut capped = false;
    while let Some(t) = run.next_instant().filter(|t| open_ended || *t <= until) {
        if steps.len() >= MAX_STEPS {
            capped = true;
            break;
        }
        let emitted_from = run.emitted().len();
        let outcome = run.step().and_then(|_| {
            let h = run.hashes().last().cloned().expect("a step hashed");
            snapshot(&mut run, c, h.hash.as_ref(), emitted_from).map(|s| (h.inputs, s))
        });
        match outcome {
            Ok((inputs, s)) => steps.push((t, inputs, s)),
            Err(e) => {
                stopped = Some(e);
                break;
            }
        }
    }
    if stopped.is_none() && !capped {
        let _ = run.run_until(until.max(run.t()));
    }
    // Inputs the run stopped before are logged (and recorded) but never applied: say so.
    let unapplied = match a.until {
        Some(end) => log.inputs.iter().filter(|i| i.t > end).count(),
        None => 0,
    };
    let recorded = a.record.map(|path| {
        host.write_file(path, run.record().to_text().as_bytes())
            .map(|()| path)
            .map_err(|e| {
                Output::fail(
                    Exit::Target,
                    format!("cannot write the record `{path}`: {e}. Choose a writable path and run again.\n"),
                )
            })
    });
    let recorded = match recorded {
        Some(Ok(p)) => Some(p),
        Some(Err(o)) => return o,
        None => None,
    };
    let unperformed = unperformed_note(file, &pushed_requests(&run, ""));
    let count = run.hashes().len();
    let shown = if a.last { steps.len().saturating_sub(1) } else { 0 };
    let exit = if capped {
        Exit::Conflict
    } else if stopped.is_some() {
        Exit::No
    } else {
        Exit::Ok
    };
    if a.json {
        let step_docs = steps[shown..].iter().map(|(t, inputs, s)| {
            let mut f = vec![
                ("T", Value::string(t.text())),
                (
                    "inputs",
                    Value::Array(inputs.iter().map(|&i| Value::Number(i as f64)).collect()),
                ),
            ];
            f.extend(snapshot_json(s));
            Value::object(f)
        });
        let mut fields = vec![
            ("ok", Value::Bool(stopped.is_none() && !capped)),
            ("program", Value::string(program.clone())),
            ("seed", Value::Number(f64::from(log.seed))),
            ("clock", Value::string(clock_text(clock))),
            ("engine", engine_json(&engine)),
            ("init", Value::object(snapshot_json(&init))),
            ("steps", Value::Array(step_docs.collect())),
            ("stepCount", Value::Number(count as f64)),
            ("T", Value::string(run.t().text())),
            ("stopped", stopped.as_ref().map_or(Value::Null, |e| error_json(e, None))),
            ("recorded", recorded.map_or(Value::Null, Value::string)),
        ];
        if capped {
            fields.push(("capped", Value::Bool(true)));
        }
        if unapplied > 0 {
            fields.push(("unapplied", Value::Number(unapplied as f64)));
        }
        let doc = Value::object(fields);
        return Output {
            stdout: canonical(&doc) + "\n",
            stderr: unperformed,
            exit,
        };
    }
    let mut s = format!(
        "play {file}: Program `{program}`, clock {}, seed {}, engine {}\n",
        clock_text(clock),
        log.seed,
        engine.used.as_str()
    );
    s.push_str(&fallback_note(&engine));
    s.push_str(&format!("init  hash {}\n{}", hash_text(&init), snapshot_rows(&init)));
    if shown > 0 {
        s.push_str(&format!("... {} earlier steps not shown (--last)\n", shown));
    }
    for (t, inputs, snap) in &steps[shown..] {
        let ins = if inputs.is_empty() {
            "none".to_string()
        } else {
            inputs.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
        };
        s.push_str(&format!(
            "@ {}  hash {}  inputs {ins}\n{}",
            t.text(),
            hash_text(snap),
            snapshot_rows(snap)
        ));
    }
    if stopped.is_none() && !capped {
        s.push_str(&format!("ran to {}: {}\n", run.t().text(), plural(count, "step")));
    }
    if unapplied > 0 {
        s.push_str(&format!(
            "note: {} stamped after --until {} was not applied (a record keeps it)\n",
            plural(unapplied, "input"),
            until.text()
        ));
    }
    s.push_str(&unperformed);
    if let Some(p) = recorded {
        s.push_str(&format!("wrote {p}\n"));
    }
    let mut stderr = stopped.map_or(String::new(), |e| {
        format!(
            "{}{}: {}. The run stopped there and nothing later ran; fix the hook, and read the rows above for the state before it.\n",
            e.code,
            at(&e),
            e.message
        )
    });
    if capped {
        stderr.push_str(&format!(
            "stopped after {} at {}: the run had more instants due. Pass a smaller --until <T>, or look for a loop whose values never settle.\n",
            plural(MAX_STEPS, "step"),
            run.t().text()
        ));
    }
    Output {
        stdout: s,
        stderr,
        exit,
    }
}

/// The engine a run asked for and the one its build runs on, and why they differ.
/// The line that says a run is not on the engine asked for, empty when it is.
fn fallback_note(engine: &EngineUse) -> String {
    engine.reason.as_ref().map_or(String::new(), |why| {
        format!(
            "note: asked for {}, ran on {}: {why}\n",
            engine.requested.as_str(),
            engine.used.as_str()
        )
    })
}

fn engine_json(e: &EngineUse) -> Value {
    Value::object([
        ("requested", Value::string(e.requested.as_str())),
        ("used", Value::string(e.used.as_str())),
        ("reason", e.reason.clone().map_or(Value::Null, Value::string)),
    ])
}
