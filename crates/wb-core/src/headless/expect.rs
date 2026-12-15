//! `expect`: an assertion about what a person could read, so a script can fail on what a gesture did (the wb run design,
//! section 5 and its correction). One subject (`out=`, `text=`, `pane=`, `path=`, `state=`, `diag=`; `audio=` is audio.rs's) and
//! one comparator (`value=` with `within=`, `above=`, `below=`, `has=`, `lacks=`, `changed=yes|no`). A failed `expect`
//! fails the command (`WB026`) and changes nothing, so the script's next lines run (the batch rule).
//!
//! `changed=` compares with what the same subject read at its previous `expect` or `print`; each reading is kept here.

use super::codes::{EXPECT_FAILED, NOT_BUILT, UNRESOLVED};
use super::host::Host;
use super::print::{self, number};
use super::{Row, Status};
use std::collections::HashMap;
use wb_base::{Severity, Value, canonical};

/// What each subject read last, by its `<subject>=<name>`.
#[derive(Default)]
pub(crate) struct Readings(HashMap<String, String>);

/// The key a reading is kept under: another tab of a pane is another reading.
fn reading_key(subject: &str, arg: &str, tab: Option<&str>) -> String {
    match tab {
        Some(t) => format!("{subject}={arg} tab={t}"),
        None => format!("{subject}={arg}"),
    }
}

/// What a subject reads: its text, and its value when it has a typed one.
struct Reading {
    text: String,
    json: Option<Value>,
}

impl Reading {
    fn number(&self) -> Option<f64> {
        match &self.json {
            Some(Value::Number(n)) => Some(*n),
            Some(_) => None,
            None => self.text.trim().parse().ok(),
        }
    }
}

const SUBJECTS: &[&str] = &[
    "out", "text", "pane", "path", "state", "store", "effect", "saved", "audio", "diag",
];

fn unresolved(message: String, tip: impl Into<String>) -> Status {
    Status::error(UNRESOLVED, message, tip)
}

/// The part names of the run: a Program's single part is its open `pub let`.
fn parts(host: &Host) -> Vec<String> {
    match (host.run.live(), host.run.bench()) {
        (Some(l), _) => vec![l.program().to_owned()],
        (None, Some(b)) => b.part_names().to_vec(),
        (None, None) => Vec::new(),
    }
}

