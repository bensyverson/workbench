//! Controls played in the live views (leaf p8UBsO): a click, a slider or a pick on a panel is routed by wb-ui to a
//! record for a Control (or a value for a target), judged by the player, and what it decides is applied to the run:
//! a record is logged as an input and the run stepped; a preview is a rebuild with the literal written; a commit is one
//! text edit for the editor core. The player's [`Seams`] only record what it decided, because the run is borrowed
//! from `Inner`, which applies the record after the call.

use super::gesture::{Made, Owner};
use super::holds::{Held, Named, Slot};
use super::{Inner, Reply};
use crate::live_host::RunHost;
use std::collections::{BTreeMap, BTreeSet};
use wb_abi::schema::event;
use wb_base::Literal;
use wb_run::{Input, Seconds};
use wb_ui::control_input::{Routed, route, route_in};
use wb_ui::controls::{Control, Field, Kind, Latency, Record};
use wb_ui::devices::{Pad, gamepad_records, midi_records};
use wb_ui::grips::{Basis, GripHost, apply_edits};
use wb_ui::hold_marks::Source;
use wb_ui::play::{Phase, Seams, WriteProblem};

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
        self.play_routed(vec![routed], Source::Pointer(super::PAGE_POINTER))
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
        Some(self.play_routed(vec![r], Source::Pointer(super::PAGE_POINTER)))
    }

    /// A pointer event on the generated controls view: a form's input or change plays its Control, and a button or
    /// trigger is held (down at the press, up at the release or a lost pointer, whatever node the event names).
    pub(super) fn controls_event(&mut self, ev: &wb_abi::Event) -> Reply {
        match ev.kind {
            event::INPUT | event::CHANGE_VALUE => self.play_event(ev),
            event::POINTER_DOWN | event::POINTER_MOVE | event::POINTER_UP | event::POINTER_CANCEL => {
                let routed = self.held.route(&self.controls, &self.view, ev);
                self.play_routed(routed, Source::Pointer(super::PAGE_POINTER))
            }
            _ => Reply::default(),
        }
    }

    /// Plays what was routed, in order, from the source `source` that routed it (a key, the pointer), then applies the run's
    /// changes once.
    pub(super) fn play_routed(&mut self, routed: Vec<Routed>, source: Source) -> Reply {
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
                    let _ = self.player.play_from(&control, &record, phase, source);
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
        // a button still held goes up first, and a record drag is cancelled: the view that would have heard the release is going
        let let_go = self.held.release_all(&self.controls);
        for r in let_go.into_iter().chain(self.drags.cancel()) {
            if let Routed::Control { control, record, phase } = r {
                let _ = self
                    .player
                    .play_from(&control, &record, phase, Source::Pointer(super::PAGE_POINTER));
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
        let Ok(value) = wb_base::parse(&record.json()) else {
            return;
        };
        if self.lets_go_of_nothing(control, &value) {
            return;
        }
        self.deliver_value(control, value);
    }

    /// Whether the record `value` for `control` is an up (it presses no place and lets go of at least one) of places
    /// the kept log holds none of, where it would apply: it changes nothing in the kept world, so it logs nothing and
    /// branches nothing, as any input that changes nothing. This is the state both a branch's own releases and a press
    /// only the discarded history held leave behind, so no mark is kept that a seek could make stale (ruling of
    /// session 79). An up that lets go of a held place and an unheld one lands: a buttons record spells every button,
    /// and its `false` for one already up changes nothing.
    fn lets_go_of_nothing(&mut self, control: &str, value: &wb_base::Value) -> bool {
        let Some(named) = self
            .controls
            .iter()
            .find(|c| c.name == control)
            .and_then(|c| Named::of(c, value))
        else {
            return false;
        };
        if !named.presses.is_empty() || named.lets_go.is_empty() {
            return false;
        }
        let held = self.log_holds.of(&self.controls, &self.run);
        named.lets_go.iter().all(|slot| !held.on.contains(slot))
    }

    pub(super) fn deliver_value(&mut self, control: &str, value: wb_base::Value) {
        let input = self.stamped(control, value.clone());
        // an input made from an earlier point discards the later history, once the run would take it; what the log held
        // down at that point and the page has let go of is released first, so no note stays on for good
        if self.run.refusal(&input).is_none() && self.run.later().is_some() {
            let kept = self.log_holds.of(&self.controls, &self.run).clone();
            self.branch_with(Some((control, &value)), kept);
        }
        let input = self.stamped(control, value);
        let paced = matches!(self.run.clock(), wb_run::Clock::Audio { .. });
        if self.run.input(input).is_ok() && !paced {
            let _ = self.run.step();
        }
    }

    /// The input for `control` stamped where the next one goes: at the next block the run has not made on an audio run
    /// (`[audio.inputs]`, however short a block is), else a millisecond on.
    pub(super) fn stamped(&self, control: &str, value: wb_base::Value) -> Input {
        let now = self.run.t();
        let t = match self.run.clock() {
            wb_run::Clock::Audio { .. } => self.run.grid_at(),
            _ => None,
        }
        .or_else(|| now.plus(Seconds::MILLI))
        .unwrap_or(now);
        Input::event(t, control, value)
    }

    /// Logs a release for each trigger or button the kept log holds down, save those in `stay`: for a branch, the page
    /// let go of them (a seek lets go of every hold), and the release that did so is in the history being discarded; at
    /// the head, the page let go of them while scrubbed (`release_at_head`). The page's
    /// own up of one of them, whenever it comes, then finds the kept log not holding it and is swallowed
    /// (`lets_go_of_nothing`).
    ///
    /// `by` is the input that makes the branch, if one does: it is itself the release of the places it lets go of, so a
    /// release of a place the log holds is that input (not logged twice). The places in `stay` are not released: a
    /// button among them stays down in its Control's release record.
    fn release_log_holds(&mut self, by: Option<(&str, &wb_base::Value)>, kept: Held, stay: BTreeSet<Slot>) {
        let Held { mut on, ups } = kept;
        let lets_go = by
            .and_then(|(control, value)| {
                let c = self.controls.iter().find(|c| c.name == control)?;
                Named::of(c, value)
            })
            .map(|n| n.lets_go)
            .unwrap_or_default();
        // a button the input lets go of stays down in its Control's release record (the input is its one release), as
        // does one that stays held
        let mut stays_down: BTreeSet<Slot> = on.intersection(&lets_go).cloned().collect();
        stays_down.extend(on.intersection(&stay).cloned());
        on.retain(|slot| !lets_go.contains(slot) && !stay.contains(slot));
        // one release per trigger place, one per Control's buttons (a record is every button at once)
        let mut sent: Vec<(String, wb_base::Value)> = Vec::new();
        let mut buttons_done: BTreeSet<(String, Option<String>)> = Default::default();
        for slot in &on {
            let (control, key, place) = slot;
            let up = if place.starts_with("button:") {
                if !buttons_done.insert((control.clone(), key.clone())) {
                    continue;
                }
                ups.get(&(control.clone(), key.clone(), "buttons".to_owned())).map(|u| {
                    with_fields(u, |b, v| match v {
                        wb_base::Value::Bool(_)
                            if stays_down.contains(&(control.clone(), key.clone(), format!("button:{b}"))) =>
                        {
                            Some(wb_base::Value::Bool(true))
                        }
                        _ => None,
                    })
                })
            } else {
                ups.get(slot).cloned()
            };
            sent.extend(up.map(|u| (control.clone(), u)));
        }
        for (control, value) in sent {
            self.deliver_value(&control, value);
        }
    }

    /// A branch from a scrubbed moment: what the kept log holds that the page let go of is taken back, a preview no
    /// commit released is withdrawn (the withdrawal seek logged goes with the history), and the later history goes.
    pub(super) fn branch(&mut self) {
        if self.run.later().is_none() {
            return;
        }
        let kept = self.log_holds.of(&self.controls, &self.run).clone();
        self.branch_with(None, kept);
    }

    /// `branch`, made by the input `by` (a Control and its record) when one does, over what the kept log holds.
    fn branch_with(&mut self, by: Option<(&str, &wb_base::Value)>, kept: Held) {
        self.run.drop_later();
        self.release_log_holds(by, kept, BTreeSet::new());
        self.withdraw_open_preview();
    }

    /// The run moved forward (play, a step, a forward seek, an audio pull); `had_later` says whether it held a later
    /// history before the move. When the move reached the head (the later history ended), what the kept log holds that
    /// the page no longer does is let go of there, as a branch's releases are made: the person let go while scrubbed,
    /// and the up the page sent then was swallowed, since the kept log held nothing at that point (ruling of session
    /// 80). The history up to the head is unchanged; a place the page still holds stays held, its own up to come.
    pub(super) fn release_at_head(&mut self, had_later: bool) {
        if !had_later || self.run.later().is_some() {
            return;
        }
        let kept = self.log_holds.of(&self.controls, &self.run).clone();
        let stay: BTreeSet<Slot> = kept.on.iter().filter(|s| self.page_holds(s)).cloned().collect();
        if stay.len() == kept.on.len() {
            return;
        }
        self.release_log_holds(None, kept, stay);
    }

    /// Whether the page holds `slot` (a place as the log names it) now, by its own record of every holder
    /// (`player.downs`, which every record played goes through, swallowed or not). The log names a trigger's place by
    /// the record's index, the page's record from the Control's `first`. A place that cannot be named for the page (an
    /// unknown Control, an unparseable place) counts as held, so nothing is released for it.
    fn page_holds(&self, slot: &Slot) -> bool {
        let (control, key, place) = slot;
        let Some(c) = self.controls.iter().find(|c| &c.name == control) else {
            return true;
        };
        let place = match (&c.kind, place.strip_prefix("trigger:")) {
            (Kind::Triggers { first, .. }, Some(index)) => match index.parse::<f64>() {
                Ok(i) => format!("trigger:{}", i as i64 - *first),
                Err(_) => return true,
            },
            (Kind::Buttons { .. }, None) if place.starts_with("button:") => place.clone(),
            _ => return true,
        };
        self.player.downs.holds(control, key.as_deref(), &place)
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
        number && self.run.last_event(control).is_some_and(|i| *i.json_value() == want)
    }

    /// Whether the last rebuild the log holds is a gesture's preview, not yet released.
    fn preview_in_force(&self) -> bool {
        self.run
            .last_rebuild()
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
            let Some(text) = input.rebuild_source() else { continue };
            if input.phase == wb_run::Phase::Commit {
                committed = text.to_string();
            }
            last = Some((text.into_owned(), input.phase));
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
/// and sound only after one), as the retired JS page module does for MIDI, a gamepad or a latency, not only for keys.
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
