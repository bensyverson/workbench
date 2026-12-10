//! One view of a workbench file's pane (leaf 4jWnye, stage 3): a view cell is one layer, a stack several, the first at
//! the bottom. A layer draws a part's view from its run (its state, and the Program value the part's `let` holds in the
//! text in force), or a part's panel (`-> Box`) solved with the page's own text widths, as the single Program's page
//! does (`live_render`, `wb_ui::panel`). A view's Grips drag through the Grip host the pane gives it
//! (`live_bench::grips`).

use crate::drawn_on::{DrawnOn, Inputs};
use crate::live_bench::layer_box;
use crate::live_host::RunHost;
use crate::live_render::{draw, draw_panel, show};
use crate::nodes::Nodes;
use bench_check::{Checked, UiEntryKind};
use bench_eval::Val;
use wb_abi::Patch;
use wb_ui::control_input::{Routed, route_in};
use wb_ui::controls::Control;
use wb_ui::controls_hold::Held;
use wb_ui::hold_marks::{Marker, Source};
use wb_ui::measure::Measurer;
use wb_ui::node::{Extent, Fit};
use wb_ui::panel::{Click, Outcome as PanelOutcome, Panel};
use wb_ui::render_check::program_controls;
use wb_ui::view::View;

/// One view of a pane: a view cell is one layer, a stack several, the first at the bottom.
pub(crate) struct LayerPane {
    pub part: String,
    pub view: String,
    /// Where the layer's frame sits in the bottom's: a scale and an offset (`[wb.stack]`).
    pub place: Option<(Vec<f64>, Vec<f64>)>,
    ui: View,
    /// The panel, when the entry is one: its box is a `wb-panel` the page sizes (`RESIZE`).
    panel: Option<Panel>,
    /// The size the page reported for a panel's box.
    cell: (f64, f64),
    /// The Controls the part's Program declares, as the panel was last drawn: what its gestures name.
    controls: Vec<Control>,
    /// The first node id of the layer's range.
    first: u32,
    /// The layer's box in its pane.
    host: u32,
    /// The pane the layer's box sits in, marked `wb-fit` and `wb-aspect` when the bottom's frame is uniform.
    pane: u32,
    extent: Option<Extent>,
    /// The style last given to the box, so a redraw patches only a change.
    style: String,
    /// The placement last given to the box — its fractions of the bottom's extent and the bottom's proportions — so a
    /// redraw patches only a change.
    placed: Option<([f64; 4], f64)>,
    /// Why the view is not drawn, while it is not.
    failed: Option<String>,
    /// What the view was last drawn on (the Controls' picks are played into the part's state), which a refresh on the
    /// same skips (it would patch nothing): see [`DrawnOn`].
    drawn_on: Option<DrawnOn>,
    /// The places this view's pointers hold (`hold(<input>, <index>)`, `[gesture.hold]`).
    held: Held,
    /// The version of the page's downs this view was last marked for (`mark_held`).
    marked: Option<u64>,
}

impl LayerPane {
    /// A layer drawing in `host` with node ids from `first`; `panel` when the entry is a panel.
    pub fn new(
        part: &str,
        view: &str,
        place: Option<(Vec<f64>, Vec<f64>)>,
        host: u32,
        pane: u32,
        first: u32,
        panel: bool,
    ) -> Self {
        let span = wb_abi::schema::VIEW_NODE_SPAN;
        LayerPane {
            part: part.to_owned(),
            view: view.to_owned(),
            place,
            ui: View::new(host, first, span),
            panel: panel.then(|| Panel::new(host, first, span)),
            cell: (0.0, 0.0),
            controls: Vec::new(),
            first,
            host,
            pane,
            extent: None,
            style: String::new(),
            placed: None,
            failed: None,
            drawn_on: None,
            held: Held::new(),
            marked: None,
        }
    }

    /// The `Source` of the records this layer's pointer tracker plays: the tracker is one holder of its own, named by the
    /// layer's first node id — unique among the live layers and stable for the layer's life, since a range is reissued
    /// only when `show` rebuilds the layers, after `release_held` has let go of every place they held.
    pub fn source(&self) -> Source {
        Source::Pointer(self.first)
    }

    /// What a pointer event on a plain view sends as holds: the records of a press, a slide, a release or a lost pointer, for
    /// the page to play as the part's. Empty for a panel, which holds nothing.
    pub fn hold(&mut self, ev: &wb_abi::Event) -> Vec<Routed> {
        if self.panel.is_some() {
            return Vec::new();
        }
        self.held.route(&self.controls, &self.ui, ev)
    }

    /// Whether this pointer holds a place of the view.
    pub fn holds_pointer(&self, pointer: u32) -> bool {
        self.held.holds_pointer(pointer)
    }

