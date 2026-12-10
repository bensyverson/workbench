//! `persist` fields (bench/HOST.md `[host.persist]`, `[host.persist-rewind]`): the host reads what it kept and tells the
//! run before its first instant (`restore_kept`), and asks what to keep after (`take_kept`). The run does no I/O.
//!
//! The kept values enter the log as one value input, [`STORE_INPUT`], at 0, so a replay restores the same. Unlike
//! another input it is applied as it is logged, since the state shows it before any instant (a `.demand` Program may have
//! none), and again after a rewind to the start.
//!
//! What is offered to keep is read from the state, only from the live end: nothing while a later history is held, and
//! nothing a rewind's own replay stepped.

use super::epoch::Epoch;
use super::*;
use crate::log::{Input, InputKind};
use bench_check::PERSIST_CAP;
use bench_rt::Val;
use wb_base::{Value, canonical};

/// The name the kept values' log entry carries: the capability's own.
pub const STORE_INPUT: &str = "host.store";

/// What the host is to keep.
#[derive(Clone, Debug, PartialEq)]
pub enum Kept {
    /// The `persist` fields by name, as they now stand.
    Values(Value),
    /// They are past the cap and are not to be written (`[host.persist-size]`): why.
    TooBig(String),
}

/// What the run holds of the host's store.
#[derive(Default)]
pub(super) struct Keeping {
    /// The kept values as last read or offered: what the store holds.
    held: Option<Value>,
    /// The store has been read.
    restored: bool,
    /// A step ran since what to keep was last asked.
    dirty: bool,
    /// The over-the-cap refusal has been said and the values are still over.
    said: bool,
}

/// Whether `input` is the kept values' entry.
pub(super) fn is_store(input: &Input) -> bool {
    input.kind == InputKind::Value && input.name == STORE_INPUT
}

/// The `persist` fields of the state `epoch` holds, by name; `None` for a Program with none.
pub(super) fn kept_of(epoch: &Epoch<'_>) -> Option<Value> {
    if epoch.lang.kept.is_empty() {
        return None;
    }
    let state = epoch.engine.state();
    let Some(Val::Record(r)) = &state else {
        return None;
    };
    let mut fields = Vec::new();
    for f in &epoch.lang.kept {
        let json = bench_eval::json::val_to_json(&epoch.ck, f.ty, r.fields.get(f.index)?).ok()?;
        fields.push((f.name.as_str(), json));
    }
    Some(Value::object(fields))
}

/// Puts the kept `values` into the state `epoch` holds. A value that does not read as its field's type is left out and
/// named. `Err` when the engine could not write the state, which it then does not hold.
pub(super) fn put_kept(epoch: &mut Epoch<'_>, program: &str, values: &Value) -> Result<Vec<String>, String> {
    let state = epoch.engine.state();
    let Some(Val::Record(r)) = &state else {
        return Err("there is no state to restore into".to_string());
    };
    let mut fields = r.fields.clone();
    let mut dropped = Vec::new();
    for f in &epoch.lang.kept {
        let Some(json) = values.get(&f.name) else {
            continue;
        };
        match epoch.json_to_val(program, f.ty, json) {
            Ok(v) => {
                if let Some(slot) = fields.get_mut(f.index) {
                    *slot = v;
                }
            }
            Err(why) => dropped.push(format!(
                "the kept value of `{}` is dropped: it is not the field's shape now ({why})",
                f.name
            )),
        }
    }
    let state = Val::Record(Rc::new(Rec {
        decl: r.decl,
        index: r.index,
        fields,
    }));
    if !epoch.engine.set_state(state) {
        return Err("the engine could not write the kept values into the state".to_string());
    }
    Ok(dropped)
}

impl<'a> Run<'a> {
    /// Tells the run what the host kept for this Program, an object by field name, before its first instant. Only the
    /// `persist` fields it names are logged and restored; true when any was. A restore after an instant is refused (N021).
    pub fn restore_kept(&mut self, stored: &Value) -> Result<bool, RunError> {
        let picked: Vec<(&str, Value)> = self
            .cur
            .lang
            .kept
            .iter()
            .filter_map(|f| Some((f.name.as_str(), stored.get(&f.name)?.clone())))
            .collect();
        if picked.is_empty() {
            return Ok(false);
        }
        let values = Value::object(picked);
        self.input(Input::value(Seconds::ZERO, STORE_INPUT, values))?;
        Ok(true)
    }

    /// What the store's entry would be refused for, beyond a stamp already run.
    pub(super) fn check_store(&self, input: &Input) -> Result<(), RunError> {
        if self.cur.lang.kept.is_empty() {
            return Err(self.no_input(input, "value"));
        }
        if !matches!(&*input.json_value(), Value::Object(_)) {
            return Err(refuse(N012, "the kept values are an object by field name"));
        }
        if input.t != Seconds::ZERO {
            return Err(refuse(N021, "the kept values enter at the start, at 0"));
        }
        Ok(())
    }

    /// Puts the logged kept values into the state, before any instant.
    pub(super) fn apply_kept(&mut self, input: &Input) {
        match put_kept(&mut self.cur, &self.name, &input.json_value()) {
            Ok(dropped) => {
                for why in dropped {
                    self.note(N027, Seconds::ZERO, why, None);
                }
            }
            Err(why) => {
                self.stopped = Some(RunError {
                    code: N004,
                    message: why,
                    t: Some(Seconds::ZERO),
                });
            }
        }
        // a rewind to the start applies the entry again, and the store holds what was last offered, not this
        if !std::mem::replace(&mut self.keeping.restored, true) {
            self.keeping.held = kept_of(&self.cur);
        }
        self.rebase();
    }

    /// The state `init` gave holds what an empty store does.
    pub(super) fn start_keeping(&mut self) {
        self.keeping.held = kept_of(&self.cur);
    }

    /// A step ran: what is kept may have changed.
    pub(super) fn stepped_kept(&mut self) {
        self.keeping.dirty = !self.cur.lang.kept.is_empty();
    }

    /// Whether the Program's state has `persist` fields.
    pub fn keeps_values(&self) -> bool {
        !self.cur.lang.kept.is_empty()
    }

    /// Forgets that anything stepped: what a rewind replayed is not the person's doing.
    pub(crate) fn forget_stepped(&mut self) {
        self.keeping.dirty = false;
    }

    /// What the host is to keep: the `persist` fields as they stand, when a step has changed them since the store was
    /// read or last written. `None` while a later history is held (a scrub looks, it does not write), and when nothing
    /// changed. Past the cap, the refusal is said once.
    pub fn take_kept(&mut self) -> Option<Kept> {
        if !self.keeping.dirty || self.holds_later_history() {
            return None;
        }
        self.keeping.dirty = false;
        let now = kept_of(&self.cur)?;
        if self.keeping.held.as_ref() == Some(&now) {
            return None;
        }
        let bytes = canonical(&now).len() as u64;
        if bytes > PERSIST_CAP {
            // the store keeps what it has: nothing is truncated into it
            return (!std::mem::replace(&mut self.keeping.said, true)).then(|| {
                Kept::TooBig(format!(
                    "the kept values are {bytes} bytes of JSON, past the cap of {PERSIST_CAP}: they are not written"
                ))
            });
        }
        self.keeping.said = false;
        self.keeping.held = Some(now.clone());
        Some(Kept::Values(now))
    }
}
