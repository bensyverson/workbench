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

    /// What a replay of the composed run compares (`wb play --replay` reads it).
    pub fn record(&self) -> wb_run::WorkbenchRecord {
        self.inner.run.record()
    }
}
