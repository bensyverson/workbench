//! A workbench file's actions (leaf ENDVUf, VIEWS.md `[action.page]`): each part offers the actions its package's `ui`
//! block declares, a button apiece. An action is called on its part's state and Program (the part's `let` in the
//! workbench file) at the press, and the edits it gives are written into the workbench file's text as the one edit the
//! editor core applies (a Grip's way: a literal in the text in force; a literal in a package file is refused).

use super::grips::parts;
use super::{Inner, LiveBench, compose_text};
use crate::actions::{Edit, Step};
use crate::live::actions::{call_on, written_text};
use crate::live::{ActionInfo, Commit, commit_of};
use bench_check::UiEntryKind;
use bench_eval::Val;

impl Inner<'_> {
    /// The actions of every part's `ui` block, parts in the workbench's order.
    fn actions(&mut self) -> Vec<ActionInfo> {
        let names: Vec<String> = self.composed.parts.iter().map(|p| p.name.clone()).collect();
        let mut out: Vec<ActionInfo> = Vec::new();
        self.cache.with(|ck, program| {
            for part in &names {
                let Some(lang) = wb_run::language_of(ck, program, part) else {
                    continue;
                };
                let root = lang.info.root;
                for i in program.ui_items() {
                    if i.entry.kind == UiEntryKind::Action && ck.uis.iter().any(|u| u.decl == i.block && u.root == root)
                    {
                        out.push(ActionInfo {
                            part: part.clone(),
                            name: i.entry.name.clone(),
                            label: i.label.clone(),
                            sliced: i.entry.sig.as_ref().is_some_and(|s| s.params.len() == 3),
                        });
                    }
                }
            }
        });
        // a label two parts of one package both offer says which part's it is
        let labels: Vec<String> = out.iter().map(|a| a.label.clone()).collect();
        for a in &mut out {
            if labels.iter().filter(|l| **l == a.label).count() > 1 {
                a.label = format!("{} ({})", a.label, a.part);
            }
        }
        out
    }

    /// One call of `part`'s action `name` on the part's state and Program in force now.
    fn action_slice(&mut self, part: &str, name: &str, work: Option<Val>) -> Result<(Step, Option<Val>), String> {
        let state = self
            .run
            .part(part)
            .map(|r| r.state())
            .ok_or_else(|| format!("no part `{part}`"))?;
        let mut p = parts!(self);
        if !p.sync() {
            return Err("the text in force does not check".into());
        }
        let pv = p
            .cache()
            .with(|_, program| program.program_value(part).cloned())
            .ok_or_else(|| format!("the Program of `{part}` is gone"))?;
        call_on(p.cache(), part, name, state, pv, work)
    }

    /// The edits written into the workbench file's text in force: one `Commit`, or every refusal, one line each.
    fn action_commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        const WHY: &str = "H012 the edited text does not build";
        let base = self.text.clone();
        let text = {
            let mut p = parts!(self);
            if !p.sync() {
                return Err(vec![format!("{WHY}: the text in force does not check")]);
            }
            written_text(&mut p.host(), &base, edits)?
        };
        match compose_text(self.owned.provider(), &self.owned.name, &text) {
            Ok(Some(_)) => Ok(commit_of(None, &base, &text)),
            Ok(None) => Err(vec![WHY.to_owned()]),
            Err(why) => Err(vec![format!("{WHY}: {why}")]),
        }
    }
}

impl LiveBench {
    /// The actions the parts' `ui` blocks declare, in the workbench's order of parts.
    pub fn actions(&mut self) -> Vec<ActionInfo> {
        self.inner.actions()
    }

    /// One call of `part`'s action `name` (see `Inner::action_slice`).
    pub fn action_slice(&mut self, part: &str, name: &str, work: Option<Val>) -> Result<(Step, Option<Val>), String> {
        self.inner.action_slice(part, name, work)
    }

    /// The action's edits as the one edit for the editor core, or each refusal.
    pub fn action_commit(&mut self, edits: &[Edit]) -> Result<Commit, Vec<String>> {
        self.inner.action_commit(edits)
    }
}
