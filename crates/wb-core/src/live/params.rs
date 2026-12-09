//! The generated `params` view of a single Program's page (`[param.slider]`, leaf 9qVy8A): a slider for each top-level
//! `let <name> = param(...)` of the entry file, drawn by the one row a workbench's `.params` pane draws
//! (`crate::slider_row`). A drag writes the literal as the `param(...)`'s first argument, in the entry text, and puts the
//! result in force (a preview); the release is the one edit for the editor core, described against the text the gesture
//! began on. A param whose literal cannot be written plays into the run as an input, as a wire's would.

use super::gesture::{Made, Owner};
use super::{Inner, Reply};
use crate::slider_row::Slider;
use bench_check::FileId;
use wb_abi::Event;
use wb_abi::schema::event;
use wb_base::Value;
use wb_run::{Input, ParamInfo, Phase, Seconds};
use wb_ui::grips::{Basis, GripHost, apply_edits};

/// The name of the generated params view; when a `ui` function is named so, the form is `params (form)`.
pub(super) const GENERATED_NAME: &str = "params";

/// The sliders of a language's params: those of the entry file, which a drag can write.
pub(super) fn sliders_of(params: &[ParamInfo]) -> Vec<Slider> {
    params
        .iter()
        .filter(|p| p.decl.file == FileId(0))
        .map(|p| Slider::of(&p.name, p.doc.as_deref(), p.unit.clone(), p.curve, p.range, p.int))
        .collect()
}

impl Inner<'_> {
    /// Draws the rows once in the chosen box, and afterward brings their elements to the run's values.
    pub(super) fn render_params(&mut self) -> Vec<wb_abi::Patch> {
        let host = self.host_node;
        if host == 0 {
            return Vec::new();
        }
        self.nodes.take();
        if !self.params_drawn {
            for k in 0..self.sliders.len() {
                let value = self.slider_value(k);
                self.slider_rows[k] = self.sliders[k].draw(&mut self.nodes, host, value);
            }
            self.params_drawn = true;
        } else {
            for k in 0..self.sliders.len() {
                let value = self.slider_value(k);
                self.sliders[k].refresh(&mut self.nodes, &mut self.slider_rows[k], value);
            }
        }
        self.nodes.take()
    }

    /// What slider `k`'s param holds in the run now; the range's start when it cannot be read.
    fn slider_value(&self, k: usize) -> f64 {
        let s = &self.sliders[k];
        let held = self.run.param_value(&s.name);
        match &held {
            Some(bench_rt::Val::Record(r)) => r.fields.first().map(bench_rt::Val::as_f64),
            _ => None,
        }
        .unwrap_or_else(|| s.floor())
    }

    /// An input or change on a slider's range input or number field: `None` for an event that is not one.
    pub(super) fn params_event(&mut self, ev: &Event) -> Option<Reply> {
        if !matches!(ev.kind, event::INPUT | event::CHANGE_VALUE) {
            return None;
        }
        let k = self.slider_rows.iter().position(|r| r.is(ev.node))?;
        let from_range = self.slider_rows[k].input == ev.node;
        let mut reply = Reply::default();
        let Some(v) = self.sliders[k].value_of(from_range, &ev.value) else {
            return Some(reply);
        };
        self.slide(k, v, ev.kind == event::CHANGE_VALUE, &mut reply);
        if !from_range {
            self.slider_rows[k].forget_field();
        }
        reply.patches = self.render_all(self.chosen);
        Some(reply)
    }

    /// Slider `k` moved to `v` (`release`: its gesture ended).
    fn slide(&mut self, k: usize, v: f64, release: bool, reply: &mut Reply) {
        let (name, literal) = (self.sliders[k].name.clone(), self.sliders[k].literal(v));
        let (owner, mut made) = (Owner::Slider(k), Made::default());
        // a Control's gesture in flight ends first, committed as its own edit
        self.take_gesture(&owner, reply, &mut made);
        let in_force = self.in_force();
        // the text the gesture began on, which its commit is described against (a Control's preview keeps it the same way)
        let base = self.gesture_base(&owner);
        let written = self.written_param(&in_force, &name, literal);
        match written {
            Ok(text) if release => {
                self.control_base = None;
                // a release on the value the text already holds is no edit
                made.record(reply, &base, &text);
            }
            Ok(_) => {
                // a move on the way: the drag's release is the person's input
                self.run.set_last_rebuild_phase(Phase::Preview);
            }
            Err(_) => {
                if release {
                    // the last good preview is what the gesture made: committed, so the editor holds what is in force
                    self.control_base = None;
                    made.record(reply, &base, &in_force);
                }
                self.play_param(&name, v, release);
            }
        }
    }

    /// Writes `literal` as the param `name`'s value in `base` and puts the text in force; why not, when it cannot be.
    fn written_param(&mut self, base: &str, name: &str, literal: wb_base::Literal) -> Result<String, String> {
        let edit = self
            .host()
            .write_slider(base, name, literal)
            .map_err(|r| format!("{} {}", r.code, r.message))?;
        let text = apply_edits(base, &[edit]);
        if text != self.in_force() {
            self.branch();
        }
        let mut host = self.host();
        host.rebuild(&Basis::of_text(text.as_str()))?;
        Ok(text)
    }

    /// Plays `v` into the run as the param's value, a millisecond on: the literal is written nowhere.
    /// A move before the release is a drag's preview; the release is the person's one input.
    fn play_param(&mut self, name: &str, v: f64, release: bool) {
        let now = self.run.t();
        let t = now.plus(Seconds::MILLI).unwrap_or(now);
        let phase = if release { Phase::Commit } else { Phase::Preview };
        if self
            .run
            .input(Input::param(t, name, Value::Number(v)).with_phase(phase))
            .is_ok()
        {
            let _ = self.run.step();
        }
    }
}
