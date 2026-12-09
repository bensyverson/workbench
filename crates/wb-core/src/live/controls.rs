//! Controls played in the live views (leaf p8UBsO): a click, a slider or a pick on a panel is routed by wb-ui to a
//! record for a Control (or a value for a target), judged by the player, and what it decides is applied to the run:
//! a record is logged as an input and the run stepped; a preview is a rebuild with the literal written; a commit is one
//! text edit for the editor core. The player's [`Seams`] only record what it decided, because the run is borrowed
//! from `Inner`, which applies the record after the call.

use super::gesture::{Made, Owner};
use super::{Inner, Reply};
use crate::live_host::RunHost;
use std::collections::BTreeMap;
use wb_abi::schema::event;
use wb_base::Literal;
use wb_run::{Input, Seconds};
use wb_ui::control_input::{Routed, route, route_in};
use wb_ui::controls::{Control, Field, Kind, Latency, Record};
use wb_ui::devices::{Pad, gamepad_records, midi_records};
use wb_ui::grips::{Basis, GripHost, apply_edits};
use wb_ui::play::{Phase, Seams, WriteProblem};

/// A trigger's or buttons place: the Control, its instance's key and the place.
type Slot = (String, Option<String>, String);

/// What the player decided, in order.
pub(super) enum Op {
    Deliver { control: String, record: Record },
    Preview { to: String, value: Literal },
    Commit { to: String, value: Literal },
}

/// The player's seams: they record, and answer "can this target be written" from what `Inner` probed before the call.
#[derive(Default)]
pub(super) struct Recorder {
    ops: Vec<Op>,
    problems: BTreeMap<String, WriteProblem>,
}

impl Seams for Recorder {
    fn deliver(&mut self, control: &str, record: &Record, _phase: Phase) {
        self.ops.push(Op::Deliver {
            control: control.to_owned(),
            record: record.clone(),
        });
    }

    fn write_problem(&mut self, to: &str) -> Option<WriteProblem> {
        self.problems.get(to).cloned()
    }

    fn preview(&mut self, to: &str, value: Literal) {
        self.ops.push(Op::Preview {
            to: to.to_owned(),
            value,
        });
    }

    fn commit(&mut self, to: &str, value: Literal) -> Result<(), WriteProblem> {
        self.ops.push(Op::Commit {
            to: to.to_owned(),
            value,
        });
        Ok(())
    }
}

