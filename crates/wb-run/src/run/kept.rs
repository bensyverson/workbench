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
use bench_check::{Checked, DeclInfo, DeclRef, TyId, TyKind};
use bench_rt::{Key, Val, binary};
use std::collections::BTreeSet;
use std::rc::Rc;
use wb_base::{OrderedMap, Value};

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
/// (`[name.read]`): a list, a set or a map loses only the entries that hold such a name and keeps the rest
/// in order, and anything else takes what `init` gave. The second list says so, a message each.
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
            let read = read_away(next, f.ty, &value, program, &mut Vec::new());
            match read {
                Read::Kept => Some((f.index, value)),
                Read::Dropped(why) => {
                    dropped.push(format!("`{}` is not kept: its value no longer reads ({why})", f.name));
                    None
                }
                Read::Trimmed(value) => {
                    dropped.push(format!(
                        "`{}` loses the entries that hold a name no longer declared",
                        f.name
                    ));
                    Some((f.index, value))
                }
            }
        })
        .collect();
    (puts, dropped)
}

/// Whether a value of `ty` can hold a name. `seen` ends the walk of a type that holds itself.
fn holds_name(ck: &Checked, ty: TyId, seen: &mut Vec<TyId>) -> bool {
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

/// How a value that can hold a name read against the edited Program ([`read_away`]).
enum Read {
    /// Every entry reads.
    Kept,
    /// The value as a whole no longer reads, with why: it takes the value `init` gives.
    Dropped(String),
    /// A list or a map lost some entries and keeps the rest, in order: the value it keeps, made of
    /// the original entries, each one untouched.
    Trimmed(Val),
}

/// Whether `text` is a name of the kind `kind` the edited build declares (`[name.kind]`): the data
/// file's names for a data kind (`name <Name> from …`, read from there as `json_to_val_names` does —
/// a Program's `declared_names` holds none), else what `program` declared at build time.
fn declares(epoch: &Epoch<'_>, program: &str, kind: DeclRef, text: &str) -> bool {
    if let Some(listed) = epoch.ck.data_names.get(&kind) {
        return listed.iter().any(|n| n.as_str() == text);
    }
    epoch.program.with(|p| p.declares_name(program, kind, text))
}

/// Whether the name a `NameKind` or `TypedName` value of `ty` holds reads against the edited build
/// ([`declares`]). A value that is not a name string is not one of these, and reads as its own type says.
fn name_reads(epoch: &Epoch<'_>, ty: TyId, v: &Val, program: &str) -> bool {
    let kind = match epoch.ck.types.kind(ty) {
        TyKind::NameKind(d) | TyKind::TypedName(d, _) => *d,
        _ => return true,
    };
    match v {
        Val::Str(text) => declares(epoch, program, kind, text),
        _ => true,
    }
}

/// Reads a value that can hold a name against the edited Program, and says what survives of it.
///
/// - **A list** (`[Col]`) and a `Set<Col>` drop the entries whose name the Program no longer declares and
///   keep the rest, in order.
/// - **A map** (`[Col: T]`, and a map keyed or valued by a name) drops an entry whose key or value holds
///   such a name and keeps the rest, in order.
/// - **Anything else** takes the value `init` gives: a single name or optional, a tuple, a record or a union
///   case, a list or map whose entries hold the name deeper (a name inside a record inside a list), and a
///   value with no JSON form.
///
/// `seen` holds the types the walk is inside; one that holds itself is judged as a whole, as its cycle is.
fn read_away(epoch: &Epoch<'_>, ty: TyId, v: &Val, program: &str, seen: &mut Vec<TyId>) -> Read {
    if !holds_name(&epoch.ck, ty, &mut Vec::new()) {
        return Read::Kept;
    }
    if seen.contains(&ty) {
        return whole_read(epoch, ty, v, program);
    }
    seen.push(ty);
    let r = entries_of(epoch, ty, v, program);
    seen.pop();
    r
}

/// The entries of a list, set or map whose elements can hold a name at any depth.
///
/// A list or a set drops the entries whose name `program` no longer declares; a map drops an entry
/// whose key or value is such a name. Each entry that stays is the original value, untouched: only
/// the name halves are read, never a JSON form of the entry. A half whose type holds a name deeper
/// than the half itself cannot be judged entry by entry, and decides the value as a whole, as now.
fn entries_of(epoch: &Epoch<'_>, ty: TyId, v: &Val, program: &str) -> Read {
    let (key_ty, val_ty) = match epoch.ck.types.kind(ty) {
        TyKind::List { elem, .. } | TyKind::Set(elem) => (*elem, None),
        TyKind::Map(k, val, _) => (*k, Some(*val)),
        _ => return whole_read(epoch, ty, v, program),
    };
    let is_name = |t: TyId| matches!(epoch.ck.types.kind(t), TyKind::NameKind(_) | TyKind::TypedName(..));
    // An entry is judged by its name halves alone when neither half's type holds a name deeper than
    // the half itself; a half that does decides the whole value, as JSON reads it.
    let shallow = |t: TyId| is_name(t) || !holds_name(&epoch.ck, t, &mut Vec::new());
    if !(shallow(key_ty) && val_ty.is_none_or(shallow)) {
        return whole_read(epoch, ty, v, program);
    }
    // The entry stays when its key and its value read: a name, judged by its text; anything else the
    // state holds it as, and it is the original entry that stays.
    match v {
        Val::List(xs) => {
            let mut kept: Vec<Val> = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                if name_reads(epoch, key_ty, x, program) {
                    kept.push(x.clone());
                }
            }
            if kept.len() == xs.len() {
                Read::Kept
            } else {
                Read::Trimmed(Val::list(kept))
            }
        }
        Val::Set(s) => {
            let mut out: OrderedMap<Key, ()> = OrderedMap::new();
            let mut kept = 0;
            for (k, _) in s.iter() {
                if name_reads(epoch, key_ty, &k.0, program) {
                    out.insert(k.clone(), ());
                    kept += 1;
                }
            }
            if kept == s.len() {
                Read::Kept
            } else {
                Read::Trimmed(Val::Set(Rc::new(out)))
            }
        }
        Val::Map(m) => {
            let mut out: OrderedMap<Key, Val> = OrderedMap::new();
            let mut kept = 0;
            for (k, val) in m.iter() {
                let reads = name_reads(epoch, key_ty, &k.0, program)
                    && val_ty.is_none_or(|t| name_reads(epoch, t, val, program));
                if reads {
                    out.insert(k.clone(), val.clone());
                    kept += 1;
                }
            }
            if kept == m.len() {
                Read::Kept
            } else {
                Read::Trimmed(Val::Map(Rc::new(out)))
            }
        }
        // A shape no run made: the whole value, as JSON reads it.
        _ => whole_read(epoch, ty, v, program),
    }
}

