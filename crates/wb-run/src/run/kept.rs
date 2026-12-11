//! `persist` fields (bench/HOST.md `[host.persist]`, `[host.persist-rewind]`): the host reads what it kept and tells the
//! run before its first instant (`restore_kept`), and asks what to keep after (`take_kept`). The run does no I/O.
//!
//! What the store was read for enters the log as one value input, [`STORE_INPUT`], at 0: `{"read": [<field>, …],
//! "kept": {<field>: <value>}}`, every `persist` field looked up and those that held a value. So a replay restores the
//! same, and a run offers to keep only a field its log says was read: never one it would write over unseen. Unlike
//! another input it is applied as it is logged, since the state shows it before any instant (a `.demand` Program may have
//! none), and again after a rewind to the start.
//!
//! What is offered to keep is read from the state, only from the live end: nothing while a later history is held, and
//! nothing a rewind's own replay stepped.

use super::epoch::Epoch;
use super::*;
use crate::log::{Input, InputKind};
use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_rt::{Val, binary};
use std::collections::BTreeSet;
use wb_base::Value;

/// The name the kept values' log entry carries: the capability's own.
pub const STORE_INPUT: &str = "host.store";

/// The entry's list of the fields the store was read for.
const READ: &str = "read";
/// The entry's object of the values the store held.
const KEPT: &str = "kept";

/// The log entry's value: the fields the store was read for, and what it held.
pub(crate) fn store_entry<'n>(read: impl Iterator<Item = &'n str>, kept: Vec<(&str, Value)>) -> Value {
    Value::object([
        (READ, Value::Array(read.map(Value::string).collect())),
        (KEPT, Value::object(kept)),
    ])
}

/// The fields an entry says were read, and the values it holds; `None` when it is not an entry's shape.
fn entry_parts(entry: &Value) -> Option<(Vec<&str>, &Value)> {
    let Some(Value::Array(read)) = entry.get(READ) else {
        return None;
    };
    let kept = entry.get(KEPT).filter(|k| matches!(k, Value::Object(_)))?;
    Some((read.iter().map(Value::as_str).collect::<Option<_>>()?, kept))
}

