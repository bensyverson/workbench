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
        let Ok(value) = wb_base::parse(&record.json()) else {
            return;
        };
        let now = self.run.t();
        // an audio run steps on the device's pulls: the key is stamped at the next block the run has not made
        // (`[audio.inputs]`), however short a block is; any other clock a millisecond on
        let t = match self.run.clock() {
            wb_run::Clock::Audio { .. } => self.run.grid_at(),
            _ => None,
        }
        .or_else(|| now.plus(Seconds::MILLI))
        .unwrap_or(now);
        let input = Input::event(t, control, value);
        // an input made from an earlier point discards the later history, once the run would take it
        if self.run.refusal(&input).is_none() {
            self.run.drop_later();
        }
        let paced = matches!(self.run.clock(), wb_run::Clock::Audio { .. });
        if self.run.input(input).is_ok() && !paced {
            let _ = self.run.step();
        }
    }

    /// Writes `value` at `to` into the text in force and puts it in force: a preview (the text the gesture began on is
    /// kept, for its commit to be described against).
    fn written(&mut self, to: &str, value: Literal, reply: &mut Reply, made: &mut Made) -> Option<String> {
        let owner = Owner::Control(to.to_owned());
        self.take_gesture(&owner, reply, made);
        self.gesture_base(&owner);
        let base = self.in_force();
        let text = self.written_from(&base, to, value)?;
        // a move on the way: the drag's commit is the person's input
        self.run.set_last_rebuild_phase(wb_run::Phase::Preview);
        Some(text)
    }

    fn written_from(&mut self, base: &str, to: &str, value: Literal) -> Option<String> {
        let mut host: RunHost<'_, '_> = self.host();
        let edit = host.write_literal(base, to, value).ok()?;
        let text = apply_edits(base, &[edit]);
        host.rebuild(&Basis::of_text(text.as_str())).ok()?;
        Some(text)
    }
}

/// Whether a Control takes a device: the page then waits for one gesture before any device plays (a browser gives MIDI
/// and sound only after one), as kit/page does for MIDI, a gamepad or a latency, not only for keys.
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