    /// Lets go of every place the view's pointers hold: the up of each, for a view that goes while a pointer is down.
    pub fn release_all(&mut self) -> Vec<Routed> {
        self.held.release_all(&self.controls)
    }

    /// Draws the hold elements held that `marker` (made at `version` of the page's downs) says are: the patches for the marks
    /// that changed. Nothing when the view was marked for this version already, or is a panel.
    pub fn mark_held(&mut self, version: u64, marker: impl FnOnce(Vec<Control>) -> Marker) -> Vec<Patch> {
        // a view not drawn yet knows no Control: it is marked once it is
        if self.panel.is_some() || self.controls.is_empty() || self.marked == Some(version) {
            return Vec::new();
        }
        self.marked = Some(version);
        self.ui.set_held(marker(self.controls.clone()))
    }

    /// The frame extent the view drew in last.
    pub fn extent(&self) -> Option<Extent> {
        self.extent
    }

    /// The layer's own view of the page's nodes: the Grips an event on `target` may be subject to.
    pub fn view(&self) -> &View {
        &self.ui
    }

    /// The rendered tree the layer last drew: its panel's, or its view's.
    pub fn dom(&self) -> Option<&wb_ui::dom::DomNode> {
        match &self.panel {
            Some(p) => p.view().dom(),
            None => self.ui.dom(),
        }
    }

    /// The tree the layer's panel last rendered, to be solved at another size.
    pub fn panel_node(&self) -> Option<&wb_panel::Node> {
        self.panel.as_ref()?.node()
    }

    /// The cell the layer's panel was last solved in.
    pub fn panel_cell(&self) -> Option<(f64, f64)> {
        self.panel.as_ref()?.cell()
    }

    /// Whether the layer draws a panel.
    pub fn is_panel(&self) -> bool {
        self.panel.is_some()
    }

    /// Whether `node` is the layer's box or one it made.
    pub fn owns(&self, node: u32) -> bool {
        node == self.host || (self.first..self.first + wb_abi::schema::VIEW_NODE_SPAN).contains(&node)
    }

    /// The layer's box.
    pub fn host(&self) -> u32 {
        self.host
    }

    /// The panel's box has a size (CSS pixels): it is solved again. Nothing for a view.
    pub fn resize(&mut self, cell: (f64, f64), m: &mut Measurer, nodes: &mut Nodes) -> Vec<Patch> {
        self.cell = cell;
        let Some(panel) = &mut self.panel else {
            return Vec::new();
        };
        let outcome = panel.resize(cell, m);
        self.panel_patches(outcome, nodes)
    }

    /// The widths the page measured came: the panel is solved again for them.
    pub fn settle(&mut self, m: &mut Measurer, nodes: &mut Nodes) -> Vec<Patch> {
        let Some(panel) = &mut self.panel else {
            return Vec::new();
        };
        let outcome = panel.settle(m);
        self.panel_patches(outcome, nodes)
    }

    /// A press on the panel's box.
    pub fn down(&mut self, target: u32) {
        if let Some(panel) = &mut self.panel {
            panel.down(target);
        }
    }

    /// A slider's input or change (`commit`) on the panel: whether it plays (`Panel::slide`); a plain view's always does.
    pub fn slide(&mut self, target: u32, commit: bool) -> bool {
        self.panel.as_mut().is_none_or(|p| p.slide(target, commit))
    }

    /// Whether a redraw lost the panel's slider drag in flight since last asked (`Panel::take_lost_drag`).
    pub fn take_lost_drag(&mut self) -> bool {
        self.panel.as_mut().is_some_and(|p| p.take_lost_drag())
    }

    /// A click on the panel: a tab's choice is the page's own (its patches); a box with a gesture is for the page to play
    /// (`route`).
    pub fn click(&mut self, target: u32) -> Click {
        self.panel.as_mut().map_or(Click::Nothing, |p| p.click(target, true))
    }

    /// What an event on the layer's node sends: a click on a box with `send`, a slider or field with `play`, as the single
    /// Program's page routes them (`wb_ui::control_input`), over the Controls the part's Program declares. A panel and a
    /// plain view route alike.
    pub fn route(&self, ck: &Checked, ev: &wb_abi::Event) -> Option<Routed> {
        let view = self.panel.as_ref().map_or(&self.ui, Panel::view);
        // a panel has no frame; a plain view's click says where it happened in its frame (`[gesture.send]`)
        let extent = self.panel.is_none().then_some(self.extent.as_ref()).flatten();
        route_in(ck, view, &self.controls, ev, extent).ok().flatten()
    }