/// What the run holds of the host's store.
#[derive(Default)]
pub(super) struct Keeping {
    /// The fields the log says the store was read for: no other is ever offered.
    read: BTreeSet<String>,
    /// Those fields as last read or offered.
    held: Option<Value>,
    /// A step ran since what to keep was last asked.
    dirty: bool,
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

/// `fields` (an object) without those the store was not read for.
fn only_read(fields: Value, read: &BTreeSet<String>) -> Option<Value> {
    let Value::Object(all) = fields else {
        return None;
    };
    let picked: Vec<(&str, Value)> = all
        .iter()
        .filter(|(name, _)| read.contains(name.as_str()))
        .map(|(name, v)| (name.as_str(), v.clone()))
        .collect();
    (!picked.is_empty()).then(|| Value::object(picked))
}

/// Puts the kept `values` into the state `epoch` holds. A value that does not read as its field's type is left out and
/// named. `Err` when the engine could not write the state, which it then does not hold.
pub(super) fn put_kept(epoch: &mut Epoch<'_>, program: &str, values: &Value) -> Result<Vec<String>, String> {
    let mut puts = Vec::new();
    let mut dropped = Vec::new();
    for f in &epoch.lang.kept {
        let Some(json) = values.get(&f.name) else {
            continue;
        };
        match epoch.json_to_val(program, f.ty, json) {
            Ok(v) => puts.push((f.index, v)),
            Err(why) => dropped.push(format!(
                "the kept value of `{}` is dropped: it is not the field's shape now ({why})",
                f.name
            )),
        }
    }
    put_fields(epoch, puts)?;
    Ok(dropped)
}

/// The values the `keep` fields of `next` take from the state of `old`, the build it replaces (`[host.keep]`): each
/// field of the old state with the same name and type, crossing in its binary form, which each engine reads and writes
/// alike. A field with no such counterpart is left as `init` made it. The old field need not have been marked.
///
/// So is one whose value holds a name `program` no longer declares, since a read by a name never fails
/// (`[name.read]`); the second list says so, a message each.
pub(super) fn carried(old: &Epoch<'_>, next: &Epoch<'_>, program: &str) -> (Vec<(usize, Val)>, Vec<String>) {
    let mut dropped = Vec::new();
    if next.lang.keep.is_empty() {
        return (Vec::new(), dropped);
    }
    let state = old.engine.state();
    let Some(Val::Record(r)) = &state else {
        return (Vec::new(), dropped);
    };
    let Some(DeclInfo::Record { fields }) = old.ck.decl(r.decl) else {
        return (Vec::new(), dropped);
    };
    let puts = next
        .lang
        .keep
        .iter()
        .filter_map(|f| {
            let at = fields.iter().position(|o| o.name == f.name)?;
            let was = fields[at].ty;
            if binary::schema(&old.ck, was).ok()? != binary::schema(&next.ck, f.ty).ok()? {
                return None;
            }
            let bytes = binary::encode(&old.ck, was, &r.field(&old.ck, at)).ok()?;
            // no cap: these bytes are a live state's, which a decoder's limit against forged lengths would drop
            let value = binary::decode_within(&next.ck, f.ty, &bytes, u64::MAX).ok()?;
            if holds_name(&next.ck, f.ty, &mut Vec::new()) {
                // the names are judged as a host's are: through JSON, against what `program` declares
                let read = bench_eval::json::val_to_json(&next.ck, f.ty, &value)
                    .and_then(|json| next.json_to_val(program, f.ty, &json));
                if let Err(why) = read {
                    dropped.push(format!("`{}` is not kept: its value no longer reads ({why})", f.name));
                    return None;
                }
            }
            Some((f.index, value))
        })
        .collect();
    (puts, dropped)
}

/// Whether a value of `ty` can hold a name. `seen` ends the walk of a type that holds itself.
pub(super) fn holds_name(ck: &Checked, ty: TyId, seen: &mut Vec<TyId>) -> bool {
    if seen.contains(&ty) {
        return false;
    }
    seen.push(ty);
    let parts: Vec<TyId> = match ck.types.kind(ty) {
        TyKind::NameKind(_) | TyKind::TypedName(..) => return true,
        TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => vec![*elem],
        TyKind::Map(k, v, _) => vec![*k, *v],
        TyKind::Tuple(ts) => ts.clone(),
        TyKind::Record(d) => match ck.decl(*d) {
            Some(DeclInfo::Record { fields }) => fields.iter().map(|f| f.ty).collect(),
            _ => Vec::new(),
        },
        TyKind::Union(d) => match ck.decl(*d) {
            Some(DeclInfo::Union { cases }) => cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    parts.into_iter().any(|t| holds_name(ck, t, seen))
}

/// The fields of a state kept whole across an edit (`[host.keep]`) that no longer read: a field whose value holds a
/// name `program` no longer declares reads nothing, and a read by a name never fails (`[name.read]`), so such a field
/// takes the value `init` gives and the run says so — one note per field, in the second list. `None` when `carried`
/// is not a record.
pub(super) fn stale_fields(epoch: &Epoch<'_>, carried: &Val, program: &str) -> Option<(Vec<usize>, Vec<String>)> {
    let Val::Record(r) = carried else {
        return None;
    };
    let Some(DeclInfo::Record { fields }) = epoch.ck.decl(r.decl) else {
        return None;
    };
    let mut stale = Vec::new();
    let mut notes = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        let v = r.fields.get(i)?;
        if !holds_name(&epoch.ck, f.ty, &mut Vec::new()) {
            continue;
        }
        // the names are judged as a host's are: through JSON, against what `program` declares
        let read =
            bench_eval::json::val_to_json(&epoch.ck, f.ty, v).and_then(|json| epoch.json_to_val(program, f.ty, &json));
        if let Err(why) = read {
            stale.push(i);
            notes.push(format!("`{}` is not kept: its value no longer reads ({why})", f.name));
        }
    }
    Some((stale, notes))
}

/// Writes each value of `puts` into its field of the state `epoch` holds, and reads its `out` paths again. `Err` when
/// the engine could not write the state, which it then does not hold.
pub(super) fn put_fields(epoch: &mut Epoch<'_>, puts: Vec<(usize, Val)>) -> Result<(), String> {
    let state = epoch.engine.state();
    let Some(Val::Record(r)) = &state else {
        return Err("there is no state to restore into".to_string());
    };
    let mut rec = Rec {
        decl: r.decl,
        index: r.index,
        fields: r.fields.clone(),
    };
    for (index, v) in puts {
        if let Some(slot) = rec.fields.get_mut(index) {
            *slot = v;
        }
    }
    rec.refresh(&epoch.ck);
    if !epoch.engine.set_state(Val::Record(Rc::new(rec))) {
        return Err("the engine could not write the kept values into the state".to_string());
    }
    Ok(())
}

impl<'a> Run<'a> {
    /// Tells the run what the host's store holds for this Program, an object by field name (empty on a first visit),
    /// before its first instant. Every `persist` field is logged as read, with the value the store holds restored; true
    /// when the Program has any. Not to be called when the store could not be read. After an instant it is refused (N021).
    pub fn restore_kept(&mut self, stored: &Value) -> Result<bool, RunError> {
        if self.cur.lang.kept.is_empty() {
            return Ok(false);
        }
        let lang = &self.cur.lang;
        let picked: Vec<(&str, Value)> = lang
            .kept
            .iter()
            .filter_map(|f| Some((f.name.as_str(), stored.get(&f.name)?.clone())))
            .collect();
        let entry = store_entry(lang.kept.iter().map(|f| f.name.as_str()), picked);
        self.input(Input::value(Seconds::ZERO, STORE_INPUT, entry))?;
        Ok(true)
    }

    /// What the store's entry would be refused for, beyond a stamp already run.
    pub(super) fn check_store(&self, input: &Input) -> Result<(), RunError> {
        if self.cur.lang.kept.is_empty() {
            return Err(self.no_input(input, "value"));
        }
        if entry_parts(&input.json_value()).is_none() {
            return Err(refuse(
                N012,
                "the store's entry is `{\"read\": [<field>, …], \"kept\": {<field>: <value>}}`",
            ));
        }
        if input.t != Seconds::ZERO {
            return Err(refuse(N021, "the kept values enter at the start, at 0"));
        }
        Ok(())
    }

    /// Puts the logged kept values into the state, before any instant.
    pub(super) fn apply_kept(&mut self, input: &Input) {
        let value = input.json_value();
        let Some((read, kept)) = entry_parts(&value) else {
            return;
        };
        // a rewind to the start applies the entry again, and `held` is what was last offered, not this
        let first = self.keeping.read.is_empty();
        self.keeping.read.extend(read.iter().map(|f| f.to_string()));
        match put_kept(&mut self.cur, &self.name, kept) {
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
                    at: None,
                });
            }
        }
        if first {
            self.keeping.held = kept_of(&self.cur).and_then(|f| only_read(f, &self.keeping.read));
        }
        self.rebase();
    }

    /// A step ran: what is kept may have changed.
    pub(super) fn stepped_kept(&mut self) {
        self.keeping.dirty = !self.cur.lang.kept.is_empty();
    }

    /// Whether the Program's state has `persist` fields.
    pub fn keeps_values(&self) -> bool {
        !self.cur.lang.kept.is_empty()
    }

    /// Forgets that anything stepped: what a rewind or a recovery's replay made is not the person's doing. What the
    /// values then stand at is not offered yet either: it is still the last thing the host was told of, and the run
    /// offers it at its next step (a recovery's replay may have kept values the host never got — leaf Q14T8X).
    pub fn forget_stepped(&mut self) {
        self.keeping.dirty = false;
    }

    /// What the host is to keep, an object by field name: the `persist` fields the store was read for, as they stand,
    /// when a step has changed them since the read or the last asking. `None` while a later history is held (a scrub
    /// looks, it does not write), and when nothing changed. The cap on the document is the writer's to hold.
    pub fn take_kept(&mut self) -> Option<Value> {
        if !self.keeping.dirty || self.holds_later_history() {
            return None;
        }
        self.keeping.dirty = false;
        let now = only_read(kept_of(&self.cur)?, &self.keeping.read)?;
        if self.keeping.held.as_ref() == Some(&now) {
            return None;
        }
        self.keeping.held = Some(now.clone());
        Some(now)
    }
}
