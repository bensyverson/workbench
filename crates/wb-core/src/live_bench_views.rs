//! What a workbench file's Controls draw (leaf 4jWnye, stage 3): the parts' Controls as one generated form
//! (`[wb.page]`, `.controls`), played into the composed run. The views and panels of the other panes are
//! `live_bench_layer`.

use crate::live_host::Cache;
use bench_check::UiEntryKind;
use std::collections::BTreeMap;
use wb_abi::{Event, Patch};
use wb_run::{Composed, Input, RunError, Seconds, WorkbenchRun};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::keys::{KeyState, Pressed, declared_key_map};
use wb_ui::lower::Options;
use wb_ui::play::{Phase, Player, Seams, WriteProblem};
use wb_ui::render_check::program_controls;
use wb_ui::view::View;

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
        let (all, targets) = Self::declared(cache, composed);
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

    /// The Controls the page shows for the parts, as the packages' `ui` blocks declare them, and whom each plays into.
    pub fn declared(cache: &Cache<'_>, composed: &Composed) -> (Vec<Control>, BTreeMap<String, Vec<String>>) {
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
        (all, targets)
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
