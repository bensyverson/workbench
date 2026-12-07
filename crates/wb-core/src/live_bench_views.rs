//! What a workbench file's panes draw of its parts' `ui` blocks (leaf 4jWnye, stage 3): a `<part>.view.<view>` cell's view,
//! a stack's layers laid in one box by the frame path (`[wb.stack]`), and the part's Controls as one generated form
//! (`[wb.page]`, `.controls`). A view is drawn from the part's run: its state, and the Program value the part's `let`
//! holds in the text in force. A view's Grips are drawn and do not drag yet (the workbench has no text edit of its own).

use crate::live_host::Cache;
use crate::live_render::draw;
use crate::nodes::Nodes;
use bench_check::UiEntryKind;
use std::collections::BTreeMap;
use wb_abi::{Event, Patch};
use wb_run::{Composed, Input, RunError, Seconds, WorkbenchRun};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::keys::{KeyState, Pressed, declared_key_map};
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::Extent;
use wb_ui::play::{Phase, Player, Seams, WriteProblem};
use wb_ui::render_check::program_controls;
use wb_ui::view::View;

/// One view of a pane: a view cell is one layer, a stack several, the first at the bottom.
pub(crate) struct LayerPane {
    pub part: String,
    pub view: String,
    /// Where the layer's frame sits in the bottom's: a scale and an offset (`[wb.stack]`).
    pub place: Option<(Vec<f64>, Vec<f64>)>,
    ui: View,
    /// The layer's box in its pane.
    host: u32,
    extent: Option<Extent>,
    /// The style last given to the box, so a redraw patches only a change.
    style: String,
    /// Why the view is not drawn, while it is not.
    failed: Option<String>,
}

impl LayerPane {
    /// A layer drawing in `host` with node ids from `first`.
    pub fn new(part: &str, view: &str, place: Option<(Vec<f64>, Vec<f64>)>, host: u32, first: u32) -> Self {
        LayerPane {
            part: part.to_owned(),
            view: view.to_owned(),
            place,
            ui: View::new(host, first, wb_abi::schema::VIEW_NODE_SPAN),
            host,
            extent: None,
            style: String::new(),
            failed: None,
        }
    }

    /// The frame extent the view drew in last.
    pub fn extent(&self) -> Option<Extent> {
        self.extent
    }

    /// Draws the layer on its part's state in force. The message says why it cannot be drawn.
    pub fn draw(&mut self, cache: &Cache<'_>, run: &WorkbenchRun<'_>) -> Result<Vec<Patch>, String> {
        let part = run.part(&self.part).ok_or_else(|| format!("no part `{}`", self.part))?;
        let state = part.state();
        let is_view = cache.with(|_, p| {
            p.ui_items()
                .iter()
                .any(|i| i.entry.name == self.view && i.entry.kind == UiEntryKind::View)
        });
        if !is_view {
            return Err(format!(
                "`{}` is a panel: the workbench page draws views, not panels, yet",
                self.view
            ));
        }
        let pv = cache
            .with(|_, p| p.program_value(&self.part).cloned())
            .ok_or_else(|| format!("the Program of `{}` is gone", self.part))?;
        let drawn = cache.with(|ck, p| draw(ck, p, &self.view, &state, &pv))?;
        let landed = land(&drawn.node, drawn.extent.as_ref(), &Options::default());
        self.extent = drawn.extent;
        self.ui
            .show(landed.dom)
            .map_err(|t| format!("the view makes {} nodes, more than a view may hold", t.nodes))
    }

