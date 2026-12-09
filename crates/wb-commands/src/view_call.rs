//! Calling a `ui` view or panel as a host does, for the verbs that look at what it returns (`wb preview`, `wb gpu`).

use bench_check::{Checked, UiEntryKind};
use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Outcome, Program, RunError, UiItem};
use bench_rt::Val;
use wb_base::Value;

/// Why a view gave nothing: a sentence, or the run's own failure.
pub(crate) enum Stop {
    Said(String),
    Run(RunError),
}

/// Calls `item` (a view or panel) on the state `st` and the Program value `p`, with the `View` a host hands it: no time,
/// a live run, the extent of its frame. Gives what it returned and the frame's extent value.
pub(crate) fn call_view(
    c: &Checked,
    program: &mut Program,
    items: &[UiItem],
    item: &UiItem,
    st: &Val,
    p: &Val,
) -> Result<(Val, Option<Val>), Stop> {
    let failed = Stop::Said;
    let view_name = item.entry.name.as_str();
    let sig = item
        .entry
        .sig
        .as_ref()
        .ok_or_else(|| failed("the view has no signature".into()))?;
    let view_ty = sig
        .params
        .get(2)
        .map(|q| q.ty)
        .ok_or_else(|| failed("the view takes no View".into()))?;
    let mut fields = vec![
        ("time", Value::Number(0.0)),
        ("paused", Value::Bool(false)),
        ("live", Value::Bool(true)),
    ];
    let mut extent = None;
    if let Some(frame) = &item.entry.frame {
        let f = items
            .iter()
            .find(|i| i.root == item.root && i.entry.kind == UiEntryKind::Frame && &i.entry.name == frame)
            .ok_or_else(|| {
                failed(format!(
                    "the view draws in frame `{frame}`, which the `ui` block does not declare"
                ))
            })?;
        let got = program.call_ui(item.root, UiEntryKind::Frame, frame, vec![st.clone(), p.clone()]);
        let Ok(Outcome::Value(v)) = got else {
            return Err(failed(format!("frame `{frame}` gave no extent: {got:?}")));
        };
        let ty = f
            .entry
            .sig
            .as_ref()
            .map(|s| s.ret)
            .ok_or_else(|| failed("the frame has no signature".into()))?;
        fields.push(("extent", val_to_json(c, ty, &v).map_err(failed)?));
        extent = Some(v);
    }
    let view = json_to_val(c, view_ty, &Value::object(fields)).map_err(failed)?;
    let val = match program.call_ui(item.root, item.entry.kind, view_name, vec![st.clone(), p.clone(), view]) {
        Ok(Outcome::Value(v)) => v,
        Ok(Outcome::Failed(v)) => return Err(failed(format!("`{view_name}` failed: {}", v.show()))),
        Err(e) => return Err(Stop::Run(e)),
    };
    Ok((val, extent))
}
