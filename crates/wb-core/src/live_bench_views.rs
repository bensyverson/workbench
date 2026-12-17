//! What a workbench file's Controls draw (leaf 4jWnye, stage 3): the parts' Controls as one generated form
//! (`[wb.page]`, `.controls`), played into the composed run. The views and panels of the other panes are
//! `live_bench_layer`.

use crate::files::Picked;
use crate::live::LABEL_TRAPPED;
use crate::live_bench::run_crossings;
use crate::live_host::Cache;
use bench_check::UiEntryKind;
use std::collections::BTreeMap;
use wb_abi::schema::severity;
use wb_abi::{Event, Patch, RunDiag};
use wb_base::Literal;
use wb_run::{Composed, Input, RunError, Seconds, WorkbenchRun};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::controls_hold::Held;
use wb_ui::controls_view::{controls_view_noted, options_of, value_of};
use wb_ui::hold_marks::{Downs, Marker, Source};
use wb_ui::keys::{KeyState, Pressed, declared_key_map};
use wb_ui::lower::Options;
use wb_ui::play::{Phase, Player, Seams, WriteProblem};
use wb_ui::view::View;

/// The identity of the page's generated form pointer tracker (`PartControls::held`): plays from it are one holder of a
/// button. The page keeps one player of Controls, and the panels-only variant routes no pointer event; a view layer's
/// tracker is named by its first node id (`live_bench_layer`), a node id being never 0.
pub(crate) const FORM_POINTER: u32 = 0;

/// What the Controls' player decided: the records to log, and the writes of the Controls with a target, in order.
#[derive(Default)]
struct Deliveries {
    sent: Vec<(String, Record)>,
    writes: Vec<Write>,
}

/// A write a Control with `to:` made: a preview of a part's literal, or the commit that ends its gesture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Write {
    pub to: String,
    /// What to write; none for a release the player judged no value for (the gesture still ends).
    pub literal: Option<Literal>,
    pub release: bool,
}

impl Seams for Deliveries {
    fn deliver(&mut self, control: &str, record: &Record, _phase: Phase) {
        self.sent.push((control.to_owned(), record.clone()));
    }

    // whether a target can be written is the page's to say, when it writes (`Inner::write_to`): the player is told every
    // target can, and a write the text refuses is reported there
    fn write_problem(&mut self, _to: &str) -> Option<WriteProblem> {
        None
    }

    fn preview(&mut self, to: &str, value: Literal) {
        self.writes.push(Write {
            to: to.to_owned(),
            literal: Some(value),
            release: false,
        });
    }

    fn commit(&mut self, to: &str, value: Literal) -> Result<(), WriteProblem> {
        self.writes.push(Write {
            to: to.to_owned(),
            literal: Some(value),
            release: true,
        });
        Ok(())
    }
}

