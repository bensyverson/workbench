//! Keys to declared Controls (the retired JS page module's `keys.js`): the page knows no key of its own. Each Control's
//! `keys` map `KeyboardEvent.code`s to its targets, and a host override replaces a target's codes. The
//! held state turns key events into records: one per change for buttons, triggers and a toggle (a
//! repeat sends nothing), a nudge per key down for a number and a choice.

use crate::controls::{Control, Field, FieldTy, Kind, Record};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// What a key plays.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyTarget {
    Button(String),
    Trigger(usize),
    Down,
    Up,
    Prev,
    Next,
    Toggle,
}

/// A key's Control (by position in the list) and target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub control: usize,
    pub target: KeyTarget,
}

/// The target as a host override spells it: `<control>.<button>`, `<control>[<i>]`, `<control>.down`,
/// `.up`, `.prev`, `.next`, or `<control>` (a toggle).
pub fn target_text(name: &str, t: &KeyTarget) -> String {
    match t {
        KeyTarget::Button(b) => format!("{name}.{b}"),
        KeyTarget::Trigger(i) => format!("{name}[{i}]"),
        KeyTarget::Down => format!("{name}.down"),
        KeyTarget::Up => format!("{name}.up"),
        KeyTarget::Prev => format!("{name}.prev"),
        KeyTarget::Next => format!("{name}.next"),
        KeyTarget::Toggle => name.to_owned(),
    }
}

/// Every key target the Controls offer, as text.
pub fn key_targets(controls: &[Control]) -> Vec<String> {
    let mut out = Vec::new();
    for c in controls {
        for t in targets_of(c) {
            out.push(target_text(&c.name, &t));
        }
    }
    out
}

fn targets_of(c: &Control) -> Vec<KeyTarget> {
    match &c.kind {
        Kind::Buttons { buttons, .. } => buttons.iter().map(|b| KeyTarget::Button(b.clone())).collect(),
        Kind::Triggers { count, .. } => (0..*count).map(KeyTarget::Trigger).collect(),
        Kind::Number { .. } => vec![KeyTarget::Down, KeyTarget::Up],
        Kind::Choice { .. } => vec![KeyTarget::Prev, KeyTarget::Next],
        Kind::Toggle { .. } => vec![KeyTarget::Toggle],
        _ => Vec::new(),
    }
}

/// Each code a Control's declaration binds, with the target it plays.
fn codes_of(c: &Control) -> Vec<(String, KeyTarget)> {
    let mut out = Vec::new();
    match &c.kind {
        Kind::Buttons { buttons, keys, .. } => {
            for (b, codes) in buttons.iter().zip(keys) {
                out.extend(codes.iter().map(|k| (k.clone(), KeyTarget::Button(b.clone()))));
            }
        }
        Kind::Toggle { keys } => out.extend(keys.iter().map(|k| (k.clone(), KeyTarget::Toggle))),
        Kind::Number { down, up, .. } => {
            out.extend(down.iter().map(|k| (k.clone(), KeyTarget::Down)));
            out.extend(up.iter().map(|k| (k.clone(), KeyTarget::Up)));
        }
        Kind::Choice { prev, next, .. } => {
            out.extend(prev.iter().map(|k| (k.clone(), KeyTarget::Prev)));
            out.extend(next.iter().map(|k| (k.clone(), KeyTarget::Next)));
        }
        Kind::Triggers { keys, .. } => {
            out.extend(keys.iter().enumerate().map(|(i, k)| (k.clone(), KeyTarget::Trigger(i))))
        }
        _ => {}
    }
    out
}

/// The `KeyboardEvent.code`s a Control declares, each once, in declaration order: what a workbench judges two Controls'
/// claims on one key by (S121, S129).
pub fn claimed_codes(c: &Control) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (code, _) in codes_of(c) {
        if !out.contains(&code) {
            out.push(code);
        }
    }
    out
}

/// A key map that cannot be made: an override naming a target no Control offers.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMapError(pub String);

/// The key map the Controls declare, with no override: each code to the Control and target it plays, in
/// declaration order (the first Control declared takes a code two bind). The page's way in: it has no host
/// override, so the override's checks and messages stay out of its build.
pub fn declared_key_map(controls: &[Control]) -> BTreeMap<String, Hit> {
    let mut map: BTreeMap<String, Hit> = BTreeMap::new();
    for (i, c) in controls.iter().enumerate() {
        for (code, target) in codes_of(c) {
            map.entry(code).or_insert(Hit { control: i, target });
        }
    }
    map
}

