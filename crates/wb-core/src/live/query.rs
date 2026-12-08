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

    /// What a replay of the run compares: its log, hashes and T (`wb play --replay` reads it).
    pub fn record(&self) -> wb_run::RunRecord {
        self.inner.run.record()
    }
}
