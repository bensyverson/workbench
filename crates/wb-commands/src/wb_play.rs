//! `wb play`: a workbench run from a scripted input log (`wb-run`'s `RunLog`, its inputs addressed
//! `<part>.<input>` or `<slider>`), printed instant by instant; its record written; a record
//! replayed. Every decision about the run is `wb-run`'s; this reads the arguments and files, and prints.

use crate::bench::plural;
use crate::bench_play::read_json;
use crate::help;
use crate::play_print::{Snapshot, at, error_json, failure, pushed_requests, unperformed_note};
use crate::record_files::{Overlay, missing_version};
use crate::wb_args::{Args, Verb, parse};
use crate::wb_file::{Pick, compose_file, file_warnings, finding_rows, load, refused};
use crate::wb_play_rows::{part_json, part_rows, snapshot};
use crate::{Exit, Host, Output};
use bench_check::Checked;
use wb_base::{Value, canonical};
use wb_run::{
    Composed, EngineUse, Input, RunError, RunLog, RunOptions, Seconds, WorkbenchRecord, WorkbenchRun, replay_workbench,
    replay_workbench_source,
};

/// Instants one play prints at most: a delayed loop that never settles, or a frame clock run for
/// hours, ends in exit 3 and a way to a shorter run instead of a flood.
const MAX_INSTANTS: usize = 100_000;

fn bad_shape(path: &str, what: &str, why: &str) -> Output {
    Output::fail(
        Exit::Target,
        format!("{what} `{path}` is not a run {what}: {why}. See `wb play --help` for the shape.\n"),
    )
}

/// What a log's input addresses, for the remedy of a refused one.
fn inputs_line(composed: &Composed) -> String {
    let parts: Vec<&str> = composed.parts.iter().map(|p| p.name.as_str()).collect();
    let sliders: Vec<&str> = composed.params.iter().map(|p| p.name.as_str()).collect();
    format!(
        "An input is addressed `<part>.<input>` (the parts: {}); a slider by its name (the sliders: {}).",
        parts.join(", "),
        if sliders.is_empty() {
            "none".to_string()
        } else {
            sliders.join(", ")
        }
    )
}

/// Where each part ran against where it was asked to: the engine word (or `a=tree, b=ir` when
/// they differ), a `note:` row for each part that fell back, and the same as JSON rows.
struct EngineReport {
    word: String,
    notes: Vec<String>,
    fallbacks: Vec<Value>,
}

fn engines(run: &WorkbenchRun) -> EngineReport {
    let uses: Vec<(&str, &EngineUse)> = run
        .part_names()
        .iter()
        .filter_map(|n| run.part(n).map(|p| (n.as_str(), p.engine())))
        .collect();
    engine_report(&uses)
}

