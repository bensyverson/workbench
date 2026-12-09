//! The trigger and button places a log holds down, and the places one record names: what decides whether an up lands
//! (it lands only when the kept log holds a place it lets go of) and what a branch from a scrubbed moment reads to
//! release each held place exactly once, and what the run lets go of when it reaches the head (`controls.rs`, `deliver`,
//! `release_log_holds` and `release_at_head`).

use std::collections::{BTreeMap, BTreeSet};
use wb_run::Input;
use wb_ui::controls::{Control, Kind};

/// A trigger's or buttons place: the Control, its instance's key and the place (`trigger:<index>` or `button:<name>`).
pub(super) type Slot = (String, Option<String>, String);

/// What a run of inputs leaves held.
#[derive(Default, Clone)]
pub(super) struct Held {
    /// Each place down at the end.
    pub on: BTreeSet<Slot>,
    /// The record that lets go of a trigger place, or (keyed `buttons`) of a Control's buttons, as the inputs last
    /// spelled it, every bool field false.
    pub ups: BTreeMap<Slot, wb_base::Value>,
}

impl Held {
    /// Plays `inputs` over what is held so far.
    pub fn read<'i>(&mut self, controls: &[Control], inputs: impl IntoIterator<Item = &'i Input>) {
        for input in inputs {
            if input.kind != wb_run::InputKind::Event {
                continue;
            }
            let Some(c) = controls.iter().find(|c| c.name == input.name) else {
                continue;
            };
            let Some(named) = Named::of(c, &input.json_value()) else {
                continue;
            };
            for slot in &named.lets_go {
                self.on.remove(slot);
            }
            self.on.extend(named.presses.iter().cloned());
            let up = with_bools_false(&input.json_value());
            match &c.kind {
                Kind::Triggers { .. } => {
                    for slot in named.lets_go.iter().chain(&named.presses) {
                        self.ups.insert(slot.clone(), up.clone());
                    }
                }
                _ => {
                    self.ups.insert((c.name.clone(), named.key, "buttons".to_owned()), up);
                }
            }
        }
    }
}

/// What the run's log holds, read as the log grows: an up asks it on every event, so it must not cost the log's length.
/// It reads only the inputs logged since it last read; a log shorter than what it read (a rewind), or a call to
/// [`stale`](Self::stale), has it read the whole log again at its next use.
#[derive(Default)]
pub(super) struct LogHolds {
    held: Held,
    /// How many of the log's inputs `held` has read.
    read: usize,
    stale: bool,
}

impl LogHolds {
    /// The log may have lost or changed inputs (a seek rewound it): the next use reads it from the start.
    pub fn stale(&mut self) {
        self.stale = true;
    }

    /// What the run's log holds now.
    pub fn of(&mut self, controls: &[Control], run: &wb_run::Run<'_>) -> &Held {
        let len = run.log_len();
        if self.stale || len < self.read {
            *self = LogHolds::default();
        }
        if len > self.read {
            self.held.read(controls, &run.log_from(self.read));
            self.read = len;
        }
        &self.held
    }
}

/// The places one record of a trigger or buttons Control names, by what it does to each.
pub(super) struct Named {
    pub key: Option<String>,
    pub presses: BTreeSet<Slot>,
    pub lets_go: BTreeSet<Slot>,
}

impl Named {
    /// `None` for a record of another kind of Control, or one that names no place.
    pub fn of(c: &Control, value: &wb_base::Value) -> Option<Named> {
        let key = value.get("key").and_then(wb_base::Value::as_str).map(str::to_owned);
        let mut named = Named {
            key: key.clone(),
            presses: BTreeSet::new(),
            lets_go: BTreeSet::new(),
        };
        let mut put = |place: String, down: bool| {
            let slot = (c.name.clone(), key.clone(), place);
            if down {
                named.presses.insert(slot);
            } else {
                named.lets_go.insert(slot);
            }
        };
        match &c.kind {
            Kind::Triggers { .. } => {
                let (Some(index), Some(wb_base::Value::Bool(down))) =
                    (value.get("index").and_then(wb_base::Value::as_f64), value.get("on"))
                else {
                    return None;
                };
                put(format!("trigger:{index}"), *down);
            }
            Kind::Buttons { buttons, .. } => {
                for b in buttons {
                    if let Some(wb_base::Value::Bool(down)) = value.get(b) {
                        put(format!("button:{b}"), *down);
                    }
                }
            }
            _ => return None,
        }
        Some(named)
    }
}

/// The record with each bool field false.
fn with_bools_false(v: &wb_base::Value) -> wb_base::Value {
    match v {
        wb_base::Value::Object(m) => wb_base::Value::object(m.iter().map(|(k, x)| {
            let x = match x {
                wb_base::Value::Bool(_) => wb_base::Value::Bool(false),
                other => other.clone(),
            };
            (k.clone(), x)
        })),
        other => other.clone(),
    }
}
