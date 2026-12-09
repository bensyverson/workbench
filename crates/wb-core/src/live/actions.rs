//! Actions on the live run (leaf XbeuRt, VIEWS.md "Actions"): the buttons the `ui` blocks declare, one slice of an action
//! called on the state and the Program in force, and an action's edits written into the text in force as the one edit the
//! editor core applies (all or none, each refusal listed).

use super::{Commit, Inner, Live, commit_of};
use crate::actions::{Edit, GIVES_BUDGET, SLICE_BUDGET, Step, read_gives, read_step};
use crate::live_host::Cache;
use bench_check::{UiEntryKind, check};
use bench_eval::json::json_to_val;
use bench_eval::{BuildError, Level, Outcome, Program, RunError, Val};
use bench_rt::Budget;
use wb_base::{Severity, Value};
use wb_ui::grips::{Basis, GripHost, apply_edits};

/// One action of the Program's `ui` blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionInfo {
    /// The part of a workbench file that offers it; empty for a single Program's.
    pub part: String,
    pub name: String,
    pub label: String,
    /// It keeps a work record and runs in slices (`-> Step`).
    pub sliced: bool,
}

impl Inner<'_> {
    fn actions(&mut self) -> Vec<ActionInfo> {
        let part = self.part.clone();
        self.cache.with(|_, p| {
            let Some(root) = p.root_of(&part) else {
                return Vec::new();
            };
            p.ui_items_of(root)
                .into_iter()
                .filter(|i| i.entry.kind == UiEntryKind::Action)
                .map(|i| ActionInfo {
                    part: String::new(),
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
        call_on(&self.cache, &part, name, state, pv, work)
    }

    /// The edits written into the text in force: one `Commit`, or every refusal, one line each, with nothing written.
    fn action_commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        let base = self.in_force();
        let text = written_text(&mut self.host(), &base, edits)?;
        self.builds(&text)?;
        Ok(commit_of(None, &base, &text))
    }

    /// Whether the edited text checks and builds, as the editor core will judge it: else one line per finding, so the
    /// edits are refused before the commit is sent (VIEWS.md `[action.edits]`).
    fn builds(&self, text: &str) -> Result<(), Vec<String>> {
        const WHY: &str = "H012 the edited text does not build";
        let ck = check(&self.owned.name, text, &self.owned.provider);
        if !ck.ok() {
            let lines = ck
                .diagnostics
                .iter()
                .filter(|d| d.diagnostic.severity == Severity::Error)
                .map(|d| format!("{WHY}: {} {}", d.diagnostic.code, d.diagnostic.message))
                .collect();
            return Err(lines);
        }
        match Program::build(&ck, Budget::default()) {
            Ok(_) => Ok(()),
            Err(BuildError::Problems(ps)) => Err(ps
                .iter()
                .filter(|p| p.level == Level::Error)
                .map(|p| format!("{WHY}: {} {}", p.code, p.message))
                .collect()),
            Err(BuildError::Run(e)) => Err(vec![format!("{WHY}: {e:?}")]),
        }
    }
}

/// One call of the action `name` of the Program `cache` holds, on the part's `state` and Program value `pv`.
pub(crate) fn call_on(
    cache: &Cache<'_>,
    part: &str,
    name: &str,
    state: Val,
    pv: Val,
    work: Option<Val>,
) -> Result<(Step, Option<Val>), String> {
    let ck = cache.checked();
    cache.with(|_, p| {
        let root = p.root_of(part).ok_or_else(|| format!("no part `{part}`"))?;
        let item = p
            .ui_items_of(root)
            .into_iter()
            .find(|i| i.entry.kind == UiEntryKind::Action && i.entry.name == name)
            .ok_or_else(|| format!("no action `{name}`"))?;
        let mut args = vec![state, pv];
        if let Some(w) = item.entry.sig.as_ref().and_then(|s| s.params.get(2)) {
            args.push(match work {
                Some(w) => w,
                None => json_to_val(&ck, w.ty, &Value::object(Vec::<(&str, Value)>::new())).map_err(|e| {
                    format!("`{name}`'s work record must give every field a default ([action.slices]): {e}")
                })?,
            });
        }
        let budget = if item.entry.sig.as_ref().is_some_and(|s| s.params.len() == 3) {
            SLICE_BUDGET
        } else {
            GIVES_BUDGET
        };
        let (out, next) = p.call_action(root, name, args, budget).map_err(|e| match e {
            RunError::Trap(t) => format!("H013 `{name}` trapped, {}: {}", t.kind.code(), t.kind.message()),
            e => format!("`{name}` stopped: {e:?}"),
        })?;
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

/// `edits` written into `base` through the Grip `host`: the edited text, or every refusal, one line each.
pub(crate) fn written_text(host: &mut impl GripHost, base: &str, edits: &[Edit]) -> Result<String, Vec<String>> {
    let basis = Basis {
        text: base.to_owned(),
        version: host.in_force().version,
    };
    let mut refused = Vec::new();
    let mut written = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for e in edits {
        if seen.contains(&e.target.as_str()) {
            refused.push(format!("H013 {}: two edits to one place", e.target));
            continue;
        }
        seen.push(&e.target);
        let (x, whole) = match e.value.parse::<i64>() {
            Ok(i) => (i as f64, true),
            Err(_) => match e.value.parse::<f64>() {
                Ok(x) => (x, false),
                Err(_) => {
                    refused.push(format!("H012 {}: {:?} is not a number", e.target, e.value));
                    continue;
                }
            },
        };
        match host.write(&basis, &e.target, x, whole) {
            // an action writes the entry text alone
            Ok(w) if w.file.is_some() => refused.push(format!(
                "H012 {}: written in the package file `{}`, not the entry text",
                e.target,
                w.file.unwrap_or_default()
            )),
            Ok(w) => written.push(w.edit),
            Err(r) => refused.push(format!("{} {}", r.code, r.message)),
        }
    }
    if !refused.is_empty() {
        return Err(refused);
    }
    Ok(apply_edits(base, &bench_eval::join_inserts(&written)))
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
