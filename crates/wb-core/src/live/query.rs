//! What a host that is not a browser reads of the live views (the headless page, `crate::headless`): the rendered tree of
//! a view, the `text` hook, the Controls, the sliders and the run's record. Queries only: nothing here changes the run or
//! what the page is drawn.

use super::Live;
use crate::slider_row::Slider;
use wb_ui::controls::Control;
use wb_ui::dom::DomNode;

/// A slider of the page's generated params form: the param it writes, the part that reads it (empty on a Program's page),
/// its range (`None` when its bounds are not literals: the field is drawn alone) and whether it takes whole numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderInfo {
    pub name: String,
    pub part: String,
    pub range: Option<(f64, f64)>,
    pub int: bool,
}

impl SliderInfo {
    pub(crate) fn of(s: &Slider) -> SliderInfo {
        SliderInfo {
            name: s.name.clone(),
            part: s.part.clone(),
            range: s.range,
            int: s.int,
        }
    }
}

impl Live {
    /// The rendered tree of view `i` (in the order of [`views`](Self::views)) as it was last drawn: a view's or a panel's;
    /// `None` for one not drawn yet and for the params form, which is drawn as rows, not as a tree.
    pub fn view_dom(&self, i: usize) -> Option<&DomNode> {
        let panel = self.inner.views.get(i)?.kind == bench_check::UiEntryKind::Panel;
        let (view, held) = if i == self.inner.chosen {
            (&self.inner.view, &self.inner.panel)
        } else {
            let p = self.inner.parked.get(i)?.as_ref()?;
            (&p.view, &p.panel)
        };
        if panel { held.view().dom() } else { view.dom() }
    }

    /// The tree of panel `i` as it was last rendered, to be solved at another size; `None` for a view and for a panel
    /// not rendered yet.
    pub fn panel_node(&self, i: usize) -> Option<&wb_panel::Node> {
        if self.inner.views.get(i)?.kind != bench_check::UiEntryKind::Panel {
            return None;
        }
        if i == self.inner.chosen {
            self.inner.panel.node()
        } else {
            self.inner.parked.get(i)?.as_ref()?.panel.node()
        }
    }

    /// The cell panel `i` was last solved in, for a picture of it as it was drawn.
    pub fn panel_cell(&self, i: usize) -> Option<(f64, f64)> {
        if i == self.inner.chosen {
            self.inner.panel.cell()
        } else {
            self.inner.parked.get(i)?.as_ref()?.panel.cell()
        }
    }

    /// The Program the views are of: its `let`'s name.
    pub fn program(&self) -> &str {
        &self.inner.part
    }

    /// The `text` hook on the state in force, or why it could not be read (`<code> <message>`).
    pub fn text_hook(&mut self) -> Result<String, String> {
        self.inner.run.text().map_err(|e| format!("{} {}", e.code, e.message))
    }

    /// The Controls the form plays.
    pub fn controls(&self) -> &[Control] {
        &self.inner.controls
    }

    /// The sliders of the generated params form, one per top-level param.
    pub fn sliders(&self) -> Vec<SliderInfo> {
        self.inner.sliders.iter().map(SliderInfo::of).collect()
    }

    /// The nodes of slider `name`'s row in the params form: its range input and its number field (0 for a part the row does
    /// not draw, the range input of a param whose bounds are not literals).
    pub fn slider_nodes(&self, name: &str) -> Option<(u32, u32)> {
        let k = self.inner.sliders.iter().position(|s| s.name == name)?;
        let row = self.inner.slider_rows.get(k)?;
        Some((row.input, row.field))
    }

    /// What a replay of the run compares: its log, hashes and T (`wb play --replay` reads it).
    pub fn record(&self) -> wb_run::RunRecord {
        self.inner.run.record()
    }

    /// A value output of the state in force as JSON, or why it has none.
    pub fn output(&self, name: &str) -> Result<wb_base::Value, String> {
        self.inner.run.output_value(name)
    }

    /// The state in force as JSON, the form `wb run`'s `expect state=` reads a key path at.
    pub fn state_json(&self) -> wb_base::Value {
        self.inner.run.state_json()
    }

    /// One record for Control `control`, delivered as the page delivers one: an event input a millisecond on, and
    /// the run stepped to the instant it lands at, so the state holds what the record says (`wb run` plays a
    /// `.record` Control's fields with it). Err is why the run refused the input or trapped on it.
    pub fn play_record(&mut self, control: &str, value: wb_base::Value) -> Result<(), String> {
        let now = self.inner.run.t();
        let at = now.plus(wb_run::Seconds::MILLI).unwrap_or(now);
        let input = wb_run::Input::event(at, control, value);
        self.inner
            .run
            .input(input)
            .map_err(|e| format!("{} {}", e.code, e.message))?;
        // the input lands at the first instant past its stamp: step there, so `expect state=` reads it at once
        while self.inner.run.t() <= at {
            match self.inner.run.step() {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(e) => return Err(format!("{} {}", e.code, e.message)),
            }
        }
        Ok(())
    }

    /// The Grips of view `i` as it was last drawn: each handle's node id and the addresses its move writes.
    pub fn grip_targets(&self, i: usize) -> Vec<(u32, Vec<String>)> {
        let Some(dom) = self.view_dom(i) else {
            return Vec::new();
        };
        let ck = self.inner.cache.checked();
        let mut out = Vec::new();
        wb_ui::grip_desk::grip_nodes(dom, &mut |id, g| {
            if let Ok(m) = wb_ui::grip_target::read_move(&ck, g) {
                out.push((id, m.targets));
            }
        });
        out
    }

    /// The number the text holds at `address`, read as a native input bound to it reads it; `None` where the target
    /// cannot be written or holds no number.
    pub fn literal_at(&mut self, address: &str) -> Option<f64> {
        let i = &mut *self.inner;
        let mut host = crate::live_host::RunHost {
            run: &mut i.run,
            cache: &mut i.cache,
            provider: &i.owned.provider,
            name: &i.owned.name,
            original: &i.owned.text,
            rebuilds: &mut i.rebuilds,
        };
        wb_ui::grips::bound_value(&mut host, address)
    }
}