/// The parts' Controls as one generated form, named `<part>.<control>` on the page (`[wb.page]`), and what plays them.
pub(crate) struct PartControls {
    player: Player<Deliveries>,
    held: Held,
    shown: BTreeMap<(String, Option<String>), Field>,
    /// Why the last files given to each `.file` Control were refused.
    file_notes: BTreeMap<String, String>,
    /// The file each `.file` Control's form names (`files.rs`).
    picked: BTreeMap<String, Picked>,
    ui: View,
    /// Each Control's name on the page, and the inputs (`<part>.<input>`) its records play.
    targets: BTreeMap<String, Vec<String>>,
    /// The first play of the last event the run refused (or that made no value to play): the pane says it (`LiveBench::settle`).
    pub refused: Option<RunError>,
    /// The last crossings run a Control's play made: whether it settled within its budget (`Some`), `None`
    /// when none ran since the run took it; `LiveBench` takes it, as it takes `refused`.
    pub(crate) crossings: Option<bool>,
    /// The Controls' keys, by the page's names: which code plays what, and which are held.
    keys: KeyState<'static>,
    /// What each Control with `to:` shows: the literal its target holds in the text in force.
    target_now: BTreeMap<String, Field>,
    /// The page's name of each shared Control, by the `<part>.<input>` it plays.
    shared: BTreeMap<String, String>,
    /// Whether the page draws the form: a player made only for the parts' panels draws nothing and takes no key.
    form: bool,
    /// The version of `Player::downs` the form was last marked held for (`mark_form`).
    marked: Option<u64>,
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
        Some(Self::made(all, targets, keys, composed, (host, first), true))
    }

    /// The parts' Controls as a player with no form, for the panels that play them where the page draws none (or one that
    /// leaves a record Control out). `None` when no part has a Control.
    pub fn for_panels(cache: &Cache<'_>, composed: &Composed) -> Option<PartControls> {
        let (all, targets) = Self::declared(cache, composed);
        if all.is_empty() {
            return None;
        }
        let keys = KeyState::owned(all.clone(), BTreeMap::new());
        Some(Self::made(all, targets, keys, composed, (0, 0), false))
    }

    fn made(
        all: Vec<Control>,
        targets: BTreeMap<String, Vec<String>>,
        keys: KeyState<'static>,
        composed: &Composed,
        (host, first): (u32, u32),
        form: bool,
    ) -> PartControls {
        let shared = composed
            .page_controls
            .iter()
            .flat_map(|c| c.targets.iter().map(|t| (t.clone(), c.name.clone())))
            .collect();
        PartControls {
            keys,
            player: Player::new(all, Deliveries::default()),
            held: Held::new(),
            shown: BTreeMap::new(),
            file_notes: BTreeMap::new(),
            picked: BTreeMap::new(),
            ui: View::new(host, first, wb_abi::schema::VIEW_NODE_SPAN),
            targets,
            refused: None,
            crossings: None,
            target_now: BTreeMap::new(),
            shared,
            form,
            marked: None,
        }
    }

    /// The page's name of `control` of `part`: the shared Control that plays it, or the part's own `<part>.<control>`;
    /// none when the page leaves it out (`.hide`).
    pub(crate) fn page_name(&self, part: &str, control: &str) -> Option<String> {
        let key = format!("{part}.{control}");
        let name = self.shared.get(&key).cloned().unwrap_or(key);
        self.player.controls().iter().any(|c| c.name == name).then_some(name)
    }

    /// What a part's panel or view routed (a record for one of the part's Controls, by the name the part's `ui` block gives
    /// it), played as the form's would: into the run, or the text for a Control with `to:`. The patches that redraw the form.
    /// The records are a pointer's, and `source` is the pointer tracker's (`LayerPane::source`, the form's `FORM_POINTER`);
    /// a part's keys come through `key_event`.
    pub fn play_in(
        &mut self,
        part: &str,
        run: &mut WorkbenchRun<'_>,
        routed: Vec<Routed>,
        source: Source,
    ) -> Vec<Patch> {
        let routed = routed
            .into_iter()
            .filter_map(|r| match r {
                Routed::Control { control, record, phase } => Some(Routed::Control {
                    control: self.page_name(part, &control)?,
                    record,
                    phase,
                }),
                Routed::Target { .. } => None,
            })
            .collect();
        self.play(run, routed, source)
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
                // a Control's `to:` is read over the part's own Program, which a second part of one builder is not the first of
                let declared: Vec<Control> = own
                    .iter()
                    .filter_map(|n| Control::read(ck, &program.control_decl_for(n, part).ok()??))
                    .collect();
                for c in &declared {
                    let key = format!("{part}.{}", c.name);
                    if !composed.hidden.contains(&key) && !shared(part, &c.name) {
                        // a Control with a target plays no input: its record is written to the text
                        let plays = if c.to.is_some() { Vec::new() } else { vec![key.clone()] };
                        targets.insert(key.clone(), plays);
                        all.push(Control { name: key, ..c.clone() });
                    }
                    // a Control the page shares is declared by its owner, once, where the owner declares it
                    for pc in composed
                        .page_controls
                        .iter()
                        .filter(|p| p.owner == part && p.control == c.name)
                    {
                        let plays = if c.to.is_some() { Vec::new() } else { pc.targets.clone() };
                        targets.insert(pc.name.clone(), plays);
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

    /// A finding for each member whose `label:` function trapped (`LABEL_TRAPPED`): the Control stays in the form with that
    /// member read as words. The trap is in a package file, which a finding cannot point into, so it sits at the text's
    /// start and its message names the file and line.
    pub fn label_findings(cache: &Cache<'_>, composed: &Composed) -> Vec<RunDiag> {
        let (all, _) = Self::declared(cache, composed);
        all.iter()
            .flat_map(|c| {
                c.label_traps.iter().map(|t| RunDiag {
                    start: 0,
                    end: 0,
                    severity: severity::WARNING,
                    code: LABEL_TRAPPED.to_owned(),
                    message: format!("the `label:` function of the Control `{}`: {}", c.name, t.message),
                    tip: "make the label function total over the enum, or drop `label:` to read the members as words"
                        .to_owned(),
                })
            })
            .collect()
    }

    /// The form, drawn on the last value played of each Control.
    pub fn draw(&mut self) -> Result<Vec<Patch>, String> {
        if !self.form {
            return Ok(Vec::new());
        }
        let controls = self.player.controls().to_vec();
        let shown_map = &self.shown;
        let target_now = &self.target_now;
        let shown = |c: &str, k: Option<&str>| {
            target_now
                .get(c)
                .filter(|_| k.is_none())
                .or_else(|| shown_map.get(&(c.to_owned(), k.map(str::to_owned))))
                .cloned()
        };
        let notes = &self.file_notes;
        let node = controls_view_noted(&controls, &shown, &|c| notes.get(c).cloned());
        let value = value_of(&controls, &shown);
        let options = options_of(&controls, &shown);
        let opts = Options {
            value_of: Some(&value),
            options_of: Some(&options),
            files: Some(&controls),
            ..Options::default()
        };
        self.ui
            .render(&node, None, &opts)
            .map(|r| r.patches)
            .map_err(|t| format!("the controls make {} nodes, more than a view may hold", t.nodes))
    }

    /// The files of one pick or drop for the Control `name` (the page's name): each is logged as an input of each port it
    /// plays, as a record is. The patches that redraw the form, and why nothing was played.
    pub fn give_files(
        &mut self,
        run: &mut WorkbenchRun<'_>,
        name: &str,
        files: Vec<crate::files::GivenFile>,
    ) -> (Vec<Patch>, Option<String>) {
        let held = wb_run::blobs::recorded_bytes(run.log());
        let mut why = crate::files::refused(self.player.controls(), name, &files, held);
        if why.is_none() {
            for file in files {
                let record = file.record();
                let picked = Picked::of(&record);
                self.refused = None;
                self.log_value(run, name, record);
                if let Some(e) = self.refused.take() {
                    why = Some(format!("{} {}", e.code, e.message));
                    break;
                }
                self.shown
                    .insert((name.to_owned(), None), Field::Str(picked.name.clone()));
                self.picked.insert(name.to_owned(), picked);
            }
        }
        match &why {
            Some(w) => self.file_notes.insert(name.to_owned(), w.clone()),
            None => self.file_notes.remove(name),
        };
        (self.draw().unwrap_or_default(), why)
    }

    /// Stops naming a file no part it plays into holds any longer, where each such part is one of `reset`, whose
    /// state a rebuild made anew (`[host.keep]`); whether the form changed.
    pub fn forget_dropped_files(&mut self, run: &WorkbenchRun<'_>, reset: &[String]) -> bool {
        let (shown, targets) = (&mut self.shown, &self.targets);
        let before = self.picked.len();
        self.picked.retain(|control, picked| {
            let parts: Vec<&str> = targets
                .get(control)
                .into_iter()
                .flatten()
                .filter_map(|input| Some(input.split_once('.')?.0))
                .collect();
            let held = parts
                .iter()
                .any(|p| !reset.iter().any(|r| r == p) || run.part(p).is_some_and(|r| picked.held_by(&r.state_json())));
            if !held {
                shown.remove(&(control.clone(), None));
            }
            held
        });
        self.picked.len() != before
    }

    /// Whether `node` is an element of the form.
    pub fn in_form(&self, node: u32) -> bool {
        self.ui.node(node).is_some()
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
            event::POINTER_DOWN | event::POINTER_MOVE | event::POINTER_UP | event::POINTER_CANCEL => {
                let r = self.held.route(self.player.controls(), &self.ui, ev);
                if r.is_empty() {
                    return None;
                }
                r
            }
            _ => return None,
        };
        Some(self.play(run, routed, Source::Pointer(FORM_POINTER)))
    }

    /// Plays what the form or a key made: each record goes into the run as an input of the part's Event input, a millisecond
    /// on, and the instant they make runs. The patches that redraw the form.
    fn play(&mut self, run: &mut WorkbenchRun<'_>, routed: Vec<Routed>, source: Source) -> Vec<Patch> {
        for r in routed {
            if let Routed::Control { control, record, phase } = r {
                if let Some(f) = record.get("value") {
                    let key = match record.get("key") {
                        Some(Field::Str(k)) => Some(k.clone()),
                        _ => None,
                    };
                    self.shown.insert((control.clone(), key), f.clone());
                }
                // a release the player refuses (a value no literal can hold) still ends the gesture of its target: the last
                // good preview is the commit
                if self.player.play_from(&control, &record, phase, source).is_err()
                    && phase == Phase::Commit
                    && let Some(to) = self.player.control(&control).and_then(|c| c.target_of(&record))
                {
                    self.player.seams.writes.push(Write {
                        to: to.to_owned(),
                        literal: None,
                        release: true,
                    });
                }
            }
        }
        // a preview does not wait for a frame here: the page writes it as it comes, as a slider's is
        self.player.flush();
        self.refused = None;
        for (control, record) in std::mem::take(&mut self.player.seams.sent) {
            self.log(run, &control, &record);
        }
        self.draw().unwrap_or_default()
    }

    /// Logs the record as an input of each port the Control plays, a millisecond on, and runs the instant it makes.
    fn log(&mut self, run: &mut WorkbenchRun<'_>, control: &str, record: &Record) {
        let value = match wb_base::parse(&record.json()) {
            Ok(v) => v,
            Err(e) => {
                self.refused.get_or_insert(RunError {
                    code: wb_run::codes::N012,
                    message: format!("the Control `{control}` played a value the run cannot read: {e:?}"),
                    t: None,
                    at: None,
                });
                return;
            }
        };
        self.log_value(run, control, value);
    }

    /// Logs `value` as an input of each port the Control plays, a millisecond on, and runs the instant it makes.
    fn log_value(&mut self, run: &mut WorkbenchRun<'_>, control: &str, value: wb_base::Value) {
        let now = run.t();
        let t = now.plus(Seconds::MILLI).unwrap_or(now);
        // an input of the part with sound is stamped at the next block it has not made, and made by the device's pull
        // (`[audio.inputs]`), however short a block is; every input of the others is logged at one instant, which runs once
        let heard = run.audio_part_name().map(str::to_owned);
        let grid = run.audio_grid_at();
        let mut logged = false;
        for input in self.targets.get(control).into_iter().flatten() {
            let sounds = heard
                .as_deref()
                .is_some_and(|p| input.strip_prefix(p).is_some_and(|rest| rest.starts_with('.')));
            let at = if sounds { grid.unwrap_or(t) } else { t };
            match run.input(Input::event(at, input, value.clone())) {
                Ok(()) => logged |= !sounds,
                Err(e) => {
                    self.refused.get_or_insert(e);
                }
            }
        }
        if logged {
            run.run_until(t);
            self.crossings = Some(run_crossings(run));
        }
    }

    /// Plays the last value of each Control that plays into one of `parts` again into `run`, which a rebuild derived those
    /// parts' state anew for: the form keeps showing what a person picked, and now the run holds it too
    /// (`LiveBench::replay_picks`). Returns the picks put back, by the address each was put back at, for the run to note
    /// on the rebuild they belong to (leaf `7CcCLY`).
    pub fn replay(&mut self, run: &mut WorkbenchRun<'_>, parts: &[String]) -> Vec<(String, wb_base::Value)> {
        let mut picked = Vec::new();
        for ((control, key), value) in self.shown.clone() {
            // a file is not a value to hold again: its record was consumed (`[host.keep]` is how it survives)
            if self.picked.contains_key(&control) {
                continue;
            }
            // a pick is a `last` input: each record of an event input counts, so it is no value to hold, and is not played
            // again
            let holds = |input: &String| {
                parts.iter().any(|p| {
                    input
                        .strip_prefix(p.as_str())
                        .and_then(|r| r.strip_prefix('.'))
                        .is_some_and(|port| {
                            run.part(p).is_some_and(|r| {
                                r.ports()
                                    .iter()
                                    .any(|q| q.name == port && matches!(q.kind, wb_run::PortKind::EventLast { .. }))
                            })
                        })
                })
            };
            if !self.targets.get(&control).is_some_and(|t| t.iter().any(holds)) {
                continue;
            }
            let mut record = Record::new().with("value", value);
            if let Some(k) = key {
                record.set("key", Field::Str(k));
            }
            picked.extend(self.restore(run, &control, &record));
        }
        picked
    }

    /// Puts the record back as the held input of each port the Control plays: nothing is logged and T does not move.
    /// Returns the (address, value) each put-back took, the refusals noted.
    fn restore(&mut self, run: &mut WorkbenchRun<'_>, control: &str, record: &Record) -> Vec<(String, wb_base::Value)> {
        let Ok(value) = wb_base::parse(&record.json()) else {
            return Vec::new();
        };
        let mut put = Vec::new();
        for input in self.targets.get(control).into_iter().flatten() {
            match run.restore_event(input, value.clone()) {
                Ok(()) => put.push((input.clone(), value.clone())),
                Err(e) => {
                    self.refused.get_or_insert(e);
                }
            }
        }
        put
    }

    /// Lets go of what the form's pointers hold, played into `run` as a release is: for a form that goes while a pointer is down.
    pub fn release_pointers(&mut self, run: &mut WorkbenchRun<'_>) {
        let routed = self.held.release_all(self.player.controls());
        if !routed.is_empty() {
            self.play(run, routed, Source::Pointer(FORM_POINTER));
        }
    }

    /// The places of the held Controls that are on now, whoever holds them.
    pub fn downs(&self) -> &Downs {
        &self.player.downs
    }

    /// What a view of `part` asks to draw its hold elements held (`View::set_held`): `controls` are the part's own, by the
    /// names its `ui` block gives them, and the places are those of the Controls the page names `<part>.<control>`.
    pub fn marker_for(&self, part: &str, controls: Vec<Control>) -> Marker {
        let page: BTreeMap<String, String> = controls
            .iter()
            .filter_map(|c| Some((c.name.clone(), self.page_name(part, &c.name)?)))
            .collect();
        self.player
            .downs
            .marker(controls, move |local| page.get(local).cloned())
    }

    /// The form's held buttons and triggers drawn held where a place is down, from any source (`[gesture.hold]`): the patches
    /// for the marks that changed since the last call.
    pub fn mark_form(&mut self) -> Vec<Patch> {
        let version = self.player.downs.version();
        if !self.form || self.marked == Some(version) {
            return Vec::new();
        }
        self.marked = Some(version);
        let marker = self
            .player
            .downs
            .marker(self.player.controls().to_vec(), |n| Some(n.to_owned()));
        self.ui.set_held(marker)
    }

    /// The Controls the form plays.
    pub fn controls(&self) -> &[Control] {
        self.player.controls()
    }

    /// The form's rendered tree, as last drawn.
    pub fn dom(&self) -> Option<&wb_ui::dom::DomNode> {
        self.ui.dom()
    }

    /// The Controls with `shows:`: the page's name, the part whose state they read and the fields they read there.
    pub fn shows_sources(&self) -> Vec<(String, String, Vec<String>)> {
        self.player
            .controls()
            .iter()
            .filter_map(|c| {
                let path = c.shows.clone()?;
                // a Control that plays an input names its part by the input's address; one with `to:` plays none, so
                // by the target's (`<part>.<field>…`, `[control.auto]`)
                let place = match c.to.as_deref() {
                    Some(to) => to,
                    None => self.targets.get(&c.name)?.first()?,
                };
                let part = place.split_once('.')?.0.to_owned();
                Some((c.name.clone(), part, path))
            })
            .collect()
    }

    /// Sets what the Controls with `to:` (or `shows:`) show; whether it changed.
    pub fn set_targets(&mut self, now: BTreeMap<String, Field>) -> bool {
        std::mem::replace(&mut self.target_now, now.clone()) != now
    }

    /// The writes the Controls with `to:` made since the last call, in order: the page puts each in the text.
    pub fn take_writes(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.player.seams.writes)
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
        (!routed.is_empty()).then(|| self.play(run, routed, Source::Key))
    }
}