    /// The patches a panel's outcome comes to. A panel whose tree has a mistake is replaced by its first finding.
    fn panel_patches(&mut self, outcome: PanelOutcome, nodes: &mut Nodes) -> Vec<Patch> {
        match outcome {
            PanelOutcome::Idle | PanelOutcome::Waiting => Vec::new(),
            PanelOutcome::Drawn(patches) => patches,
            PanelOutcome::Failed { diagnostics, patches } => {
                let said = diagnostics
                    .first()
                    .map_or_else(String::new, |d| format!("{}: {} ({})", d.code, d.message, d.fix));
                let mut out = patches;
                nodes.take();
                nodes.el_text(self.host, "p", &[("class", "wb-stopped")], &said);
                out.extend(nodes.take());
                out
            }
            PanelOutcome::TooBig(t) => {
                nodes.take();
                nodes.el_text(
                    self.host,
                    "p",
                    &[("class", "wb-stopped")],
                    &format!("the panel makes {} nodes, more than a panel may hold", t.nodes),
                );
                nodes.take()
            }
        }
    }

    /// Draws the layer on its part's `state` in force. The message says why it cannot be drawn.
    fn draw(
        &mut self,
        host: &mut RunHost<'_, '_>,
        state: &Val,
        m: &mut Measurer,
        nodes: &mut Nodes,
    ) -> Result<Vec<Patch>, String> {
        let kind = host.cache.with(|_, p| {
            p.ui_items_of(p.root_of(&self.part)?)
                .iter()
                .find(|i| i.entry.name == self.view && matches!(i.entry.kind, UiEntryKind::View | UiEntryKind::Panel))
                .map(|i| i.entry.kind)
        });
        let Some(kind) = kind else {
            return Err(format!("no view `{}`", self.view));
        };
        if (kind == UiEntryKind::Panel) != self.panel.is_some() {
            return Err(format!(
                "`{}` is now a {}: the page shows it afresh at the next open",
                self.view,
                if kind == UiEntryKind::Panel { "panel" } else { "view" }
            ));
        }
        let pv = host
            .cache
            .with(|_, p| p.program_value(&self.part).cloned())
            .ok_or_else(|| format!("the Program of `{}` is gone", self.part))?;
        let controls = host
            .cache
            .with(|ck, p| program_controls(ck, p, p.root_of(&self.part)?))
            .unwrap_or_default();
        if self.panel.is_some() {
            let read = draw_panel(host, &self.part, &self.view, state, &pv, &controls)?;
            self.controls = controls;
            let cell = self.cell;
            let outcome = self.panel.as_mut().map(|p| p.render(read, cell, m));
            return Ok(outcome.map_or_else(Vec::new, |o| self.panel_patches(o, nodes)));
        }
        self.controls = controls;
        let drawn = host
            .cache
            .with(|ck, p| draw(ck, p, &self.part, &self.view, state, &pv))?;
        let ck = host.cache.checked();
        let (patches, _findings) = show(&mut self.ui, &ck, host, &drawn, &self.controls)?;
        self.extent = drawn.extent;
        Ok(patches)
    }

    /// Draws the layer; one that cannot be drawn says why in its box, once, and is drawn again when it can.
    pub fn refresh(
        &mut self,
        host: &mut RunHost<'_, '_>,
        files: &str,
        state: Option<Val>,
        m: &mut Measurer,
        nodes: &mut Nodes,
    ) -> Vec<Patch> {
        let on = state.as_ref().map(|s| {
            let ck = host.cache.checked();
            let inputs = Inputs {
                text: host.cache.text(),
                files,
                cell: self.cell,
                canvases: Vec::new(),
                params: host.cache.set(),
            };
            DrawnOn::new(&ck, &self.view, inputs, s, self.drawn_on.as_ref())
        });
        if self.failed.is_none()
            && let (Some(now), Some(was)) = (&on, &self.drawn_on)
            && now.same(was)
        {
            return Vec::new();
        }
        self.drawn_on = None;
        let drawn = match &state {
            Some(s) => self.draw(host, s, m, nodes),
            None => Err(format!("no part `{}`", self.part)),
        };
        if drawn.is_ok() {
            self.drawn_on = on;
        }
        match drawn {
            Ok(patches) if self.failed.is_none() => patches,
            Ok(_) => {
                // it draws again: the view's diff state is dropped with the message, and drawn afresh
                self.failed = None;
                let mut out = self.ui.reset();
                if let Some(s) = &state {
                    out.extend(self.draw(host, s, m, nodes).unwrap_or_default());
                }
                out
            }
            Err(message) if self.failed.as_deref() == Some(message.as_str()) => Vec::new(),
            Err(message) => {
                let out = self.ui.reset();
                nodes.el_text(self.host, "p", &[("class", "wb-stopped")], &message);
                self.failed = Some(message);
                out
            }
        }
    }