impl Inner<'_> {
    /// An event on a node of the shown entry that may play a Control: routed by wb-ui, then played.
    pub(super) fn play_event(&mut self, ev: &wb_abi::Event) -> Reply {
        let view = if self.is_panel() { self.panel.view() } else { &self.view };
        let routed = match route(&self.cache.checked(), view, &self.controls, ev) {
            Ok(Some(r)) => r,
            // a payload that is no record is refused by the judge: nothing is sent and the run is unchanged
            _ => return Reply::default(),
        };
        self.play_routed(vec![routed])
    }

    /// A click on an element of the shown view that is a `set(<target>, <value>)` (`[gesture.set]`) or a
    /// `send(<input>, <record>)` (`[gesture.send]`): the value is written to the target as a commit, the record played.
    /// `None` for a click on anything else (a Grip's press), which the pointer path has.
    pub(super) fn set_click(&mut self, ev: &wb_abi::Event) -> Option<Reply> {
        // a click says where it happened in the view's frame (`[gesture.send]`)
        let extent = self.extent();
        let Ok(Some(r)) = route_in(&self.cache.checked(), &self.view, &self.controls, ev, extent.as_ref()) else {
            return None;
        };
        Some(self.play_routed(vec![r]))
    }

    /// A pointer event on the generated controls view: a form's input or change plays its Control, and a button or
    /// trigger is held (down at the press, up at the release or a lost pointer, whatever node the event names).
    pub(super) fn controls_event(&mut self, ev: &wb_abi::Event) -> Reply {
        match ev.kind {
            event::INPUT | event::CHANGE_VALUE => self.play_event(ev),
            event::POINTER_DOWN | event::POINTER_MOVE | event::POINTER_UP | event::POINTER_CANCEL => {
                let routed = self.held.route(&self.controls, &self.view, ev);
                self.play_routed(routed)
            }
            _ => Reply::default(),
        }
    }

    /// Plays what was routed, in order, then applies the run's changes once.
    pub(super) fn play_routed(&mut self, routed: Vec<Routed>) -> Reply {
        let mut reply = Reply::default();
        for r in routed {
            match r {
                Routed::Control { control, record, phase } => {
                    let target = self.controls.iter().find(|c| c.name == control).and_then(|c| {
                        let to = c.target_of(&record)?;
                        Some((to.to_owned(), wb_ui::play::literal_of(c, &record)?))
                    });
                    self.probe(target);
                    if let Some(f) = record.get("value") {
                        let key = match record.get("key") {
                            Some(Field::Str(k)) => Some(k.clone()),
                            _ => None,
                        };
                        self.shown.insert((control.clone(), key), f.clone());
                    }
                    let _ = self.player.play(&control, &record, phase);
                    self.previewing |= phase == Phase::Preview;
                }
                Routed::Target { address, value, phase } => {
                    // the place's own type reads what a view sent: a text may be a member or a number
                    let base = Basis::of_text(self.in_force());
                    let Some(lit) = self.host().literal_of_field(&base, &address, &value) else {
                        continue;
                    };
                    self.probe(Some((address.clone(), lit.clone())));
                    if !self.player.seams.problems.contains_key(&address) {
                        self.player.seams.ops.push(match phase {
                            Phase::Preview => Op::Preview {
                                to: address,
                                value: lit,
                            },
                            Phase::Commit => Op::Commit {
                                to: address,
                                value: lit,
                            },
                        });
                    }
                }
            }
        }
        self.apply_ops(&mut reply);
        reply.patches.extend(self.mark_held());
        reply.wake = self.previewing;
        reply
    }

    /// Every view's hold elements drawn held where a place is down, whoever holds it (`[gesture.hold]`): the patches for the marks
    /// that changed since each view was last marked.
    pub(super) fn mark_held(&mut self) -> Vec<wb_abi::Patch> {
        let version = self.player.downs.version();
        let (downs, controls) = (&self.player.downs, &self.controls);
        let marker = || downs.marker(controls.clone(), |n| Some(n.to_owned()));
        let mut out = self.view.set_held_at(version, &marker);
        for parked in self.parked.iter_mut().flatten() {
            out.extend(parked.view.set_held_at(version, &marker));
        }
        out
    }

    /// A frame passed: the previews the player held back are applied, the latest of each target.
    pub(super) fn flush_controls(&mut self, reply: &mut Reply) {
        self.player.flush();
        self.previewing = false;
        self.apply_ops(reply);
    }

    /// A view change: the Controls' previews are dropped, the text they put in force taken back through the log, so no
    /// stale preview is applied under the next view and no commit is described against it.
    pub(super) fn drop_previews(&mut self) {
        // a button still held goes up first: the view that would have heard its release is going
        for r in self.held.release_all(&self.controls) {
            if let Routed::Control { control, record, phase } = r {
                let _ = self.player.play(&control, &record, phase);
            }
        }
        for op in std::mem::take(&mut self.player.seams.ops) {
            if let Op::Deliver { control, record } = op {
                self.deliver(&control, &record);
            }
        }
        self.player.drop_previews();
        self.player.seams.ops.clear();
        self.previewing = false;
        if let Some(g) = self.control_base.take()
            && self.host().rebuild(&Basis::of_text(g.text)).is_ok()
        {
            // the preview taken back is no input either
            self.run.set_last_rebuild_phase(wb_run::Phase::Preview);
        }
    }

    /// Whether the target can be written now: the recorder answers the player from it.
    fn probe(&mut self, target: Option<(String, Literal)>) {
        let Some((to, literal)) = target else { return };
        let base = self.in_force();
        let problem = self.host().write_literal(&base, &to, literal).err();
        match problem {
            Some(r) => {
                self.player.seams.problems.insert(
                    to,
                    WriteProblem {
                        code: r.code.to_owned(),
                        message: r.message,
                    },
                );
            }
            None => {
                self.player.seams.problems.remove(&to);
            }
        }
    }

    fn apply_ops(&mut self, reply: &mut Reply) {
        let ops = std::mem::take(&mut self.player.seams.ops);
        if ops.is_empty() {
            return;
        }
        let mut made = Made::default();
        for op in ops {
            match op {
                Op::Deliver { control, record } => self.deliver(&control, &record),
                Op::Preview { to, value } => {
                    let _ = self.written(&to, value, reply, &mut made);
                }
                Op::Commit { to, value } => {
                    let owner = Owner::Control(to.clone());
                    self.take_gesture(&owner, reply, &mut made);
                    let base = self.control_base.take().map_or_else(|| self.in_force(), |g| g.text);
                    if let Some(text) = self.written_from(&base, &to, value) {
                        // a release on the value the text already holds is no edit
                        made.record(reply, &base, &text);
                    }
                }
            }
        }
        reply.patches = self.render_all(self.chosen);
    }

    /// Logs the record as an input of the Control's port, a millisecond on, and runs the instant it makes.
    fn deliver(&mut self, control: &str, record: &Record) {
        if self.swallowed_up(control, record) {
            return;
        }
        let Ok(value) = wb_base::parse(&record.json()) else {
            return;
        };
        self.deliver_value(control, value);
    }

    fn deliver_value(&mut self, control: &str, value: wb_base::Value) {
        let input = self.stamped(control, value.clone());
        // an input made from an earlier point discards the later history, once the run would take it; what the log held
        // down at that point and the page has let go of is released first, so no note stays on for good
        if self.run.refusal(&input).is_none() {
            self.branch_by(Some((control, &value)));
        }
        let input = self.stamped(control, value);
        let paced = matches!(self.run.clock(), wb_run::Clock::Audio { .. });
        if self.run.input(input).is_ok() && !paced {
            let _ = self.run.step();
        }
    }

    /// The input for `control` stamped where the next one goes: at the next block the run has not made on an audio run
    /// (`[audio.inputs]`, however short a block is), else a millisecond on.
    fn stamped(&self, control: &str, value: wb_base::Value) -> Input {
        let now = self.run.t();
        let t = match self.run.clock() {
            wb_run::Clock::Audio { .. } => self.run.grid_at(),
            _ => None,
        }
        .or_else(|| now.plus(Seconds::MILLI))
        .unwrap_or(now);
        Input::event(t, control, value)
    }

    /// Logs a release for each trigger or button the kept log holds down: the page let go of
    /// them (a seek lets go of every hold), and the release that did so is in the history being discarded.
    ///
    /// `by` is the input that makes the branch, if one does: it is itself the press or release of the places it names, so
    /// a release of a place the log holds is that input (not logged twice), and a press of one is a real press whose own
    /// up is no leftover (never marked for swallowing).
    fn release_log_holds(&mut self, by: Option<(&str, &wb_base::Value)>) {
        // each place on, by (Control, instance key, `trigger:<index>` or `button:<name>`), and the record that lets go of a
        // trigger, or of a Control's buttons, as the log last spelled it
        let mut on: std::collections::BTreeSet<Slot> = Default::default();
        let mut ups: BTreeMap<Slot, wb_base::Value> = BTreeMap::new();
        for input in self.run.log_from(0) {
            if input.kind != wb_run::InputKind::Event {
                continue;
            }
            let Some(c) = self.controls.iter().find(|c| c.name == input.name) else {
                continue;
            };
            let key = input
                .value
                .get("key")
                .and_then(wb_base::Value::as_str)
                .map(str::to_owned);
            let up = with_fields(&input.value, |_, v| match v {
                wb_base::Value::Bool(_) => Some(wb_base::Value::Bool(false)),
                _ => None,
            });
            match &c.kind {
                Kind::Triggers { .. } => {
                    let (Some(index), Some(wb_base::Value::Bool(down))) = (
                        input.value.get("index").and_then(wb_base::Value::as_f64),
                        input.value.get("on"),
                    ) else {
                        continue;
                    };
                    let slot = (c.name.clone(), key, format!("trigger:{index}"));
                    if *down {
                        on.insert(slot.clone());
                    } else {
                        on.remove(&slot);
                    }
                    ups.insert(slot, up);
                }
                Kind::Buttons { buttons, .. } => {
                    for b in buttons {
                        if let Some(wb_base::Value::Bool(down)) = input.value.get(b) {
                            let slot = (c.name.clone(), key.clone(), format!("button:{b}"));
                            if *down {
                                on.insert(slot);
                            } else {
                                on.remove(&slot);
                            }
                        }
                    }
                    ups.insert((c.name.clone(), key, "buttons".to_owned()), up);
                }
                _ => {}
            }
        }
        let mut named: std::collections::BTreeSet<Slot> = Default::default();
        let mut lets_go: std::collections::BTreeSet<Slot> = Default::default();
        if let Some((control, value)) = by
            && let Some(c) = self.controls.iter().find(|c| c.name == control)
        {
            let key = value.get("key").and_then(wb_base::Value::as_str).map(str::to_owned);
            match &c.kind {
                Kind::Triggers { .. } => {
                    if let (Some(index), Some(wb_base::Value::Bool(down))) =
                        (value.get("index").and_then(wb_base::Value::as_f64), value.get("on"))
                    {
                        let slot = (c.name.clone(), key, format!("trigger:{index}"));
                        if !down {
                            lets_go.insert(slot.clone());
                        }
                        named.insert(slot);
                    }
                }
                Kind::Buttons { buttons, .. } => {
                    for b in buttons {
                        let Some(wb_base::Value::Bool(down)) = value.get(b) else {
                            continue;
                        };
                        let slot = (c.name.clone(), key.clone(), format!("button:{b}"));
                        if !down {
                            lets_go.insert(slot.clone());
                        }
                        named.insert(slot);
                    }
                }
                _ => {}
            }
        }
        on.retain(|slot| !lets_go.contains(slot));
        // one release per trigger place, one per Control's buttons (a record is every button at once)
        let mut sent: Vec<(String, wb_base::Value)> = Vec::new();
        let mut buttons_done: std::collections::BTreeSet<(String, Option<String>)> = Default::default();
        for slot in &on {
            let (control, key, place) = slot;
            let up = if place.starts_with("button:") {
                if !buttons_done.insert((control.clone(), key.clone())) {
                    continue;
                }
                ups.get(&(control.clone(), key.clone(), "buttons".to_owned()))
            } else {
                ups.get(slot)
            };
            sent.extend(up.map(|u| (control.clone(), u.clone())));
        }
        self.branch_released
            .extend(on.into_iter().filter(|slot| !named.contains(slot)));
        for (control, value) in sent {
            self.deliver_value(&control, value);
        }
    }

    /// Whether the page's `record` for `control` is the up of a place a branch already released: it is swallowed (the log
    /// holds the release once), and the mark clears. A down clears the marks of the places it presses.
    fn swallowed_up(&mut self, control: &str, record: &Record) -> bool {
        if self.branch_released.is_empty() {
            return false;
        }
        let Some(c) = self.controls.iter().find(|c| c.name == control) else {
            return false;
        };
        let key = match record.get("key") {
            Some(Field::Str(k)) => Some(k.clone()),
            _ => None,
        };
        let mark = |place: String| (control.to_owned(), key.clone(), place);
        match &c.kind {
            Kind::Triggers { .. } => {
                let (Some(index), Some(Field::Bool(down))) =
                    (record.get("index").and_then(Field::as_f64), record.get("on"))
                else {
                    return false;
                };
                // the place's mark, spelled as `release_log_holds` spells the logged index
                let was = self.branch_released.remove(&mark(format!("trigger:{index}")));
                was && !down
            }
            Kind::Buttons { buttons, .. } => {
                let mut swallow = false;
                for b in buttons {
                    let Some(Field::Bool(down)) = record.get(b) else {
                        continue;
                    };
                    if self.branch_released.remove(&mark(format!("button:{b}"))) && !down {
                        swallow = true;
                    }
                }
                // a record that presses anything is a real input, whatever else it lets go of
                swallow
                    && buttons
                        .iter()
                        .all(|b| !matches!(record.get(b), Some(Field::Bool(true))))
            }
            _ => false,
        }
    }

    /// A branch from a scrubbed moment: what the kept log holds that the page let go of is taken back, a preview no
    /// commit released is withdrawn (the withdrawal seek logged goes with the history), and the later history goes.
    pub(super) fn branch(&mut self) {
        self.branch_by(None);
    }

    /// `branch`, made by the input `by` (a Control and its record) when one does.
    fn branch_by(&mut self, by: Option<(&str, &wb_base::Value)>) {
        if self.run.later().is_none() {
            return;
        }
        self.run.drop_later();
        self.release_log_holds(by);
        self.withdraw_open_preview();
    }

    /// Whether the kept log's last input of a number Control, up to T, is this very record: a device resending the value in
    /// force changes nothing, and so makes no record. Only a number takes a value; a note on twice is two notes.
    fn in_force_input(&self, control: &str, record: &Record) -> bool {
        let number = self
            .controls
            .iter()
            .any(|c| c.name == control && matches!(c.kind, Kind::Number { .. }));
        let Ok(want) = wb_base::parse(&record.json()) else {
            return false;
        };
        number
            && self
                .run
                .log_from(0)
                .iter()
                .rfind(|i| i.kind == wb_run::InputKind::Event && i.name == control)
                .is_some_and(|i| i.value == want)
    }

    /// Whether the last rebuild the log holds is a gesture's preview, not yet released.
    fn preview_in_force(&self) -> bool {
        self.run
            .log_from(0)
            .iter()
            .rfind(|i| i.kind == wb_run::InputKind::Rebuild)
            .is_some_and(|i| i.phase == wb_run::Phase::Preview)
    }

    /// Puts the text of the last commit back when the kept log ends in a preview that differs from it.
    fn withdraw_open_preview(&mut self) {
        let mut committed = self.owned.text.clone();
        let mut last: Option<(String, wb_run::Phase)> = None;
        for input in self.run.log_from(0) {
            if input.kind != wb_run::InputKind::Rebuild {
                continue;
            }
            let Some(text) = input.value.as_str() else { continue };
            if input.phase == wb_run::Phase::Commit {
                committed = text.to_owned();
            }
            last = Some((text.to_owned(), input.phase));
        }
        if let Some((text, wb_run::Phase::Preview)) = last
            && text != committed
            && self.host().rebuild(&Basis::of_text(committed.as_str())).is_ok()
        {
            self.run.set_last_rebuild_phase(wb_run::Phase::Preview);
        }
    }

    /// Writes `value` at `to` into the text in force and puts it in force: a preview (the text the gesture began on is
    /// kept, for its commit to be described against).
    fn written(&mut self, to: &str, value: Literal, reply: &mut Reply, made: &mut Made) -> Option<String> {
        let owner = Owner::Control(to.to_owned());
        self.take_gesture(&owner, reply, made);
        // a write that changes nothing is no input, so it branches nothing
        let in_force = self.in_force();
        let changes = self
            .host()
            .write_literal(&in_force, to, value.clone())
            .is_ok_and(|e| apply_edits(&in_force, &[e]) != in_force);
        if changes {
            self.branch();
        }
        self.gesture_base(&owner);
        let base = self.in_force();
        if !changes {
            return Some(base);
        }
        let text = self.written_from(&base, to, value)?;
        // a move on the way: the drag's commit is the person's input
        self.run.set_last_rebuild_phase(wb_run::Phase::Preview);
        Some(text)
    }

    fn written_from(&mut self, base: &str, to: &str, value: Literal) -> Option<String> {
        let (in_force, previewing) = (self.in_force(), self.preview_in_force());
        let mut host: RunHost<'_, '_> = self.host();
        let edit = host.write_literal(base, to, value).ok()?;
        let text = apply_edits(base, &[edit]);
        // a value the committed text already holds changes nothing: no rebuild, so no later history is discarded
        if text != in_force || previewing {
            host.rebuild(&Basis::of_text(text.as_str())).ok()?;
        }
        Some(text)
    }
}