/// The key map: each code to the Control and target it plays. The declarations' codes come first, in
/// declaration order (the first Control declared takes a code two bind); an override replaces every
/// code of each target it names.
pub fn key_map(controls: &[Control], over: &[(&str, &str)]) -> Result<BTreeMap<String, Hit>, KeyMapError> {
    if over.is_empty() {
        return Ok(declared_key_map(controls));
    }
    let targets = key_targets(controls);
    for (code, t) in over {
        if !targets.iter().any(|x| x == t) {
            return Err(KeyMapError(format!(
                "keys.{code}: {t} is not a target of the page's Controls: the targets are {}",
                if targets.is_empty() {
                    "none".into()
                } else {
                    targets.join(", ")
                }
            )));
        }
    }
    let mut map: BTreeMap<String, Hit> = BTreeMap::new();
    for (i, c) in controls.iter().enumerate() {
        for (code, target) in codes_of(c) {
            let text = target_text(&c.name, &target);
            if over.iter().any(|(_, t)| *t == text) {
                continue;
            }
            map.entry(code).or_insert(Hit { control: i, target });
        }
    }
    for (code, t) in over {
        for (i, c) in controls.iter().enumerate() {
            if let Some(target) = targets_of(c).into_iter().find(|x| target_text(&c.name, x) == *t) {
                map.insert((*code).to_owned(), Hit { control: i, target });
            }
        }
    }
    Ok(map)
}

/// What a key change makes.
#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    /// A code the map lacks: the page lets the key through.
    Unmapped,
    /// A key the page took that changes nothing (a repeat, a second code of a held button).
    Nothing,
    /// The record a change makes, for the Control at `control`.
    Record { control: usize, record: Record },
}

/// The codes holding one target down.
struct Held {
    control: usize,
    target: KeyTarget,
    codes: Vec<String>,
}

/// The Controls' state, played from keys.
pub struct KeyState<'a> {
    controls: Cow<'a, [Control]>,
    map: BTreeMap<String, Hit>,
    /// Sorted by (control, target): a handful of entries, so a sorted list costs less code than a map of sets.
    held: Vec<Held>,
    /// Each Control's current value, by position.
    values: Vec<Option<Field>>,
    locked: bool,
    focused: Option<usize>,
}

impl<'a> KeyState<'a> {
    /// A page whose Controls take keys starts locked until one gesture (`unlock`).
    pub fn new(controls: &'a [Control], map: BTreeMap<String, Hit>) -> KeyState<'a> {
        KeyState::of(Cow::Borrowed(controls), map)
    }

    /// The same, owning its Controls: for a holder that lives as long as the page does and cannot borrow them.
    pub fn owned(controls: Vec<Control>, map: BTreeMap<String, Hit>) -> KeyState<'static> {
        KeyState::of(Cow::Owned(controls), map)
    }

