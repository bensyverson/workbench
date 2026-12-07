//! Actions on the live run (leaf XbeuRt, VIEWS.md "Actions"): the buttons the `ui` blocks declare, one slice of an action
//! called on the state and the Program in force, and an action's edits written into the text in force as the one edit the
//! editor core applies (all or none, each refusal listed).

use super::{Commit, Inner, Live, commit_of};
use crate::actions::{Edit, Step, read_gives, read_step};
use bench_check::UiEntryKind;
use bench_eval::json::json_to_val;
use bench_eval::{Outcome, Val};
use wb_base::{Literal, Value};
use wb_ui::grips::{GripHost, apply_edits};

/// One action of the Program's `ui` blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionInfo {
    pub name: String,
    pub label: String,
    /// It keeps a work record and runs in slices (`-> Step`).
    pub sliced: bool,
}

impl Inner<'_> {
    fn actions(&mut self) -> Vec<ActionInfo> {
        self.cache.with(|_, p| {
            p.ui_items()
                .into_iter()
                .filter(|i| i.entry.kind == UiEntryKind::Action)
                .map(|i| ActionInfo {
                    name: i.entry.name.clone(),
                    label: i.label.clone(),
                    sliced: i.entry.sig.as_ref().is_some_and(|s| s.params.len() == 3),
                })
                .collect()
        })
    }

    /// One call of `name` on the state and the Program in force now; a sliced action's `work` is what the last slice left
    /// (`None` for the first, which gets the record's defaults).
    fn action_slice(&mut self, name: &str, work: Option<Val>) -> Result<(Step, Option<Val>), String> {
        let base = self.in_force();
        let owned = self.owned;
        self.cache.on(&self.run, &owned.provider, &owned.name, &base)?;
        let state = self.run.state();
        let part = self.part.clone();
        let pv = self
            .cache
            .with(|_, p| p.program_value(&part).cloned())
            .ok_or("the Program is gone")?;
        let ck = self.cache.checked();
        self.cache.with(|_, p| {
            let item = p
                .ui_items()
                .into_iter()
                .find(|i| i.entry.kind == UiEntryKind::Action && i.entry.name == name)
                .ok_or_else(|| format!("no action `{name}`"))?;
            let mut args = vec![state, pv];
            if let Some(w) = item.entry.sig.as_ref().and_then(|s| s.params.get(2)) {
                args.push(match work {
                    Some(w) => w,
                    None => json_to_val(&ck, w.ty, &Value::object(Vec::<(&str, Value)>::new()))?,
                });
            }
            let (out, next) = p
                .call_action(name, args)
                .map_err(|e| format!("`{name}` stopped: {e:?}"))?;
            let Outcome::Value(v) = out else {
                return Err(format!("`{name}` failed"));
            };
            let sliced = next.is_some();
            let step = if sliced {
                read_step(&ck, &v)?
            } else {
                Step::Finished(read_gives(&ck, &v)?)
            };
            Ok((step, next))
        })
    }

    /// The edits written into the text in force: one `Commit`, or every refusal, one line each, with nothing written.
    fn action_commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        let base = self.in_force();
        let mut refused = Vec::new();
        let mut written = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for e in edits {
            if seen.contains(&e.target.as_str()) {
                refused.push(format!("H013 {}: two edits to one place", e.target));
                continue;
            }
            seen.push(&e.target);
            let literal = match e.value.parse::<i64>() {
                Ok(i) => Literal::Int(i),
                Err(_) => match e.value.parse::<f64>() {
                    Ok(x) => Literal::F64(x),
                    Err(_) => {
                        refused.push(format!("H012 {}: {:?} is not a number", e.target, e.value));
                        continue;
                    }
                },
            };
            let (x, whole) = match literal {
                Literal::Int(i) => (i as f64, true),
                Literal::F64(x) => (x, false),
            };
            match self.host().write(&base, &e.target, x, whole) {
                Ok(edit) => written.push(edit),
                Err(r) => refused.push(format!("{} {}", r.code, r.message)),
            }
        }
        if !refused.is_empty() {
            return Err(refused);
        }
        let text = apply_edits(&base, &written);
        Ok(commit_of(&base, &text))
    }
}

impl Live {
    /// The actions the Program's `ui` blocks declare, in source order.
    pub fn actions(&mut self) -> Vec<ActionInfo> {
        self.inner.actions()
    }

    /// One call of the action `name` (see `Inner::action_slice`).
    pub fn action_slice(&mut self, name: &str, work: Option<Val>) -> Result<(Step, Option<Val>), String> {
        self.inner.action_slice(name, work)
    }

    /// The action's edits as the one edit for the editor core, or each refusal.
    pub fn action_commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        self.inner.action_commit(edits)
    }
}
