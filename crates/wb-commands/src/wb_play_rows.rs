//! `wb play`'s answers: what each part of the workbench left at an instant (its hash, `text`,
//! outputs and the event records it sent), as rows or JSON, prefixed by the part.

use crate::play_print::{Snapshot, hash_text, read_outputs, snapshot_json};
use bench_check::Checked;
use wb_base::{Value, canonical};
use wb_run::{RunError, WorkbenchRun, hex};

/// What part `part` left: its `text` hook, its value outputs, and the event records it sent from
/// the `emitted_from`th on.
pub(crate) fn snapshot(
    run: &mut WorkbenchRun,
    ck: &Checked,
    part: &str,
    hash: Option<&[u8; 32]>,
    emitted_from: usize,
) -> Result<Snapshot, RunError> {
    let text = run.text(part)?;
    let Some(p) = run.part(part) else {
        return Ok(Snapshot {
            hash: hash.map(hex),
            text,
            outputs: Vec::new(),
            emitted: Vec::new(),
            unshown: Vec::new(),
        });
    };
    let read = read_outputs(p, ck, emitted_from);
    Ok(Snapshot {
        hash: hash.map(hex),
        text,
        outputs: read.outputs,
        emitted: read.emitted,
        unshown: read.unshown,
    })
}

pub(crate) fn part_rows(name: &str, s: &Snapshot) -> String {
    let mut out = format!("  {name}  hash {}\n", hash_text(s));
    if !s.text.is_empty() {
        out.push_str("    text\n");
        for l in s.text.lines() {
            out.push_str(&format!("      {l}\n"));
        }
    }
    for (n, v) in &s.outputs {
        out.push_str(&format!("    out {n} = {}\n", canonical(v)));
    }
    for (p, r) in &s.emitted {
        out.push_str(&format!("    emit {p} {}\n", canonical(r)));
    }
    out
}

pub(crate) fn part_json(name: &str, s: &Snapshot) -> Value {
    let mut f = vec![("part", Value::string(name))];
    f.extend(snapshot_json(s));
    Value::object(f)
}