    /// The placement of the layer's box in its pane: the hits it takes, and for a stacked layer where its frame lies in
    /// the bottom's extent. Patched only when it changed.
    pub fn restyle(&mut self, nodes: &mut Nodes, bottom: Option<Extent>) {
        let (style, placed) = self.layout(bottom);
        let restyled = style != self.style;
        if restyled {
            nodes.attr(self.host, "style", &style);
            self.style = style;
        }
        if placed != self.placed {
            let was_placed = self.placed.is_some();
            self.placed = placed;
            match placed {
                None => {
                    // a uniform layer carries no style of its own: the pixels on the box are the page's, and go with the placement
                    if was_placed && !restyled {
                        nodes.attr(self.host, "style", "");
                    }
                    for name in ["wb-fx", "wb-fy", "wb-fw", "wb-fh"] {
                        nodes.remove_attr(self.host, name);
                    }
                    nodes.remove_attr(self.pane, "wb-fit");
                    nodes.remove_attr(self.pane, "wb-aspect");
                }
                Some((f, aspect)) => {
                    for (name, v) in [("wb-fx", f[0]), ("wb-fy", f[1]), ("wb-fw", f[2]), ("wb-fh", f[3])] {
                        nodes.attr(self.host, name, &v.to_string());
                    }
                    nodes.attr(self.pane, "wb-fit", "uniform");
                    nodes.attr(self.pane, "wb-aspect", &aspect.to_string());
                }
            }
        }
    }

    /// The style and the placement of the layer's box: where its extent lies in the bottom's, as percents of the pane
    /// for a stretched bottom that fills it, else as fractions of the bottom's extent for the page to place inside the
    /// bottom's letterboxed drawing (`fitLayers`).
    fn layout(&self, bottom: Option<Extent>) -> (String, Option<([f64; 4], f64)>) {
        let (Some(place), Some(mine), Some(b)) = (&self.place, self.extent, bottom) else {
            return (String::new(), None);
        };
        let Some(f) = layer_box(place, &mine, &b) else {
            return (String::new(), None);
        };
        if b.fit != Fit::Uniform {
            let pct = |x: f64| x * 100.0;
            return (
                format!(
                    "left:{:.4}%;top:{:.4}%;width:{:.4}%;height:{:.4}%",
                    pct(f[0]),
                    pct(f[1]),
                    pct(f[2]),
                    pct(f[3])
                ),
                None,
            );
        }
        // a uniform bottom letterboxes its drawing in the pane: the fractions are of the fitted drawing, which only the
        // page knows the size of, so the style is the page's to write
        let aspect = (b.max[0] - b.min[0]) / (b.max[1] - b.min[1]);
        (String::new(), Some((f, aspect)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform() -> Extent {
        Extent {
            min: [0.0, 0.0],
            max: [10.0, 10.0],
            y_up: false,
            fit: Fit::Uniform,
        }
    }

    /// A uniform bottom's layer carries no style, the page writes its pixels; when the placement goes the page's pixel
    /// style must be cleared though the style held was already empty.
    #[test]
    fn a_layer_placed_on_a_uniform_bottom_clears_the_pages_style_when_its_placement_goes() {
        let mut pane = LayerPane::new("p", "v", Some((vec![1.0], vec![0.0])), 7, 6, 200, false);
        pane.extent = Some(uniform());
        let mut nodes = Nodes::new(300);
        pane.restyle(&mut nodes, Some(uniform()));
        assert!(pane.placed.is_some());
        nodes.take();
        pane.restyle(&mut nodes, None);
        assert!(pane.placed.is_none());
        let cleared = nodes
            .take()
            .into_iter()
            .any(|p| matches!(p, Patch::Attr { id: 7, name, value } if name == "style" && value.is_empty()));
        assert!(cleared, "the box's style is written empty");
    }

    /// rev78: a placement that only moves (the bottom's extent changed, still uniform) leaves the page's pixel style alone.
    #[test]
    fn a_placement_that_moves_does_not_clear_the_pages_style() {
        let mut pane = LayerPane::new("p", "v", Some((vec![1.0], vec![0.0])), 7, 6, 200, false);
        pane.extent = Some(uniform());
        let mut nodes = Nodes::new(300);
        pane.restyle(&mut nodes, Some(uniform()));
        nodes.take();
        let mut wider = uniform();
        wider.max = [20.0, 10.0];
        pane.restyle(&mut nodes, Some(wider));
        assert!(pane.placed.is_some());
        let cleared = nodes
            .take()
            .into_iter()
            .any(|p| matches!(p, Patch::Attr { id: 7, name, .. } if name == "style"));
        assert!(!cleared, "no style patch while the layer is still placed");
    }
}