/// The value as a whole: kept when every name in it still reads, else the reason it takes what `init` gives.
fn whole_read(epoch: &Epoch<'_>, ty: TyId, v: &Val, program: &str) -> Read {
    match bench_eval::json::val_to_json(&epoch.ck, ty, v).and_then(|json| epoch.json_to_val(program, ty, &json)) {
        Ok(_) => Read::Kept,
        Err(e) => Read::Dropped(e),
    }
}

/// What survives of a field of a state kept whole across an edit (`[host.keep]`) whose value can hold a
/// name ([`stale_fields`]).
pub(super) enum FieldFate {
    /// The value as a whole no longer reads, and a read by a name never fails (`[name.read]`): the field
    /// takes the value `init` gives.
    Reset,
    /// A list or a map lost entries and keeps the rest, in order: the value it keeps.
    Trimmed(Val),
}

/// The fields of a state kept whole across an edit (`[host.keep]`) whose value holds a name `program`
/// no longer declares, and what each takes: [`FieldFate::Reset`] when the whole value no longer reads,
/// [`FieldFate::Trimmed`] when a list or a map only lost entries. A field that reads whole is not in the
/// list. `None` when `carried` is not a record.
pub(super) fn stale_fields(epoch: &Epoch<'_>, carried: &Val, program: &str) -> Option<Vec<(usize, FieldFate)>> {
    let Val::Record(r) = carried else {
        return None;
    };
    let Some(DeclInfo::Record { fields }) = epoch.ck.decl(r.decl) else {
        return None;
    };
    let mut stale = Vec::new();
    for (i, f) in fields.iter().enumerate() {
        let v = r.fields.get(i)?;
        if !holds_name(&epoch.ck, f.ty, &mut Vec::new()) {
            continue;
        }
        match read_away(epoch, f.ty, v, program, &mut Vec::new()) {
            Read::Dropped(_) => stale.push((i, FieldFate::Reset)),
            Read::Trimmed(value) => stale.push((i, FieldFate::Trimmed(value))),
            Read::Kept => {}
        }
    }
    Some(stale)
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

    /// Offers every field the store was read for at the next asking, changed or not.
    pub fn offer_kept(&mut self) {
        self.keeping.held = None;
        self.stepped_kept();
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