/// The lines `print pane=<name>` prints for a pane or a part.
fn printed(host: &mut Host, name: &str, tab: Option<&str>) -> Result<String, Status> {
    let mut rows = Vec::new();
    match print::print(host, Some(name), tab, &mut rows) {
        Status::Error { code, message, tip } => Err(Status::Error { code, message, tip }),
        _ => Ok(rows
            .into_iter()
            .filter_map(|r| match r {
                Row::Text { line, .. } | Row::View { line, .. } | Row::Pane { line, .. } => Some(line),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")),
    }
}

fn read(host: &mut Host, subject: &str, arg: &str, tab: Option<&str>) -> Result<Reading, Status> {
    match subject {
        "out" => {
            let found = match (host.run.live(), host.run.bench()) {
                (Some(l), _) => l.output(arg),
                (None, Some(b)) => b.output(arg),
                (None, None) => Err("there is no run".to_owned()),
            };
            let v = found.map_err(|why| {
                unresolved(
                    format!("no output `{arg}`: {why}"),
                    "an output is a state field marked `out`; a workbench's is `<part>.<output>`",
                )
            })?;
            let text = match &v {
                Value::String(s) => s.clone(),
                v => canonical(v),
            };
            Ok(Reading { text, json: Some(v) })
        }
        "state" => {
            // the state at a key path — `<field>`, `<record>.<field>`, `<list>[<i>]` — as Bench text; a
            // workbench's state is `<part>.<path>`
            let state = |json: wb_base::Value, path: &str| -> Result<Reading, Status> {
                let v = wb_run::state_at(&json, path).ok_or_else(|| {
                    unresolved(
                        format!("the state holds nothing at `{path}`"),
                        "name a field, a record's field or a list item: `st.field`, `st.last.field`, `st.list[0]`",
                    )
                })?;
                let text = match &v {
                    Value::String(s) => s.clone(),
                    v => canonical(v),
                };
                Ok(Reading { text, json: Some(v) })
            };
            match (host.run.live(), host.run.bench()) {
                (Some(l), _) => state(l.state_json(), arg),
                (None, Some(b)) => {
                    let (part, path) = arg.split_once('.').ok_or_else(|| {
                        unresolved(
                            format!("`state={arg}` names no part"),
                            format!(
                                "a workbench's state is `<part>.<path>`; the parts are {}",
                                b.part_names().join(", ")
                            ),
                        )
                    })?;
                    match b.state_json(part) {
                        Some(json) => state(json, path),
                        None => Err(unresolved(
                            format!("no part `{part}`"),
                            format!("the parts are {}", b.part_names().join(", ")),
                        )),
                    }
                }
                (None, None) => Err(unresolved("there is no run".into(), "run `diagnostics`")),
            }
        }
        "store" => {
            let Some(store) = &host.store else {
                return Err(unresolved(
                    "there is no store: nothing is kept".into(),
                    "run `wb run` with `--store <file>`",
                ));
            };
            // a workbench's fields are `<part>.<field>`, one name in the document
            let v = store.get(arg).cloned().ok_or_else(|| {
                unresolved(
                    format!("the store keeps nothing for `{arg}`"),
                    "a `persist` field is kept once the live end changes it; a workbench's is `<part>.<field>`",
                )
            })?;
            let text = match &v {
                Value::String(s) => s.clone(),
                v => canonical(v),
            };
            Ok(Reading { text, json: Some(v) })
        }
        // the requests since the last `expect` of the port: `value=` compares their count
        "effect" => {
            let lines = host.files_out.asked.remove(arg).unwrap_or_default();
            Ok(Reading {
                json: Some(Value::Number(lines.len() as f64)),
                text: lines.join("\n"),
            })
        }
        // `value=` compares the size in bytes, `has=` searches the text
        "saved" => {
            let bytes = host.files_out.saved.get(arg).ok_or_else(|| {
                unresolved(
                    format!("no file `{arg}` was saved"),
                    "a `Save` answered `done` keeps its file by name; the `effect` rows say what was asked",
                )
            })?;
            Ok(Reading {
                json: Some(Value::Number(bytes.len() as f64)),
                text: String::from_utf8_lossy(bytes).into_owned(),
            })
        }
        "text" => {
            let known = parts(host);
            if !known.iter().any(|p| p == arg) {
                return Err(unresolved(
                    format!("no part `{arg}`"),
                    format!("the parts are {}", known.join(", ")),
                ));
            }
            Ok(Reading {
                text: printed(host, arg, None)?,
                json: None,
            })
        }
        "pane" => Ok(Reading {
            text: printed(host, arg, tab)?,
            json: None,
        }),
        "path" => {
            let n = match host.run.live_mut() {
                Some(l) => l.literal_at(arg),
                None => host.run.bench_mut().and_then(|b| b.literal_at(arg)),
            };
            let n = n.ok_or_else(|| {
                unresolved(
                    format!("no number is written at `{arg}`"),
                    "name a literal as `set path=` does, or a Grip's address (`names` lists them)",
                )
            })?;
            Ok(Reading {
                text: number(n),
                json: Some(Value::Number(n)),
            })
        }
        "diag" => {
            let want = match arg {
                "all" | "any" | "" => None,
                "error" => Some(Severity::Error),
                "warning" => Some(Severity::Warning),
                "note" => Some(Severity::Note),
                other => {
                    return Err(unresolved(
                        format!("`diag={other}` is not a severity"),
                        "write diag=error, diag=warning, diag=note or diag=all",
                    ));
                }
            };
            let lines: Vec<String> = host
                .editor
                .diagnostics()
                .iter()
                .filter(|e| want.is_none_or(|w| e.severity == w))
                .map(|e| e.console_line())
                .collect();
            Ok(Reading {
                text: lines.join("\n"),
                json: None,
            })
        }
        // audio.rs (the audio leaf) builds this subject and wires it here: the window since the last `audio` read
        _ => Err(Status::error(
            NOT_BUILT,
            "`expect audio=` is not built yet in wb run",
            "audio.rs builds it; use `expect out=`, `text=`, `pane=`, `path=` or `diag=` for now",
        )),
    }
}

/// What the comparator says of the reading: `None` when it holds, else why it does not.
fn judge(cmd: &wb_verbs::Command, label: &str, r: &Reading, before: Option<&String>) -> Result<Option<String>, Status> {
    let number_arg = |name: &str| -> Result<f64, Status> {
        let text = cmd.get(name).unwrap_or("");
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| {
                unresolved(
                    format!("`{name}={text}` is not a number"),
                    format!("write a number: `{name}=2.5`"),
                )
            })
    };
    let reads = |what: &str| format!("{label} reads {}, not {what}", short(&r.text));
    if let Some(want) = cmd.get("value") {
        let within = if cmd.has("within") { number_arg("within")? } else { 0.0 };
        let holds = match (r.number(), want.trim().parse::<f64>()) {
            (Some(a), Ok(b)) => (a - b).abs() <= within + 1e-9 * b.abs().max(1.0),
            _ => match (&r.json, wb_base::parse(want)) {
                (Some(j), Ok(w)) => canonical(j) == canonical(&w) || r.text.trim() == want.trim(),
                _ => r.text.trim() == want.trim(),
            },
        };
        let tolerance = if cmd.has("within") {
            format!(" within {}", cmd.get("within").unwrap_or(""))
        } else {
            String::new()
        };
        return Ok((!holds).then(|| reads(&format!("value={want}{tolerance}"))));
    }
    if cmd.has("above") || cmd.has("below") {
        let Some(a) = r.number() else {
            return Ok(Some(format!(
                "{label} reads {}, which is no number to compare",
                short(&r.text)
            )));
        };
        // a range holds only when both bounds do; the first that does not is the verdict
        for (name, above) in [("above", true), ("below", false)] {
            if cmd.has(name) {
                let b = number_arg(name)?;
                if !(if above { a > b } else { a < b }) {
                    return Ok(Some(reads(&format!("{name}={}", number(b)))));
                }
            }
        }
        return Ok(None);
    }
    if let Some(words) = cmd.get("has") {
        return Ok((!r.text.contains(words)).then(|| reads(&format!("having \"{words}\""))));
    }
    if let Some(words) = cmd.get("lacks") {
        // Not "has \"…\"": that reads as a failed `has=` (2026-12-14 text dogfood).
        return Ok(r.text.contains(words).then(|| reads(&format!("lacking \"{words}\""))));
    }
    if let Some(want) = cmd.get("changed") {
        let Some(was) = before else {
            return Err(unresolved(
                format!("{label} has no earlier reading to compare with"),
                "`print` or `expect` it once first; `changed=` compares with that",
            ));
        };
        let changed = *was != r.text;
        return Ok(match (want, changed) {
            ("yes", false) => Some(format!("{label} did not change: still {}", short(&r.text))),
            ("no", true) => Some(format!("{label} changed: was {}, now {}", short(was), short(&r.text))),
            _ => None,
        });
    }
    // a `diag=` with no comparator asserts the list holds no such row
    Ok(r.text
        .is_empty()
        .then_some(())
        .map_or_else(|| Some(format!("{label} lists rows: {}", short(&r.text))), |()| None))
}

/// A reading for a message: one line, cut short. Its lines are joined by `\n` as `has=` writes a newline, so the text
/// shown can be pasted back into a `has=`.
fn short(text: &str) -> String {
    let one = text.lines().collect::<Vec<_>>().join("\\n");
    if one.chars().count() > 100 {
        format!("\"{}...\"", one.chars().take(100).collect::<String>())
    } else {
        format!("\"{one}\"")
    }
}

/// `expect <subject> <comparator>`.
pub(crate) fn expect(host: &mut Host, cmd: &wb_verbs::Command, rows: &mut Vec<Row>) -> Status {
    let subject = SUBJECTS.iter().find(|s| cmd.has(s)).copied().unwrap_or_default();
    let arg = cmd.get(subject).unwrap_or("").to_owned();
    let arg = if subject == "pane" {
        print::book_spelling(&arg)
    } else {
        arg
    };
    let tab = cmd.get("tab").filter(|_| subject == "pane");
    let label = reading_key(subject, &arg, tab);
    let reading = match read(host, subject, &arg, tab) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let before = host.readings.0.insert(label.clone(), reading.text.clone());
    let verdict = match judge(cmd, &label, &reading, before.as_ref()) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if let Some(why) = verdict {
        return Status::error(EXPECT_FAILED, why, "`print` shows what the run holds now");
    }
    if subject != "pane" && !reading.text.contains('\n') && reading.text.chars().count() <= 100 {
        rows.push(Row::Read {
            subject: label,
            value: reading.text,
        });
    }
    Status::Ok
}

/// What a `print` showed is what `changed=` compares with later: the text of each part and pane it printed.
pub(crate) fn remember_printed(host: &mut Host, pane: Option<&str>, tab: Option<&str>) {
    let mut subjects: Vec<(&str, String)> = Vec::new();
    let known = parts(host);
    match pane {
        Some(name) if known.iter().any(|p| p == name) => subjects.push(("text", name.to_owned())),
        Some(name) => subjects.push(("pane", print::book_spelling(name))),
        None => {
            subjects.extend(known.into_iter().map(|p| ("text", p)));
            subjects.extend(print::panes(host).into_iter().map(|(n, _, _)| ("pane", n)));
        }
    }
    for (subject, name) in subjects {
        let tab = tab.filter(|_| subject == "pane");
        if let Ok(r) = read(host, subject, &name, tab) {
            host.readings.0.insert(reading_key(subject, &name, tab), r.text);
        }
    }
}