    fn of(controls: Cow<'a, [Control]>, map: BTreeMap<String, Hit>) -> KeyState<'a> {
        let values = controls.iter().map(Control::first_value).collect();
        KeyState {
            controls,
            locked: !map.is_empty(),
            map,
            held: Vec::new(),
            values,
            focused: None,
        }
    }

    /// The code each key plays.
    pub fn map(&self) -> &BTreeMap<String, Hit> {
        &self.map
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn unlock(&mut self) {
        self.locked = false;
    }

    /// The Control whose text field has focus takes every key.
    pub fn focus(&mut self, control: Option<usize>) {
        self.focused = control;
    }

    fn is_held(&self, control: usize, t: &KeyTarget) -> bool {
        self.held
            .iter()
            .any(|h| h.control == control && h.target == *t && !h.codes.is_empty())
    }

    /// The codes of a target, its entry made (empty) in its sorted place when it has none.
    fn held_codes(&mut self, control: usize, t: &KeyTarget) -> &mut Vec<String> {
        let at = match self
            .held
            .binary_search_by(|h| (h.control, &h.target).cmp(&(control, t)))
        {
            Ok(at) => at,
            Err(at) => {
                let held = Held {
                    control,
                    target: t.clone(),
                    codes: Vec::new(),
                };
                self.held.insert(at, held);
                at
            }
        };
        &mut self.held[at].codes
    }

    fn buttons(&self, control: usize) -> Record {
        let mut r = Record::new();
        if let Kind::Buttons { buttons, .. } = &self.controls[control].kind {
            for b in buttons {
                r.set(b, Field::Bool(self.is_held(control, &KeyTarget::Button(b.clone()))));
            }
        }
        r
    }

    fn trigger(&self, control: usize, i: usize, on: bool) -> Record {
        let c = &self.controls[control];
        let first = match &c.kind {
            Kind::Triggers { first, .. } => *first,
            _ => 0,
        };
        let index = first + i as i64;
        let index = match c.schema.field("index").map(|f| &f.ty) {
            Some(FieldTy::F64 { .. }) => Field::Num(index as f64),
            _ => Field::Int(index),
        };
        Record::new()
            .with("index", index)
            .with("on", Field::Bool(on))
            .with("velocity", Field::Num(1.0))
    }

    /// A key code going down or up.
    pub fn press(&mut self, code: &str, down: bool) -> Pressed {
        if self.locked {
            return Pressed::Unmapped;
        }
        let Some(hit) = self.map.get(code).cloned() else {
            return Pressed::Unmapped;
        };
        // a key typed into a text field is the field's; one let up that was held before the field took
        // focus is still let go, or the button it held would stay held
        if self.focused.is_some() && (down || !self.held.iter().any(|h| h.codes.iter().any(|c| c == code))) {
            return Pressed::Unmapped;
        }
        let Hit { control: n, target: t } = hit;
        let was = self.is_held(n, &t);
        let codes = self.held_codes(n, &t);
        let at = codes.iter().position(|c| c == code);
        match (down, at) {
            (true, None) => codes.push(code.to_owned()),
            (false, Some(at)) => {
                codes.remove(at);
            }
            _ => {}
        }
        let changed = was != self.is_held(n, &t);
        let c = &self.controls[n];
        let value = |f: Field| Record::new().with("value", f);
        let record = match &c.kind {
            Kind::Buttons { .. } if changed => self.buttons(n),
            Kind::Triggers { .. } if changed => match t {
                KeyTarget::Trigger(i) => self.trigger(n, i, down),
                _ => return Pressed::Nothing,
            },
            Kind::Toggle { .. } if down && changed => {
                let v = !matches!(self.values[n], Some(Field::Bool(true)));
                self.values[n] = Some(Field::Bool(v));
                value(Field::Bool(v))
            }
            Kind::Number { .. } if down => {
                let (lo, hi) = c.value_range().unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
                let step = c.step().unwrap_or((hi - lo) / 100.0);
                let now = self.values[n].as_ref().and_then(Field::as_f64).unwrap_or(0.0);
                let v = (now + if t == KeyTarget::Up { step } else { -step }).max(lo).min(hi);
                let f = if matches!(c.schema.field("value").map(|f| &f.ty), Some(FieldTy::Int { .. })) {
                    Field::Int(bench_math::round_half_up(v) as i64)
                } else {
                    Field::Num(v)
                };
                self.values[n] = Some(f.clone());
                value(f)
            }
            Kind::Choice { .. } if down => {
                let Some(FieldTy::Member(opts)) = c.schema.field("value").map(|f| &f.ty) else {
                    return Pressed::Nothing;
                };
                let i = match &self.values[n] {
                    Some(Field::Member(m)) => opts.iter().position(|o| o == m).map_or(-1, |p| p as i64),
                    _ => -1,
                };
                let j = (i + if t == KeyTarget::Next { 1 } else { -1 }).clamp(0, opts.len() as i64 - 1) as usize;
                let f = Field::Member(opts[j].clone());
                self.values[n] = Some(f.clone());
                value(f)
            }
            _ => return Pressed::Nothing,
        };
        Pressed::Record { control: n, record }
    }

    /// The records that let go of everything held, for a blur: each held button up (one record per
    /// Control), each held trigger off. Nothing is held afterward.
    pub fn release(&mut self) -> Vec<(usize, Record)> {
        let mut triggers: Vec<(usize, usize)> = Vec::new();
        let mut buttons = Vec::new();
        for h in &self.held {
            if h.codes.is_empty() {
                continue;
            }
            match (&self.controls[h.control].kind, &h.target) {
                (Kind::Triggers { .. }, KeyTarget::Trigger(i)) => triggers.push((h.control, *i)),
                (Kind::Buttons { .. }, _) if !buttons.contains(&h.control) => buttons.push(h.control),
                _ => {}
            }
        }
        // every entry, a toggle's, a nudge's and a choice's too: their keyup went with the focus, and a code
        // left held would make the next press of it no change
        for h in &mut self.held {
            h.codes.clear();
        }
        let mut released: Vec<(usize, Record)> = buttons.into_iter().map(|n| (n, self.buttons(n))).collect();
        released.extend(triggers.into_iter().map(|(n, i)| (n, self.trigger(n, i, false))));
        released
    }
}