fn engine_report(uses: &[(&str, &EngineUse)]) -> EngineReport {
    let first = uses.first().map(|(_, e)| e.used.as_str()).unwrap_or("tree");
    let word = if uses.iter().all(|(_, e)| e.used.as_str() == first) {
        first.to_string()
    } else {
        uses.iter()
            .map(|(n, e)| format!("{n}={}", e.used.as_str()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let fell_back = || {
        uses.iter()
            .filter_map(|(n, e)| e.reason.as_ref().map(|why| (*n, *e, why)))
    };
    let notes = fell_back()
        .map(|(n, e, why)| {
            format!(
                "note: part `{n}` asked for {}, ran on {}: {why}\n",
                e.requested.as_str(),
                e.used.as_str()
            )
        })
        .collect();
    let fallbacks = fell_back()
        .map(|(n, e, why)| {
            Value::object([
                ("part", Value::string(n)),
                ("requested", Value::string(e.requested.as_str())),
                ("used", Value::string(e.used.as_str())),
                ("reason", Value::string(why.clone())),
            ])
        })
        .collect();
    EngineReport { word, notes, fallbacks }
}

pub(crate) fn play_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse(Verb::Play, args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    if a.help {
        return Output::ok(help::WB_PLAY_HELP);
    }
    let file = a.file.unwrap_or_default();
    let loaded = match load(Verb::Play, file, a.json, host) {
        Ok(l) => l,
        Err(o) => return o,
    };
    // The log or record is read before the workbench is composed: a missing one is the quicker mistake.
    let doc = match a.replay.or(a.log) {
        Some(path) => match read_json(host, path, if a.replay.is_some() { "record" } else { "log" }, "wb play") {
            Ok(v) => Some((path, v)),
            Err(o) => return o,
        },
        None => None,
    };
    // What the data names: a record its workbench and seed, a log its workbench, seed and inputs.
    let mut record: Option<WorkbenchRecord> = None;
    let mut log: Option<RunLog> = None;
    if let Some((path, v)) = &doc {
        if a.replay.is_some() {
            match WorkbenchRecord::from_json(v) {
                Ok(r) => record = Some(r),
                Err(why) => return bad_shape(path, "record", &why),
            }
        } else {
            match RunLog::from_json(v) {
                Ok(l) => log = Some(l),
                Err(why) => return bad_shape(path, "log", &why),
            }
        }
    }
    let pick = match (&record, &log) {
        (Some(r), _) => Pick::Exactly(&r.workbench),
        (_, Some(l)) => Pick::Exactly(&l.program),
        _ => Pick::One(a.workbench),
    };
    let composed = match compose_file(Verb::Play, file, &loaded, pick, a.json, host) {
        Ok(c) => c,
        Err(o) => return o,
    };
    let (name, composition) = composed.workbenches.first().expect("one workbench picked");
    let Some(rec) = &composition.record else {
        return refused(Verb::Play, file, name, &loaded, &composed, host);
    };
    let c = &loaded.checked;
    if let Some(record) = &record {
        return replay_record(
            c,
            file,
            rec,
            record,
            (a.engine.unwrap_or_default(), a.bisect),
            a.json,
            host,
        );
    }
    let log = log.unwrap_or_else(|| RunLog {
        program: name.clone(),
        seed: a.seed.unwrap_or(0),
        inputs: Vec::new(),
    });
    // The warnings the file and its composition carry are findings worth seeing, ahead of the run.
    let (findings, _, _) = finding_rows(
        c,
        host,
        &loaded.text,
        composition,
        &composed.warnings,
        &file_warnings(c),
    );
    play(c, file, (rec, &composition.first), &log, &a, host, &findings)
}

fn replay_record(
    c: &Checked,
    file: &str,
    rec: &Composed,
    record: &WorkbenchRecord,
    (engine, want_bisect): (wb_run::EngineKind, bool),
    json: bool,
    host: &dyn Host,
) -> Output {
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
    let name = &record.workbench;
    if let Some(i) = missing_version(&record.inputs, &record.versions) {
        let e = RunError {
            code: wb_run::codes::N005,
            message: format!(
                "the record's rebuild at {} is of package files (version `{}`), and the record holds no text for them",
                i.t.text(),
                i.name
            ),
            t: Some(i.t),
            at: None,
        };
        let remedy = format!(
            "The record was written before records carried the package files they rebuild on: write it again (`record file=` in `wb run {file}`), or play its log with `wb play {file} <log.json>`."
        );
        return failure(json, &e, &remedy, None, Exit::No);
    }
    // Each version of the package files a rebuild names: the folder's files with the record's texts over them.
    let overlays: Vec<Overlay> = record.versions.iter().map(|v| Overlay::new(host, v)).collect();
    let versions: Vec<(&str, &dyn bench_check::SourceProvider)> = record
        .versions
        .iter()
        .zip(&overlays)
        .map(|(v, o)| (v.version.as_str(), o as &dyn bench_check::SourceProvider))
        .collect();
    // A record that holds an edit of the text (a rebuild: a slider's release, a literal set at T, an edit of a package
    // file) is replayed from the source, composing each rebuilt text again; one with none replays on the composition in
    // hand.
    let replayed = if record.inputs.iter().any(|i| i.kind == wb_run::InputKind::Rebuild) {
        let entry = c.file(bench_check::FileId(0)).text.as_str();
        let source = versions
            .iter()
            .fold(wb_run::Source::new(host, file, entry), |s, (v, p)| {
                s.with_version(v, *p)
            });
        let compose = |version: &str, text: &str| {
            let files = versions.iter().find(|(v, _)| *v == version).map(|(_, p)| *p);
            compose_rebuilt(file, name, version, text, files.unwrap_or(host))
        };
        replay_workbench_source(&source, rec, record, options, &compose)
    } else {
        replay_workbench(c, rec, record, options)
    };
    match replayed {
        Err(e) => failure(
            json,
            &e,
            &format!(
                "The record's log has an input this source refuses, so it cannot be replayed; play the log again with `wb play {file} <log.json>` to see which."
            ),
            None,
            Exit::No,
        ),
        Ok(r) => {
            let instants = r.run.hashes().len();
            // The replay is faithful to a run in which a part trapped: it stops at the same place.
            // That is still a match (exit 0), but the reader must be told the part is stopped.
            let stopped = r.run.stopped();
            let EngineReport { notes, fallbacks, .. } = engines(&r.run);
            let fell_back = notes.concat();
            let mut out = match r.diverged {
                None if json => Output::ok(
                    canonical(&Value::object([
                        ("ok", Value::Bool(true)),
                        ("workbench", Value::string(name.clone())),
                        ("instants", Value::Number(instants as f64)),
                        ("diverged", Value::Null),
                        ("fallbacks", Value::Array(fallbacks)),
                        (
                            "stopped",
                            Value::Array(
                                stopped
                                    .iter()
                                    .map(|(p, e)| error_json(e, Some(("part", Value::string(p.clone())))))
                                    .collect(),
                            ),
                        ),
                    ])) + "\n",
                ),
                None => {
                    let mut s = format!(
                        "replayed {file}: workbench `{name}`, {}, same part hashes (each part's init and each instant)\n",
                        plural(instants, "instant")
                    );
                    for n in &notes {
                        s.push_str(n);
                    }
                    for (part, e) in &stopped {
                        s.push_str(&format!(
                            "part `{part}` stopped: {}{}: {}. The recorded run stopped it at the same place; the replay matches it.\n",
                            e.code,
                            at(e),
                            e.message
                        ));
                    }
                    Output::ok(s)
                }
                Some(e) => {
                    let found = want_bisect.then(|| match &r.interval {
                        Some(i) if record.inputs.iter().any(|x| x.kind == wb_run::InputKind::Rebuild) => format!(
                            "a record with a rebuild is not bisected (the interval is part `{}`, instants {} to {})",
                            i.part, i.first, i.last
                        ),
                        Some(i) => bisect_note(c, rec, record, engine, i, host),
                        None => "the difference is not in a part's state hash".to_string(),
                    });
                    if json {
                        let mut out = failure(true, &e, "", found.map(|v| ("bisect", Value::string(v))), Exit::No);
                        out.stderr.push_str(&fell_back);
                        return out;
                    }
                    Output::fail(
                        Exit::No,
                        format!(
                            "replay diverged: {}{}: {}. The source changed since the record was written, or the record was edited. If the change is intended, play the log again with --record to write a new record.\n{}",
                            e.code,
                            at(&e),
                            e.message,
                            found.map_or(String::new(), |v| format!("bisect: {v}\n"))
                        ),
                    )
                }
            };
            // a diverged replay may be the engine that stood in, so it is named there too
            if !out.stdout.contains(&fell_back) {
                out.stderr.push_str(&fell_back);
            }
            out
        }
    }
}

/// `--bisect`: reruns the interval per step on the engine asked for and on a reference (the tree walker, or the IR
/// interpreter when the tree walker is the one asked for), and says the first instant they differ at. A sparse record
/// keeps no hash between its checkpoints, so one engine alone cannot name the step.
fn bisect_note(
    c: &Checked,
    rec: &Composed,
    record: &WorkbenchRecord,
    engine: wb_run::EngineKind,
    interval: &wb_run::WorkbenchInterval,
    host: &dyn Host,
) -> String {
    let reference = if engine == wb_run::EngineKind::Tree {
        wb_run::EngineKind::Ir
    } else {
        wb_run::EngineKind::Tree
    };
    let start = |engine| {
        let options = RunOptions {
            engine,
            compiler: host.compiler().map(wb_run::CompilerRef),
            // asked for before the replay that diverged, so it is there
            c: host.c_engine().ok(),
            ..RunOptions::default()
        };
        wb_run::replay_workbench_start(c, rec, record, options).map(|run| (run, record))
    };
    let after = interval.after.map_or("the start".to_string(), |t| t.text());
    match (start(engine), start(reference)) {
        (Ok(a), Ok(b)) => match wb_run::bisect_workbench(a, b, None, interval) {
            Ok(Some(d)) => format!(
                "`{}` and `{}` first differ at instant {} (T {}) in part `{}`. The interval was after {after} through {}.",
                engine.as_str(),
                reference.as_str(),
                d.instant + 1,
                d.t.text(),
                d.part,
                interval.through.text()
            ),
            Ok(None) => format!(
                "`{}` and `{}` agree at every step of part `{}` after {after} through {}: the record's hash there comes from another build or source, or the record was edited.",
                engine.as_str(),
                reference.as_str(),
                interval.part,
                interval.through.text()
            ),
            Err(e) => format!("the interval could not be rerun: {} {}", e.code, e.message),
        },
        (Err(e), _) | (_, Err(e)) => format!("the interval could not be rerun: {} {}", e.code, e.message),
    }
}

/// The composition of workbench `name` of `file` on the text a rebuild of the record put in force, checked against
/// `files` (the version of the package files the rebuild names, or the folder's own), for the replay to rebuild on.
fn compose_rebuilt(
    file: &str,
    name: &str,
    version: &str,
    text: &str,
    files: &dyn bench_check::SourceProvider,
) -> Result<wb_run::Composed, wb_run::RunError> {
    let fail = |message: String| wb_run::RunError {
        code: wb_run::codes::N005,
        message,
        t: None,
        at: None,
    };
    let on = if version.is_empty() {
        String::new()
    } else {
        format!(" on package files version `{version}`")
    };
    let ck = bench_check::check(file, text, files);
    let mut built = bench_eval::Program::build(&ck, bench_eval::Budget::default())
        .map_err(|_| fail(format!("the rebuilt text does not build{on}")))?;
    wb_workbench::compose(&ck, &mut built.program, name)
        .record
        .ok_or_else(|| fail(format!("the rebuilt text does not compose workbench `{name}`{on}")))
}

/// One instant that stepped: its stamp and what each stepped part left.
type Instant = (Seconds, Vec<(String, Snapshot)>);

/// Plays `log` on the composed record `rec` of `c`, each part starting on its state in `first` (the composition's).
fn play(
    c: &Checked,
    file: &str,
    (rec, first): (&Composed, &wb_run::FirstStates),
    log: &RunLog,
    a: &Args,
    host: &dyn Host,
    findings: &str,
) -> Output {
    let backend = match crate::c_backend(host, a.engine.unwrap_or_default()) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let options = RunOptions {
        seed: log.seed,
        engine: a.engine.unwrap_or_default(),
        compiler: host.compiler().map(wb_run::CompilerRef),
        c: backend,
        hash_every: a.hash_every.unwrap_or_default(),
        ..RunOptions::default()
    };
    // each part starts on the state composing it evaluated, so `init` is evaluated once
    let mut run = match WorkbenchRun::start_from(c, rec, first, options) {
        Ok(r) => r,
        Err(e) => {
            let remedy = format!("`wb check {file}` shows the composition; a part must start on its own.");
            return failure(a.json, &e, &remedy, None, Exit::No);
        }
    };
    for (i, input) in log.inputs.iter().enumerate() {
        if let Err(e) = run.input(input.clone()) {
            return refused_input(a.json, i, input, e, rec);
        }
    }
    let until = a
        .until
        .or_else(|| log.inputs.iter().map(|i| i.t).max())
        .unwrap_or(Seconds::ZERO);
    // With no part on a clock, every instant comes from the log or a wire; run until none is due.
    let open_ended = a.until.is_none() && rec.parts.iter().all(|p| p.clock == "demand");
    let names: Vec<String> = run.part_names().to_vec();
    let EngineReport {
        word: engine,
        notes: engine_notes,
        fallbacks,
    } = engines(&run);
    let mut init: Vec<(String, Snapshot)> = Vec::new();
    for (part, hash) in run.init_hashes() {
        match snapshot(&mut run, c, &part, Some(&hash), 0) {
            Ok(s) => init.push((part, s)),
            Err(e) => return failure(a.json, &e, &format!("Fix part `{part}`'s `text` hook."), None, Exit::No),
        }
    }
    let mut instants: Vec<Instant> = Vec::new();
    let mut capped = false;
    while let Some(t) = run.next_instant().filter(|t| open_ended || *t <= until) {
        if instants.len() >= MAX_INSTANTS {
            capped = true;
            break;
        }
        let from: Vec<usize> = names
            .iter()
            .map(|n| run.part(n).map_or(0, |p| p.emitted().len()))
            .collect();
        let before = run.hashes().len();
        run.step();
        if run.hashes().len() == before {
            continue;
        }
        let stepped = run.hashes().last().map(|h| h.parts.clone()).unwrap_or_default();
        let mut snaps = Vec::new();
        for (part, hash) in &stepped {
            let i = names.iter().position(|n| n == part).unwrap_or(0);
            // A stopped part has no `text` to read; its hash is still its state's.
            let s = snapshot(&mut run, c, part, hash.as_ref(), from[i]).unwrap_or_else(|_| Snapshot {
                hash: hash.as_ref().map(wb_run::hex),
                text: String::new(),
                outputs: Vec::new(),
                emitted: Vec::new(),
                unshown: Vec::new(),
            });
            snaps.push((part.clone(), s));
        }
        instants.push((t, snaps));
    }
    if !capped {
        run.run_until(until.max(run.t()));
    }
    let recorded = match a.record {
        Some(path) => match host.write_file(path, run.record().to_text().as_bytes()) {
            Ok(()) => Some(path),
            Err(e) => {
                return Output::fail(
                    Exit::Target,
                    format!("cannot write the record `{path}`: {e}. Choose a writable path and run again.\n"),
                );
            }
        },
        None => None,
    };
    let stopped = run.stopped();
    let exit = if capped {
        Exit::Conflict
    } else if stopped.is_empty() {
        Exit::Ok
    } else {
        Exit::No
    };
    let pushed: Vec<_> = names
        .iter()
        .filter_map(|n| run.part(n).map(|p| pushed_requests(p, &format!("{n}."))))
        .flatten()
        .collect();
    let unperformed = unperformed_note(file, &pushed);
    let shown = if a.last { instants.len().saturating_sub(1) } else { 0 };
    let clock = if rec.clock == "none" { "none" } else { "display" };
    if a.json {
        let snaps = |v: &[(String, Snapshot)]| Value::Array(v.iter().map(|(n, s)| part_json(n, s)).collect());
        let doc = Value::object([
            ("ok", Value::Bool(stopped.is_empty() && !capped)),
            ("workbench", Value::string(log.program.clone())),
            ("seed", Value::Number(f64::from(log.seed))),
            ("clock", Value::string(clock)),
            ("engine", Value::string(engine.clone())),
            ("fallbacks", Value::Array(fallbacks)),
            ("init", snaps(&init)),
            (
                "instants",
                Value::Array(
                    instants[shown..]
                        .iter()
                        .map(|(t, s)| Value::object([("T", Value::string(t.text())), ("parts", snaps(s))]))
                        .collect(),
                ),
            ),
            ("instantCount", Value::Number(run.hashes().len() as f64)),
            ("T", Value::string(run.t().text())),
            (
                "notes",
                Value::Array(
                    run.notes()
                        .iter()
                        .map(|n| {
                            Value::object([
                                ("code", Value::string(n.code)),
                                ("T", Value::string(n.t.text())),
                                ("message", Value::string(n.message.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "stopped",
                Value::Array(
                    stopped
                        .iter()
                        .map(|(p, e)| error_json(e, Some(("part", Value::string(p.clone())))))
                        .collect(),
                ),
            ),
            ("capped", Value::Bool(capped)),
            ("recorded", recorded.map_or(Value::Null, Value::string)),
        ]);
        return Output {
            stdout: canonical(&doc) + "\n",
            stderr: unperformed,
            exit,
        };
    }
    let mut s = format!(
        "{findings}play {file}: workbench `{}`, clock {clock}, seed {}, engine {engine}\n",
        log.program, log.seed
    );
    for n in engine_notes {
        s.push_str(&n);
    }
    s.push_str("init\n");
    for (n, snap) in &init {
        s.push_str(&part_rows(n, snap));
    }
    if shown > 0 {
        s.push_str(&format!("... {shown} earlier instants not shown (--last)\n"));
    }
    for (t, snaps) in &instants[shown..] {
        s.push_str(&format!("@ {}\n", t.text()));
        for (n, snap) in snaps {
            s.push_str(&part_rows(n, snap));
        }
    }
    for n in run.notes() {
        s.push_str(&format!("note {} at {}: {}\n", n.code, n.t.text(), n.message));
    }
    if !capped && stopped.is_empty() {
        s.push_str(&format!(
            "ran to {}: {}\n",
            run.t().text(),
            plural(run.hashes().len(), "instant")
        ));
    }
    s.push_str(&unperformed);
    if let Some(p) = recorded {
        s.push_str(&format!("wrote {p}\n"));
    }
    let mut stderr = String::new();
    for (part, e) in &stopped {
        stderr.push_str(&format!(
            "part `{part}` stopped: {}{}: {}. It stepped no more; the other parts went on. Fix its hook, and read the rows above for the state before it.\n",
            e.code,
            at(e),
            e.message
        ));
    }
    if capped {
        stderr.push_str(&format!(
            "stopped after {} at {}: the run had more instants due. Pass --until <T> to end it, or look for a delayed loop whose values never settle.\n",
            plural(MAX_INSTANTS, "instant"),
            run.t().text()
        ));
    }
    Output {
        stdout: s,
        stderr,
        exit,
    }
}

/// A log input the workbench run refuses: which one, and what the workbench takes.
fn refused_input(json: bool, i: usize, input: &Input, e: RunError, rec: &Composed) -> Output {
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
        "N011" | "N012" | "N008" | "N009" => format!("Fix the log entry. {}", inputs_line(rec)),
        _ => "Fix the log entry: stamps must come after the last instant run.".to_string(),
    };
    failure(json, &e, &remedy, Some(("input", Value::Number(i as f64))), Exit::No)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_run::EngineKind;

    #[test]
    fn a_part_that_fell_back_is_reported_with_what_it_asked_for_and_why() {
        let tree = EngineUse {
            requested: EngineKind::Tree,
            used: EngineKind::Tree,
            reason: None,
        };
        let fell = EngineUse {
            requested: EngineKind::Ir,
            used: EngineKind::Tree,
            reason: Some("the IR cannot lower `f`".into()),
        };
        let r = engine_report(&[("a", &tree), ("b", &fell)]);
        assert_eq!(r.word, "tree");
        assert_eq!(
            r.notes,
            ["note: part `b` asked for ir, ran on tree: the IR cannot lower `f`\n"]
        );
        assert_eq!(
            canonical(&Value::Array(r.fallbacks)),
            r#"[{"part":"b","reason":"the IR cannot lower `f`","requested":"ir","used":"tree"}]"#
        );
        let none = engine_report(&[("a", &tree)]);
        assert!(none.notes.is_empty() && none.fallbacks.is_empty());
    }
}