/// Whether a Control takes a device: the page then waits for one gesture before any device plays (a browser gives MIDI
/// and sound only after one), as retired JS page does for MIDI, a gamepad or a latency, not only for keys.
pub(super) fn declares_device(c: &Control) -> bool {
    c.latency == Latency::Direct
        || match &c.kind {
            Kind::Buttons { gamepad, .. } => !gamepad.is_empty(),
            Kind::Number { midi, axis, .. } => midi.is_some() || axis.is_some(),
            Kind::Triggers { midi, .. } => midi.is_some(),
            _ => false,
        }
}

/// The numbers of a JSON array, an element that is none read as 0 so the others keep their indices.
fn numbers(v: Option<&wb_base::Value>) -> Vec<f64> {
    v.and_then(wb_base::Value::as_array)
        .map(|a| a.iter().map(|n| n.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_default()
}

/// A pad's buttons: the page sends JSON booleans (`web/devices.js`'s `rawPad`); a number is down when not 0.
fn pressed(v: Option<&wb_base::Value>) -> Vec<bool> {
    v.and_then(wb_base::Value::as_array)
        .map(|a| {
            a.iter()
                .map(|b| matches!(b, wb_base::Value::Bool(true)) || b.as_f64().is_some_and(|n| n != 0.0))
                .collect()
        })
        .unwrap_or_default()
}

impl Inner<'_> {
    /// The page's first gesture, or a device's raw reading (`event::GAMEPAD`, `event::MIDI`: JSON in `value`).
    pub(super) fn device_event(&mut self, ev: &wb_abi::Event) -> Reply {
        if ev.kind == event::GESTURE {
            self.unlocked = true;
            self.keys.unlock();
            return Reply::default();
        }
        // a message before the gesture is dropped, not kept: the record it made would be old when it is allowed
        let Ok(v) = wb_base::parse(&ev.value) else {
            return Reply::default();
        };
        if !self.unlocked {
            return Reply::default();
        }
        let at = v.get("t").and_then(wb_base::Value::as_f64).unwrap_or(self.clock_ms);
        self.clock_ms = self.clock_ms.max(at);
        let mut made: Vec<(String, Record)> = Vec::new();
        if ev.kind == event::MIDI {
            let bytes: Vec<u8> = numbers(v.get("bytes")).into_iter().map(|n| n as u8).collect();
            for c in &self.controls {
                made.extend(midi_records(c, &bytes).into_iter().map(|r| (c.name.clone(), r)));
            }
        } else if ev.kind == event::GAMEPAD {
            let pad = Pad {
                buttons: pressed(v.get("buttons")),
                axes: numbers(v.get("axes")),
            };
            for c in &self.controls {
                made.extend(
                    gamepad_records(c, &pad, self.pad.as_ref())
                        .into_iter()
                        .map(|r| (c.name.clone(), r)),
                );
            }
            self.pad = Some(pad);
        }
        if ev.kind == event::MIDI {
            made.retain(|(name, record)| !self.in_force_input(name, record));
        }
        let mut reply = Reply::default();
        for (name, record) in made {
            let target = self.controls.iter().find(|c| c.name == name).and_then(|c| {
                let to = c.target_of(&record)?;
                Some((to.to_owned(), wb_ui::play::literal_of(c, &record)?))
            });
            self.probe(target);
            let _ = self.player.device(&name, &record, at);
        }
        self.previewing = true;
        self.apply_ops(&mut reply);
        reply.patches.extend(self.mark_held());
        reply.wake = self.previewing || self.player.gestures_open();
        reply
    }

    /// A frame passed: the device gestures idle long enough end, each as one commit.
    pub(super) fn settle_devices(&mut self, reply: &mut Reply) {
        self.clock_ms += super::FRAME_MS as f64;
        for (name, _) in self.player.settle(self.clock_ms) {
            let _ = name;
        }
        self.apply_ops(reply);
        reply.wake |= self.player.gestures_open();
    }
}

/// An object with each field `change` returns a value for replaced, the rest kept.
fn with_fields(v: &wb_base::Value, change: impl Fn(&str, &wb_base::Value) -> Option<wb_base::Value>) -> wb_base::Value {
    match v {
        wb_base::Value::Object(m) => wb_base::Value::object(
            m.iter()
                .map(|(k, x)| (k.clone(), change(k, x).unwrap_or_else(|| x.clone()))),
        ),
        other => other.clone(),
    }
}
