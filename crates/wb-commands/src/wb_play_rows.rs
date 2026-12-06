//! `wb play`'s answers: what each part of the workbench left at an instant (its hash, `text`,
//! outputs and the event records it sent), as rows or JSON, prefixed by the part.

use crate::play_print::{Snapshot, snapshot_json};
use bench_check::Checked;
use bench_eval::json::val_to_json;
use wb_base::{Value, canonical};
use wb_run::{RunError, WorkbenchRun, hex};

/// What part `part` left: its `text` hook, its value outputs, and the event records it sent from
/// the `emitted_from`th on.
pub(crate) fn snapshot(
    run: &mut WorkbenchRun,
    ck: &Checked,
    part: &str,
    hash: &[u8; 32],
    emitted_from: usize,
) -> Result<Snapshot, RunError> {
    let text = run.text(part)?;
    let Some(p) = run.part(part) else {
        return Ok(Snapshot {
            hash: hex(hash),
            text,
            outputs: Vec::new(),
            emitted: Vec::new(),
        });
    };
    let outputs = p
        .outputs()
        .into_iter()
        .filter_map(|(n, _)| p.output_json(&n).map(|v| (n, v)))
        .collect();
    let emitted = p.emitted()[emitted_from.min(p.emitted().len())..]
        .iter()
        .map(|e| {
            let item = p.ports().iter().find(|q| q.name == e.port).map(|q| q.item);
            let v = item
                .and_then(|ty| val_to_json(ck, ty, &e.record).ok())
                .unwrap_or(Value::Null);
            (e.port.clone(), v)
        })
        .collect();
    Ok(Snapshot {
        hash: hex(hash),
        text,
        outputs,
        emitted,
    })
}

/// One part's block: its hash, then its `text`, outputs and records, indented under the part.
pub(crate) fn part_rows(name: &str, s: &Snapshot) -> String {
    let mut out = format!("  {name}  hash {}\n", s.hash);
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
