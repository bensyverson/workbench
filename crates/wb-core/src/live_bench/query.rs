//! What a host that is not a browser reads of a workbench's panes (the headless page, `crate::headless`): each pane's
//! rendered layers, the parts' `text` hooks, Controls and sliders, and the run's record. Queries only.

use super::{LiveBench, Shows};
use crate::live::SliderInfo;
use wb_ui::controls::Control;
use wb_ui::dom::DomNode;

/// What one pane of a workbench shows, as a host that prints it reads it.
#[derive(Debug)]
pub enum PaneShows<'a> {
    /// Views, a layer each (the first at the bottom): the part, the view and its rendered tree (`None` while undrawn).
    Layers(Vec<(&'a str, &'a str, Option<&'a DomNode>)>),
    /// A part's `text` hook.
    Part(&'a str),
    /// Every part's `text` hook (`.text`).
    Texts,
    /// The sliders and the parts' Controls (`.controls`), or the sliders alone (`.params`).
    Form,
    /// Every part's state (`.state`), or a generated view the page does not draw yet.
    Other,
}

impl LiveBench {
    /// What pane `i` (in the order of [`views`](Self::views)) shows.
    pub fn pane_shows(&self, i: usize) -> Option<PaneShows<'_>> {
        Some(match self.inner.shows.get(i)? {
            Shows::Layers(_) => PaneShows::Layers(
                self.inner
                    .layers
                    .get(i)
                    .map(|ls| ls.iter().map(|l| (l.part.as_str(), l.view.as_str(), l.dom())).collect())
                    .unwrap_or_default(),
            ),
            Shows::Part(p) => PaneShows::Part(p),
            Shows::Texts => PaneShows::Texts,
            Shows::Controls | Shows::Sliders => PaneShows::Form,
            Shows::States | Shows::NotYet(_) => PaneShows::Other,
        })
    }

    /// What each drawn layer of pane `i` lets a pointer hit, in the order of [`pane_shows`](Self::pane_shows)'s layers that
    /// have a tree.
    pub fn pane_hits(&self, i: usize) -> Vec<wb_run::composed::Hits> {
        let (Some(Shows::Layers(specs)), Some(layers)) = (self.inner.shows.get(i), self.inner.layers.get(i)) else {
            return Vec::new();
        };
        specs
            .iter()
            .zip(layers)
            .filter(|(_, l)| l.dom().is_some())
            .map(|(s, _)| s.hits)
            .collect()
    }

    /// The panels pane `i` stacks: the part, the view, and its tree as last rendered (`None` while unrendered).
    pub fn pane_panels(&self, i: usize) -> Vec<(&str, &str, Option<&wb_panel::Node>)> {
        self.inner.layers.get(i).map_or_else(Vec::new, |ls| {
            ls.iter()
                .filter(|l| l.is_panel())
                .map(|l| (l.part.as_str(), l.view.as_str(), l.panel_node()))
                .collect()
        })
    }

    /// The cell each of [`pane_panels`](Self::pane_panels)'s panels was last solved in, in the same order.
    pub fn pane_panel_cells(&self, i: usize) -> Vec<Option<(f64, f64)>> {
        self.inner.layers.get(i).map_or_else(Vec::new, |ls| {
            ls.iter().filter(|l| l.is_panel()).map(|l| l.panel_cell()).collect()
        })
    }

    /// The parts, in the order `.part` lists them.
    pub fn part_names(&self) -> &[String] {
        self.inner.run.part_names()
    }

    /// The engine part `part`'s hooks play on: the one asked for, the one that ran, and why they differ.
    pub fn engine(&self, part: &str) -> Option<&wb_run::EngineUse> {
        self.inner.run.part(part).map(|run| run.engine())
    }

    /// Part `part`'s `text` hook on its state now, or why it could not be read (`<code> <message>`).
    pub fn text_hook(&mut self, part: &str) -> Result<String, String> {
        self.inner
            .run
            .text(part)
            .map_err(|e| format!("{} {}", e.code, e.message))
    }

    /// The parts' Controls as the `.controls` form plays them.
    pub fn controls(&self) -> &[Control] {
        self.inner.part_controls.as_ref().map_or(&[], |c| c.controls())
    }

    /// The workbench's sliders.
    pub fn sliders(&self) -> Vec<SliderInfo> {
        self.inner.sliders.iter().map(SliderInfo::of).collect()
    }

    /// The generated Controls form as it was last drawn: the rendered tree a person plays, `None` while it is not drawn.
    pub fn controls_dom(&self) -> Option<&DomNode> {
        self.inner.part_controls.as_ref().and_then(|c| c.dom())
    }

    /// The nodes of slider `name`'s row in the `.params` or `.controls` pane: its range input and its number field.
    pub fn slider_nodes(&self, name: &str) -> Option<(u32, u32)> {
        let k = self.inner.sliders.iter().position(|s| s.name == name)?;
        let row = self.inner.slider_rows.get(k)?;
        Some((row.input, row.field))
    }

    /// A part's value output, named `<part>.<output>`, as JSON, or why it has none.
    pub fn output(&self, name: &str) -> Result<wb_base::Value, String> {
        let (part, out) = name.split_once('.').ok_or_else(|| {
            format!(
                "name a part's output as `<part>.<output>`; the parts are {}",
                self.part_names().join(", ")
            )
        })?;
        let run = self
            .inner
            .run
            .part(part)
            .ok_or_else(|| format!("no part `{part}`; the parts are {}", self.part_names().join(", ")))?;
        run.output_value(out)
    }

    /// A part's state as JSON, the form `wb run`'s `expect state=` reads a key path at; `None` for no such part.
    pub fn state_json(&self, part: &str) -> Option<wb_base::Value> {
        self.inner.run.state_json(part)
    }

    /// The Grips of pane `i` as it was last drawn: each handle's node id and the addresses its move writes.
    pub fn grip_targets(&self, i: usize) -> Vec<(u32, Vec<String>)> {
        let ck = self.inner.cache.checked();
        let mut out = Vec::new();
        for l in self.inner.layers.get(i).into_iter().flatten() {
            let Some(dom) = l.dom() else { continue };
            wb_ui::grip_desk::grip_nodes(dom, &mut |id, g| {
                if let Ok(m) = wb_ui::grip_target::read_move(&ck, g) {
                    out.push((id, m.targets));
                }
            });
        }
        out
    }

    /// The number the text holds at `address`, read as a native input bound to it reads it; `None` where the target
    /// cannot be written or holds no number.
    pub fn literal_at(&mut self, address: &str) -> Option<f64> {
        let s = &mut *self.inner;
        let mut p = super::grips::parts!(s);
        let mut host = p.host();
        wb_ui::grips::bound_value(&mut host, address)
    }

    /// What a replay of the composed run compares (`wb play --replay` reads it), with the text of each package file a
    /// rebuild of its log was made on, so the record replays with no other file than the workbench's own.
    pub fn record(&self) -> wb_run::WorkbenchRecord {
        let mut r = self.inner.run.record();
        r.versions = self.inner.owned.record_versions(&r.inputs);
        r
    }
}
