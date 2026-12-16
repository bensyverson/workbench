//! A param input that build-time constants read: the Program is built again with it.

use super::epoch::*;
use super::rebuild::*;
use super::*;
use crate::build_event::*;
use crate::codes::N017;
use crate::log::*;
use crate::seconds::Seconds;
use bench_eval::Program;

impl<'a> Run<'a> {
    /// The params the run has set, by name: what a played slider or a wire's delivery put in force. A
    /// host that draws a Program of the same text builds it with these, so it reads what the run reads.
    pub fn set_params(&self) -> &std::collections::BTreeMap<String, f64> {
        &self.set_params
    }

    /// The params the run's first build had, by name, before any input.
    pub fn start_params(&self) -> &crate::log::Params {
        &self.start_params
    }

    /// The stamp and the hash of the params each landed rebuild put in force, in order.
    pub fn rebuild_params(&self) -> &[(Seconds, [u8; 32])] {
        &self.rebuild_params
    }

    /// A param input: set live when no constant reads it; otherwise the Program is built again with
    /// it (the retired JS run module: a param build-time code reads rebuilds the part), which init then restarts. A
    /// value the Program no longer takes, or a build that fails, is noted and the param left.
    pub(super) fn apply_param(&mut self, i: usize, t: Seconds, input: &Input) {
        let (target, val) = match self.param_input(input) {
            Ok(v) => v,
            Err(e) => {
                self.drop_note(
                    i,
                    e.code,
                    t,
                    format!("an input is not applied: {}", e.message),
                    Some(input.name.clone()),
                );
                return;
            }
        };
        let mut next = self.set_params.clone();
        next.insert(input.name.clone(), input.json_value().as_f64().unwrap_or_default());
        let set: Vec<(String, f64)> = next.iter().map(|(n, x)| (n.clone(), *x)).collect();
        match self.param_tried(&set) {
            Tried::Same => {
                let decl = self.cur.lang.params[target].decl;
                self.set_param_live(decl, val);
                self.set_params = next;
                self.params_changed = true;
            }
            Tried::Failed(_, e) => self.drop_note(
                i,
                N017,
                t,
                format!("a param input is not applied, the build refuses it: {}", e.message),
                Some(input.name.clone()),
            ),
            Tried::Fresh(_, f) => {
                if let Some((rev, was)) = self.revision_pair() {
                    let mut ev = BuildEvent::new(
                        &self.name,
                        Boundary {
                            after: self.last_instant,
                            before: t,
                        },
                        (&rev, &was),
                        &was,
                        true,
                        EventNote {
                            consumers: Vec::new(),
                            diagnostics: Vec::new(),
                            input: Some(i),
                        },
                    );
                    ev.changed = true;
                    ev.revision.after = rev.number + 1;
                    ev.causes = vec![Cause::Param {
                        name: input.name.clone(),
                    }];
                    self.build_events.push(ev);
                }
                self.set_params = next;
                self.install(*f, t, false);
            }
        }
    }

    /// Whether the constants the build computes read the params in `set`, and the build with them
    /// when they do: the constants are built again (cheap relative to the whole build) and compared
    /// with those in force, params themselves aside; a difference builds the Program in full.
    pub(super) fn param_tried(&self, set: &[(String, f64)]) -> Tried<'a> {
        if let Some(t) = self.trial.borrow_mut().take()
            && t.epoch == self.cur.id
            && t.text.is_none()
            && t.set == set
            && t.targets == self.targets
        {
            return t.tried;
        }
        let overrides: Vec<_> = set
            .iter()
            .filter_map(|(n, x)| {
                let p = self.cur.lang.params.iter().find(|p| p.name == *n)?;
                Some(override_of(p, *x))
            })
            .collect();
        let wrong = |e: bench_eval::RunError| {
            Tried::Failed(None, refuse(N017, format!("the constants do not build with it: {e:?}")))
        };
        let trial = match Program::new_with_params(&self.cur.ck, self.budget, &overrides) {
            Ok(p) => p,
            Err(e) => return wrong(e),
        };
        let differs = self.cur.ck.const_order.iter().any(|d| {
            !self.cur.lang.params.iter().any(|p| p.decl == *d)
                && self.cur.constant_value(*d).as_ref().map(bench_rt::Val::show_ids)
                    != trial.constant_value(*d).map(bench_rt::Val::show_ids)
        });
        if !differs {
            return Tried::Same;
        }
        match build_epoch(
            self.cur.ck.clone(),
            &self.name,
            self.budget,
            self.pacing,
            (self.engine, self.compiler, self.c),
            set,
            // the build in force is of this text: it read the params with no values given
            Given {
                params: Some(&self.cur.base_params),
                targets: &self.targets,
                ..Given::default()
            },
        ) {
            Ok(mut f) => {
                f.epoch.build = self.cur.build.clone();
                f.epoch.text = self.cur.text.clone();
                Tried::Fresh(self.cur.build.clone(), Box::new(f))
            }
            Err(e) => Tried::Failed(None, refuse(N017, e.message)),
        }
    }

    /// Judges a param input as it is logged (N017), when what it will build under is what stands:
    /// no rebuild or param input waits at or before its stamp. Otherwise it is judged as it applies.
    pub(super) fn judge_param(&self, input: &Input) -> Result<(), RunError> {
        let waits = self.pending.iter().any(|&i| {
            let l = &self.log[i].input;
            l.t <= input.t && matches!(l.kind, InputKind::Rebuild | InputKind::Param)
        });
        if waits {
            return Ok(());
        }
        let mut next = self.set_params.clone();
        next.insert(input.name.clone(), input.json_value().as_f64().unwrap_or_default());
        let set: Vec<(String, f64)> = next.into_iter().collect();
        let tried = self.param_tried(&set);
        let result = match &tried {
            Tried::Failed(_, e) => Err(RunError {
                code: N017,
                message: format!("the param `{}` cannot take that value: {}", input.name, e.message),
                t: None,
                at: None,
            }),
            _ => Ok(()),
        };
        *self.trial.borrow_mut() = Some(Trial {
            epoch: self.cur.id,
            text: None,
            version: String::new(),
            set,
            targets: self.targets.clone(),
            tried,
        });
        result
    }
}