    /// Draws the layer; one that cannot be drawn says why in its box, once, and is drawn again when it can.
    pub fn refresh(&mut self, cache: &Cache<'_>, run: &WorkbenchRun<'_>, nodes: &mut Nodes) -> Vec<Patch> {
        match self.draw(cache, run) {
            Ok(patches) if self.failed.is_none() => patches,
            Ok(_) => {
                // it draws again: the view's diff state is dropped with the message, and drawn afresh
                self.failed = None;
                let mut out = self.ui.reset();
                out.extend(self.draw(cache, run).unwrap_or_default());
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

    /// The CSS of the layer's box in its pane: the hits it takes, and for a stacked layer where its frame lies in the
    /// bottom's extent. Patched only when it changed.
    pub fn restyle(&mut self, nodes: &mut Nodes, bottom: Option<Extent>) {
        let style = self.css(bottom);
        if style != self.style {
            nodes.attr(self.host, "style", &style);
            self.style = style;
        }
    }

    fn css(&self, bottom: Option<Extent>) -> String {
        let (Some((scale, offset)), Some(mine), Some(b)) = (&self.place, self.extent, bottom) else {
            return String::new();
        };
        let at = |v: &[f64], i: usize| v.get(i).or_else(|| v.first()).copied().unwrap_or(0.0);
        let map = |p: [f64; 2]| [p[0] * at(scale, 0) + at(offset, 0), p[1] * at(scale, 1) + at(offset, 1)];
        let (lo, hi) = (map(mine.min), map(mine.max));
        let (bw, bh) = (b.max[0] - b.min[0], b.max[1] - b.min[1]);
        if bw <= 0.0 || bh <= 0.0 {
            return String::new();
        }
        let (x0, x1) = (lo[0].min(hi[0]), lo[0].max(hi[0]));
        let (y0, y1) = (lo[1].min(hi[1]), lo[1].max(hi[1]));
        let left = (x0 - b.min[0]) / bw * 100.0;
        let width = (x1 - x0) / bw * 100.0;
        let top = if b.y_up {
            (b.max[1] - y1) / bh * 100.0
        } else {
            (y0 - b.min[1]) / bh * 100.0
        };
        let height = (y1 - y0) / bh * 100.0;
        format!("left:{left:.4}%;top:{top:.4}%;width:{width:.4}%;height:{height:.4}%")
    }
}

/// The records a Controls' player decided to log; a workbench Control writes no text yet, so every target is refused.
#[derive(Default)]
struct Deliveries {
    sent: Vec<(String, Record)>,
}

impl Seams for Deliveries {
    fn deliver(&mut self, control: &str, record: &Record, _phase: Phase) {
        self.sent.push((control.to_owned(), record.clone()));
    }

    fn write_problem(&mut self, to: &str) -> Option<WriteProblem> {
        Some(WriteProblem {
            code: "H012".to_owned(),
            message: format!("`{to}`: a workbench's Control does not write the text yet"),
        })
    }

    fn preview(&mut self, _to: &str, _value: wb_base::Literal) {}

    fn commit(&mut self, to: &str, _value: wb_base::Literal) -> Result<(), WriteProblem> {
        Err(WriteProblem {
            code: "H012".to_owned(),
            message: format!("`{to}`: a workbench's Control does not write the text yet"),
        })
    }
}

/// The parts' Controls as one generated form, named `<part>.<control>` on the page (`[wb.page]`), and what plays them.
pub(crate) struct PartControls {
    player: Player<Deliveries>,
    held: Held,
    shown: BTreeMap<(String, Option<String>), Field>,
    ui: View,
    /// Each Control's name on the page, and the inputs (`<part>.<input>`) its records play.
    targets: BTreeMap<String, Vec<String>>,
    /// The first play of the last event the run refused (or that made no value to play): the pane says it (`LiveBench::settle`).
    pub refused: Option<RunError>,
    /// The Controls' keys, by the page's names: which code plays what, and which are held.
    keys: KeyState<'static>,
}

impl PartControls {
    /// The Controls the composition leaves to the page (`Composed::page_controls`, `hidden`), drawn in `host` with node
    /// ids from `first`: each part's own Controls named `<part>.<control>` (except one `.hide` took away, or one a page
    /// wire plays instead), and each shared Control once, under the name the page wire gives it. `None` when none has a
    /// form.
    pub fn new(cache: &Cache<'_>, composed: &Composed, host: u32, first: u32) -> Option<PartControls> {
        let mut all: Vec<Control> = Vec::new();
        let mut targets: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let shared = |part: &str, control: &str| {
            composed
                .page_controls
                .iter()
                .any(|c| c.targets.iter().any(|t| *t == format!("{part}.{control}")))
        };
        cache.with(|ck, program| {
            let declared = program_controls(ck, program).unwrap_or_default();
            for part in composed.parts.iter().map(|p| p.name.as_str()) {
                let Some(lang) = wb_run::language_of(ck, program, part) else {
                    continue;
                };
                let root = lang.info.root;
                let own: Vec<String> = program
                    .ui_items()
                    .iter()
                    .filter(|i| {
                        i.entry.kind == UiEntryKind::Control
                            && ck.uis.iter().any(|u| u.decl == i.block && u.root == root)
                    })
                    .map(|i| i.entry.name.clone())
                    .collect();
                for c in declared.iter().filter(|c| own.contains(&c.name)) {
                    let key = format!("{part}.{}", c.name);
                    if !composed.hidden.contains(&key) && !shared(part, &c.name) {
                        targets.insert(key.clone(), vec![key.clone()]);
                        all.push(Control { name: key, ..c.clone() });
                    }
                    // a Control the page shares is declared by its owner, once, where the owner declares it
                    for pc in composed
                        .page_controls
                        .iter()
                        .filter(|p| p.owner == part && p.control == c.name)
                    {
                        targets.insert(pc.name.clone(), pc.targets.clone());
                        all.push(Control {
                            name: pc.name.clone(),
                            ..c.clone()
                        });
                    }
                }
            }
        });
        if all.iter().all(|c| matches!(c.kind, wb_ui::controls::Kind::Record)) {
            return None;
        }
        let keys = KeyState::owned(all.clone(), declared_key_map(&all));
        Some(PartControls {
            keys,
            player: Player::new(all, Deliveries::default()),
            held: Held::new(),
            shown: BTreeMap::new(),
            ui: View::new(host, first, wb_abi::schema::VIEW_NODE_SPAN),
            targets,
            refused: None,
        })
    }

    /// The form, drawn on the last value played of each Control.
    pub fn draw(&mut self) -> Result<Vec<Patch>, String> {
        let controls = self.player.controls().to_vec();
        let shown_map = &self.shown;
        let shown = |c: &str, k: Option<&str>| shown_map.get(&(c.to_owned(), k.map(str::to_owned))).cloned();
        let node = controls_view(&controls, &shown);
        let value = value_of(&controls, &shown);
        let options = options_of(&controls, &shown);
        let opts = Options {
            value_of: Some(&value),
            options_of: Some(&options),
        };
        self.ui
            .render(&node, None, &opts)
            .map(|r| r.patches)
            .map_err(|t| format!("the controls make {} nodes, more than a view may hold", t.nodes))
    }

    /// An event on the form: what it plays goes into the run as inputs of the part's Event input, a millisecond on, and the
    /// instant they make runs. Whether the event was the form's at all, and the patches that redraw it.
    pub fn event(&mut self, ck: &bench_check::Checked, run: &mut WorkbenchRun<'_>, ev: &Event) -> Option<Vec<Patch>> {
        use wb_abi::schema::event;
        let routed: Vec<Routed> = match ev.kind {
            event::INPUT | event::CHANGE_VALUE | event::ACTIVATE => {
                match route(ck, &self.ui, self.player.controls(), ev) {
                    Ok(Some(r)) => vec![r],
                    _ => return None,
                }
            }
            event::POINTER_DOWN | event::POINTER_UP | event::POINTER_CANCEL => {
                let r = self.held.route(self.player.controls(), &self.ui, ev);
                if r.is_empty() {
                    return None;
                }
                r
            }
            _ => return None,
        };
        Some(self.play(run, routed))
    }

    /// Plays what the form or a key made: each record goes into the run as an input of the part's Event input, a millisecond
    /// on, and the instant they make runs. The patches that redraw the form.
    fn play(&mut self, run: &mut WorkbenchRun<'_>, routed: Vec<Routed>) -> Vec<Patch> {
        for r in routed {
            if let Routed::Control { control, record, phase } = r {
                if let Some(f) = record.get("value") {
                    let key = match record.get("key") {
                        Some(Field::Str(k)) => Some(k.clone()),
                        _ => None,
                    };
                    self.shown.insert((control.clone(), key), f.clone());
                }
                let _ = self.player.play(&control, &record, phase);
            }
        }
        self.refused = None;
        for (control, record) in std::mem::take(&mut self.player.seams.sent) {
            let value = match wb_base::parse(&record.json()) {
                Ok(v) => v,
                Err(e) => {
                    self.refused.get_or_insert(RunError {
                        code: wb_run::codes::N012,
                        message: format!("the Control `{control}` played a value the run cannot read: {e:?}"),
                        t: None,
                    });
                    continue;
                }
            };
            let now = run.t();
            let t = now.plus(Seconds::MILLI).unwrap_or(now);
            // every input of one record is logged at the same instant, which then runs once
            let mut logged = false;
            for input in self.targets.get(&control).into_iter().flatten() {
                match run.input(Input::event(t, input, value.clone())) {
                    Ok(()) => logged = true,
                    Err(e) => {
                        self.refused.get_or_insert(e);
                    }
                }
            }
            if logged {
                run.run_until(t);
            }
        }
        self.draw().unwrap_or_default()
    }

    /// The codes the Controls take, for the page to match a key against.
    pub fn key_table(&self) -> wb_abi::KeyTable {
        crate::live::key_play::table_of(self.keys.map())
    }

    /// Whether the page waits for its first gesture before a key plays.
    pub fn locked(&self) -> bool {
        self.keys.locked()
    }

    pub fn unlock(&mut self) {
        self.keys.unlock();
    }

    /// A key the page sent (a code going down or up) or the window losing focus: what it plays goes into the run. `None` when
    /// the key is no Control's.
    pub fn key_event(&mut self, run: &mut WorkbenchRun<'_>, ev: &Event) -> Option<Vec<Patch>> {
        use wb_abi::schema::event;
        let made = match ev.kind {
            event::KEY_DOWN | event::KEY_UP => match self.keys.press(&ev.value, ev.kind == event::KEY_DOWN) {
                Pressed::Record { control, record } => vec![(control, record)],
                _ => return None,
            },
            _ => self.keys.release(),
        };
        let routed: Vec<Routed> = made
            .into_iter()
            .map(|(control, record)| Routed::Control {
                control: self.player.controls()[control].name.clone(),
                record,
                phase: Phase::Commit,
            })
            .collect();
        (!routed.is_empty()).then(|| self.play(run, routed))
    }
}
