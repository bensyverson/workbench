//! A Control as typed data (VIEWS.md `[control.kinds]`, the retired JS API.md's Controls table): the closed list of
//! kinds with the keys each one takes, the record a Control makes and the type that record is judged
//! against. A record is checked, never clamped (`[control.refused]`): one outside its declaration is
//! refused with N012 and nothing is logged.

use bench_check::{Checked, DeclInfo, TyId, TyKind};

/// The code a record outside its Control's declaration is refused with (the retired JS run module's `N012`).
pub const N012: &str = "N012";

/// A text Control with no `max` holds this many characters (`.text`'s default).
pub const TEXT_MAX: usize = 256;

/// A value a record's field holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Num(f64),
    Int(i64),
    Bool(bool),
    Str(String),
    /// A `vec2` or `vec3`: its components.
    Vec(Vec<f64>),
    Points(Vec<[f64; 2]>),
    /// A member of an enum, by name.
    Member(String),
    /// An optional's `none`: the Program picks (VIEWS.md `[control.auto]`). As a Control shows it, the value the Program
    /// picked when the Control `shows:` one; in a record, always `Auto(None)`.
    Auto(Option<Box<Field>>),
}

impl Field {
    /// The number a numeric field holds.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Field::Num(n) => Some(*n),
            Field::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    fn json(&self, out: &mut String) {
        match self {
            Field::Num(n) => out.push_str(&num_json(*n)),
            Field::Int(i) => out.push_str(&i.to_string()),
            Field::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Field::Str(s) | Field::Member(s) => str_json(s, out),
            Field::Vec(v) => {
                out.push('[');
                for (i, n) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&num_json(*n));
                }
                out.push(']');
            }
            Field::Auto(_) => out.push_str("null"),
            Field::Points(ps) => {
                out.push('[');
                for (i, p) in ps.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!("[{},{}]", num_json(p[0]), num_json(p[1])));
                }
                out.push(']');
            }
        }
    }
}

fn num_json(n: f64) -> String {
    if n.is_finite() { format!("{n}") } else { "null".into() }
}

fn str_json(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// What a Control sends: a record's fields in the order its type declares them.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Record(pub Vec<(String, Field)>);

impl Record {
    pub fn new() -> Record {
        Record::default()
    }

    /// Builder: a field.
    pub fn with(mut self, name: &str, f: Field) -> Record {
        self.set(name, f);
        self
    }

    pub fn set(&mut self, name: &str, f: Field) {
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = f,
            None => self.0.push((name.to_owned(), f)),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Field> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, f)| f)
    }

    /// The record as a JSON object, the form the run's log keeps a Control's input in.
    pub fn json(&self) -> String {
        let mut out = String::from("{");
        for (i, (n, f)) in self.0.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            str_json(n, &mut out);
            out.push(':');
            f.json(&mut out);
        }
        out.push('}');
        out
    }
}

/// The type of a record's field, with the range its declaration gives it.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldTy {
    F64 {
        lo: f64,
        hi: f64,
    },
    Int {
        lo: f64,
        hi: f64,
    },
    Bool,
    Str,
    Vec(u8),
    Points {
        max: Option<u64>,
    },
    Member(Vec<String>),
    /// A type the closed list of kinds does not put in a record: any field value is taken.
    Any,
}

impl FieldTy {
    /// The range a numeric field is held to.
    pub fn range(&self) -> Option<(f64, f64)> {
        match self {
            FieldTy::F64 { lo, hi } | FieldTy::Int { lo, hi } => Some((*lo, *hi)),
            _ => None,
        }
    }

    fn name(&self) -> String {
        match self {
            FieldTy::F64 { .. } => "f64".into(),
            FieldTy::Int { .. } => "int".into(),
            FieldTy::Bool => "bool".into(),
            FieldTy::Str => "str".into(),
            FieldTy::Vec(n) => format!("vec{n}"),
            FieldTy::Points { .. } => "a list of points".into(),
            FieldTy::Member(m) => m.join(" | "),
            FieldTy::Any => "any".into(),
        }
    }
}

/// One field of a Control's record type.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldDecl {
    pub name: String,
    pub ty: FieldTy,
    /// A field with a default may be left out of a record.
    pub has_default: bool,
    /// The default's value when it is a literal the declaration writes (a number, a bool, a text, a
    /// member, a `vec2` or `vec3` of numbers); `None` for a computed one or none.
    pub default: Option<Field>,
}

/// The record type of a Control's Event input.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Schema {
    pub fields: Vec<FieldDecl>,
}

impl Schema {
    /// The schema of the record type `rec`, read from the checked program's declarations.
    pub fn of(ck: &Checked, rec: TyId) -> Option<Schema> {
        let TyKind::Record(d) = ck.types.kind(rec) else {
            return None;
        };
        let Some(DeclInfo::Record { fields }) = ck.decl(*d) else {
            return None;
        };
        Some(Schema {
            fields: fields
                .iter()
                .map(|f| {
                    let ty = field_ty(ck, f.ty);
                    FieldDecl {
                        name: f.name.clone(),
                        // an optional field left out is `none`, as Bench's own record construction takes it
                        has_default: f.default.is_some() || matches!(ck.types.kind(f.ty), TyKind::Optional(_)),
                        default: f
                            .default
                            .and_then(|e| crate::controls_read::literal_default(ck, *d, e, &ty)),
                        ty,
                    }
                })
                .collect(),
        })
    }

    pub fn field(&self, name: &str) -> Option<&FieldDecl> {
        self.fields.iter().find(|f| f.name == name)
    }
}

pub(crate) fn field_ty(ck: &Checked, t: TyId) -> FieldTy {
    let types = &ck.types;
    let (base, lo, hi) = match types.range_of(t) {
        Some((b, lo, hi)) => (types.decay(b), lo, hi),
        None => (types.decay(t), f64::NEG_INFINITY, f64::INFINITY),
    };
    match types.kind(base) {
        TyKind::Float(_) => FieldTy::F64 { lo, hi },
        TyKind::Int(_) => FieldTy::Int { lo, hi },
        TyKind::Bool => FieldTy::Bool,
        TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => FieldTy::Str,
        TyKind::Vec(n) | TyKind::VecF(n) => FieldTy::Vec(*n),
        TyKind::List { elem, max } if matches!(types.kind(types.decay(*elem)), TyKind::Vec(2) | TyKind::VecF(2)) => {
            FieldTy::Points { max: *max }
        }
        TyKind::Enum(d) => match ck.decl(*d) {
            Some(DeclInfo::Enum { members }) => FieldTy::Member(members.clone()),
            _ => FieldTy::Any,
        },
        TyKind::Optional(inner) => field_ty(ck, *inner),
        _ => FieldTy::Any,
    }
}

/// A number Control's curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Curve {
    #[default]
    Linear,
    Log,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NumberLook {
    #[default]
    Slider,
    Knob,
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChoiceLook {
    /// No look written: a menu past three members, else radios.
    #[default]
    Auto,
    Menu,
    Tabs,
    Radio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PointsLook {
    #[default]
    Curve,
    List,
}

/// How soon a Control's records reach the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Latency {
    #[default]
    Frame,
    Direct,
}

/// A number Control's MIDI: a control change on a channel, or on any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Midi {
    pub cc: u8,
    pub channel: Option<u8>,
}

/// The closed list of Control kinds, each with the keys it takes. Keys are `KeyboardEvent.code`s.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// `bool` fields, one per button: `keys` and `gamepad` hold one entry per button, in the record's order.
    Buttons {
        buttons: Vec<String>,
        keys: Vec<Vec<String>>,
        gamepad: Vec<i64>,
    },
    Toggle {
        keys: Vec<String>,
    },
    Number {
        step: Option<f64>,
        curve: Curve,
        look: NumberLook,
        down: Vec<String>,
        up: Vec<String>,
        axis: Option<i64>,
        midi: Option<Midi>,
    },
    Vector,
    Color,
    Choice {
        look: ChoiceLook,
        prev: Vec<String>,
        next: Vec<String>,
    },
    Text {
        max: usize,
        lines: usize,
    },
    Pick,
    Points {
        look: PointsLook,
    },
    Triggers {
        count: usize,
        first: i64,
        keys: Vec<String>,
        /// Notes on a channel (`midi: .(channel: n)`), or on any (`Some(None)`); `None` takes no MIDI.
        midi: Option<Option<u8>>,
    },
    /// The Event input's own record, of any shape (`[control.kinds]`): only a view sends it.
    Record,
    /// A file a person gives (`[host.file-control]`): plays the host's `File`. `accept` holds media types,
    /// `<type>/*` and extensions (empty takes any file); `multiple` lets a pick give several.
    File {
        accept: Vec<String>,
        multiple: bool,
    },
}

impl Kind {
    /// The kind's name as `.<kind>(…)` writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Buttons { .. } => "buttons",
            Kind::Toggle { .. } => "toggle",
            Kind::Number { .. } => "number",
            Kind::Vector => "vector",
            Kind::Color => "color",
            Kind::Choice { .. } => "choice",
            Kind::Text { .. } => "text",
            Kind::Pick => "pick",
            Kind::Points { .. } => "points",
            Kind::Triggers { .. } => "triggers",
            Kind::Record => "record",
            Kind::File { .. } => "file",
        }
    }
}

/// One instance of a keyed Control (`each`): its key, its own target and the range it narrows or widens.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Instance {
    pub key: String,
    pub to: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// What the instance shows first.
    pub value: Option<Field>,
}

/// A declared Control.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub name: String,
    pub label: String,
    /// The rest of its doc comment after the title line: the row's tooltip.
    pub note: Option<String>,
    /// What a number measures (`.number(unit: "mm")`), shown after its value field.
    pub unit: Option<String>,
    /// A choice's `label: <fn>`, evaluated for each member it names: the member and the text its option shows.
    pub labels: Vec<(String, String)>,
    /// The members whose `label:` function trapped: the option shows the member as words and a host reports each.
    pub label_traps: Vec<bench_eval::LabelTrap>,
    pub kind: Kind,
    pub schema: Schema,
    /// Where a commit writes (`"param.<name>"` or `"arg.<address>"`).
    pub to: Option<String>,
    /// The fields of the state it shows after each step, outermost first (`shows:`, `[control.shows]`).
    pub shows: Option<Vec<String>>,
    /// Whether its records reach an Event input of the run (a Control with only a `to` plays a target).
    pub input: bool,
    /// Whether its target is optional (`[control.auto]`): `none` there is the Program's pick, and the form draws an auto
    /// checkbox beside the field.
    pub auto: bool,
    /// A keyed Control's instances; its records gain `key: str`.
    pub instances: Option<Vec<Instance>>,
    /// What the Control shows first: its record's `value` as the run began with it.
    pub first: Option<Field>,
    pub latency: Latency,
    /// A pick's rows, read from its data file by the host (the library reads no file): what the
    /// generated view lists.
    pub rows: Vec<PickRow>,
}

/// One row of a pick's data file: its key (what `value` holds) and the text it is listed as.
#[derive(Clone, Debug, PartialEq)]
pub struct PickRow {
    pub key: String,
    pub text: String,
}

impl Control {
    /// A Control with the kind's schema given by the Event input's record type.
    pub fn new(name: &str, kind: Kind, schema: Schema) -> Control {
        Control {
            name: name.to_owned(),
            label: name.to_owned(),
            note: None,
            unit: None,
            labels: Vec::new(),
            label_traps: Vec::new(),
            kind,
            schema,
            to: None,
            shows: None,
            input: true,
            auto: false,
            instances: None,
            first: None,
            latency: Latency::Frame,
            rows: Vec::new(),
        }
    }

    /// What a choice's option for `member` shows: the label function's text, else the member read as words.
    pub fn option_text(&self, member: &str) -> String {
        match self.labels.iter().find(|(m, _)| m == member) {
            Some((_, t)) => t.clone(),
            None => crate::controls_multi::readable(member),
        }
    }

    pub fn with_to(mut self, to: &str) -> Control {
        self.to = Some(to.to_owned());
        self
    }

    pub fn with_rows(mut self, rows: Vec<PickRow>) -> Control {
        self.rows = rows;
        self
    }

    pub fn with_first(mut self, f: Field) -> Control {
        self.first = Some(f);
        self
    }

    pub fn with_instances(mut self, instances: Vec<Instance>) -> Control {
        self.instances = Some(instances);
        self
    }

    /// The range of the record's `value` field.
    pub fn value_range(&self) -> Option<(f64, f64)> {
        self.schema.field("value").and_then(|f| f.ty.range())
    }

    /// The range a number Control's on-screen slider travels along a log curve (`.number(curve: .log)`), `None` for any
    /// other: a linear one, or a range a log cannot span (it needs a positive least and a greatest above it).
    pub fn log_range(&self) -> Option<(f64, f64)> {
        let Kind::Number { curve: Curve::Log, .. } = &self.kind else {
            return None;
        };
        let (lo, hi) = self.value_range()?;
        (lo.is_finite() && hi.is_finite() && lo > 0.0 && hi > lo).then_some((lo, hi))
    }

    /// A number Control's step as it plays: the declared one, and for an `int` value a whole number,
    /// 1 when none is declared or one is below 1 (`[control.kinds]`); `None` for no step on an `f64`.
    pub fn step(&self) -> Option<f64> {
        let Kind::Number { step, .. } = &self.kind else {
            return None;
        };
        match self.schema.field("value").map(|f| &f.ty) {
            Some(FieldTy::Int { .. }) => Some(step.map_or(1.0, |s| s.round().max(1.0))),
            _ => *step,
        }
    }

    /// What the Control shows before any record: its `first` (the host's), else its record's declared
    /// default for `value` when that is a literal (`[control.record]`), else the least of its range (0
    /// when there is none), false, the first option or the empty text.
    pub fn first_value(&self) -> Option<Field> {
        if let Some(f) = &self.first {
            if let Field::Auto(pick) = f {
                if let Some(p) = pick {
                    return Some((**p).clone());
                }
            } else {
                return Some(f.clone());
            }
        }
        let decl = self.schema.field("value")?;
        if let Some(f) = &decl.default {
            return Some(f.clone());
        }
        let ty = &decl.ty;
        Some(match ty {
            FieldTy::F64 { lo, hi } => Field::Num(zero_in(*lo, *hi)),
            FieldTy::Int { lo, hi } => Field::Int(zero_in(*lo, *hi) as i64),
            FieldTy::Bool => Field::Bool(false),
            FieldTy::Str => Field::Str(String::new()),
            FieldTy::Member(m) => Field::Member(m.first()?.clone()),
            FieldTy::Vec(n) => Field::Vec(vec![0.0; *n as usize]),
            FieldTy::Points { .. } => Field::Points(Vec::new()),
            FieldTy::Any => return None,
        })
    }

    /// What the Control shows, from what its target holds and what its `shows:` reads in the state (`[control.shows]`,
    /// `[control.auto]`): a Control with `to:` shows its target, and while an optional target is `none`, the state's
    /// value as the Program's pick; one with no `to:` shows the state's value.
    pub fn shown_of(&self, target: Option<Field>, state: Option<Field>) -> Option<Field> {
        match (self.to.is_some(), target, state) {
            (true, Some(Field::Auto(_)), Some(pick)) => Some(Field::Auto(Some(Box::new(pick)))),
            (true, target, _) => target,
            (false, _, state) => state,
        }
    }

    /// The value the form's field shows for `shown`, what the host gave: while an optional target is `none`, the
    /// Program's pick (`[control.auto]`), else the value itself; with neither, the Control's first value.
    pub fn field_shows(&self, shown: Option<&Field>) -> Option<Field> {
        match shown {
            Some(Field::Auto(Some(v))) => Some((**v).clone()),
            Some(Field::Auto(None)) | None => self.first_value(),
            Some(f) => Some(f.clone()),
        }
    }

    /// The instance a keyed Control's record names.
    pub fn instance(&self, key: &str) -> Option<&Instance> {
        self.instances.as_ref()?.iter().find(|i| i.key == key)
    }

    /// The target a record writes: the instance's when keyed, else the Control's.
    pub fn target_of<'a>(&'a self, record: &Record) -> Option<&'a str> {
        match (&self.instances, record.get("key")) {
            (Some(_), Some(Field::Str(k))) => self.instance(k)?.to.as_deref(),
            (Some(_), _) => None,
            (None, _) => self.to.as_deref(),
        }
    }
}

/// Why a record is refused: always N012, with the way to fix it.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
}

fn refuse(what: &str, why: String) -> Refusal {
    Refusal {
        code: N012,
        message: format!("a record for the Control {what}: {why}, so it is not logged and the run is unchanged"),
    }
}

/// How many characters (code points) a text has.
fn chars(s: &str) -> usize {
    s.chars().count()
}

impl Control {
    /// The record the `<field>=<value>` arguments build for this Control (`wb run`'s
    /// `control name=<c> <field>=<value> …`): each argument read as its field's type, a field left out taking
    /// the declaration's default, and the whole judged by [`judge`](Self::judge) as any record is. A default
    /// the declaration writes as a literal goes into the record; one it does not — an optional's `none`, a
    /// computed one — leaves the field out, and the run reads the record as a Program's own record
    /// construction reads it (`[rec.record]`): `none` for an optional, the default run for the rest.
    pub fn record_of_texts(&self, fields: &[(&str, &str)]) -> Result<Record, Refusal> {
        let what = self.name.clone();
        let mut out = Record::new();
        for (name, text) in fields {
            let Some(decl) = self.schema.field(name) else {
                return Err(refuse(
                    &what,
                    format!("it has a field `{name}` the Control's record lacks"),
                ));
            };
            out.set(name, field_from_text(&what, name, &decl.ty, text)?);
        }
        for decl in &self.schema.fields {
            if out.get(&decl.name).is_some() {
                continue;
            }
            match &decl.default {
                Some(f) => out.set(&decl.name, f.clone()),
                // A default that is no literal — an optional's `none`, a computed one — is the run's to
                // take: the field is left out, and the run's record reading fills it as a Program's own
                // record construction does. `judge` holds the same rule: a field left out may rely on
                // `has_default`.
                None if decl.has_default => {}
                None => {
                    return Err(refuse(
                        &what,
                        format!("its field `{}` is missing and has no default", decl.name),
                    ));
                }
            }
        }
        self.judge(&out)?;
        Ok(out)
    }

    /// Judges a record by the type of the Control's Event input and the range its declaration gives, with
    /// no build (`[control.refused]`): an unknown field, a missing one with no default, a wrong type, a
    /// number outside its range (never clamped), a member the enum lacks, a text past its `max`, a
    /// color channel outside 0 to 1, and for a keyed Control a key no instance has.
    pub fn judge(&self, record: &Record) -> Result<(), Refusal> {
        let mut what = self.name.clone();
        let mut range_over: Option<(Option<f64>, Option<f64>)> = None;
        if let Some(instances) = &self.instances {
            let key = match record.get("key") {
                Some(Field::Str(k)) => k,
                _ => {
                    return Err(refuse(
                        &what,
                        "its `key` is missing, and a keyed Control's record names an instance".into(),
                    ));
                }
            };
            let Some(inst) = instances.iter().find(|i| &i.key == key) else {
                let keys: Vec<&str> = instances.iter().map(|i| i.key.as_str()).collect();
                return Err(refuse(
                    &what,
                    format!("the Control has no instance '{key}': its keys are {}", keys.join(", ")),
                ));
            };
            what = format!("{what} [{key}]");
            range_over = Some((inst.min, inst.max));
        }
        for (name, field) in &record.0 {
            if self.instances.is_some() && name == "key" {
                continue;
            }
            let Some(decl) = self.schema.field(name) else {
                return Err(refuse(
                    &what,
                    format!("it has a field `{name}` the Control's record lacks"),
                ));
            };
            // `[control.auto]`: an optional target's record may hold `none`
            if matches!(field, Field::Auto(_)) {
                if name == "value" && self.auto {
                    continue;
                }
                return Err(refuse(
                    &what,
                    format!("its field `{name}` is `none`, which is not a {}", decl.ty.name()),
                ));
            }
            self.judge_field(
                &what,
                name,
                &decl.ty,
                field,
                if name == "value" { range_over } else { None },
            )?;
        }
        for decl in &self.schema.fields {
            if !decl.has_default && record.get(&decl.name).is_none() {
                return Err(refuse(
                    &what,
                    format!("its field `{}` is missing and has no default", decl.name),
                ));
            }
        }
        Ok(())
    }

    fn judge_field(
        &self,
        what: &str,
        name: &str,
        ty: &FieldTy,
        field: &Field,
        over: Option<(Option<f64>, Option<f64>)>,
    ) -> Result<(), Refusal> {
        let wrong = || {
            refuse(
                what,
                format!("its field `{name}` is {field:?}, which is not a {}", ty.name()),
            )
        };
        match (ty, field) {
            (FieldTy::F64 { lo, hi }, Field::Num(_) | Field::Int(_))
            | (FieldTy::Int { lo, hi }, Field::Int(_) | Field::Num(_)) => {
                let v = field.as_f64().unwrap_or(f64::NAN);
                if !v.is_finite() {
                    return Err(refuse(what, format!("its field `{name}` is not a finite number")));
                }
                if matches!(ty, FieldTy::Int { .. }) && v.fract() != 0.0 {
                    return Err(wrong());
                }
                let (lo, hi) = match over {
                    Some((a, b)) => (a.unwrap_or(*lo), b.unwrap_or(*hi)),
                    None => (*lo, *hi),
                };
                if v < lo {
                    return Err(refuse(
                        what,
                        format!(
                            "its {name} {v} is below the minimum {lo} the Control declares (min {lo}, max {hi}): lower the Control's min to at most {v}, or send a value from {lo} to {hi}"
                        ),
                    ));
                }
                if v > hi {
                    return Err(refuse(
                        what,
                        format!(
                            "its {name} {v} is above the maximum {hi} the Control declares (min {lo}, max {hi}): raise the Control's max to at least {v}, or send a value from {lo} to {hi}"
                        ),
                    ));
                }
                Ok(())
            }
            (FieldTy::Bool, Field::Bool(_)) => Ok(()),
            (FieldTy::Str, Field::Str(s)) => {
                let max = match &self.kind {
                    Kind::Text { max, .. } if name == "value" => *max,
                    _ => usize::MAX,
                };
                let n = chars(s);
                if n > max {
                    return Err(refuse(
                        what,
                        format!(
                            "its value has {n} characters (code points), more than the maximum of {max} the Control declares: raise the Control's max to at least {n}, or send at most {max} characters"
                        ),
                    ));
                }
                Ok(())
            }
            (FieldTy::Vec(n), Field::Vec(v)) => {
                if v.len() != *n as usize || v.iter().any(|c| !c.is_finite()) {
                    return Err(wrong());
                }
                if matches!(self.kind, Kind::Color) && v.iter().any(|c| !(0.0..=1.0).contains(c)) {
                    return Err(refuse(what, format!("its color {v:?} has a channel outside 0 to 1")));
                }
                Ok(())
            }
            (FieldTy::Points { max }, Field::Points(ps)) => {
                if max.is_some_and(|m| ps.len() as u64 > m) || ps.iter().flatten().any(|c| !c.is_finite()) {
                    return Err(refuse(
                        what,
                        format!(
                            "its field `{name}` holds more points than the Control's max, or one that is not finite"
                        ),
                    ));
                }
                Ok(())
            }
            (FieldTy::Member(members), Field::Member(m)) => {
                if members.contains(m) {
                    Ok(())
                } else {
                    Err(refuse(
                        what,
                        format!(
                            "its field `{name}` is `{m}`, which is none of the options: {}",
                            members.join(", ")
                        ),
                    ))
                }
            }
            (FieldTy::Any, _) => Ok(()),
            _ => Err(wrong()),
        }
    }
}

/// The field the command's text `t` is for a field of type `ty`, or the refusal that says why it is not.
fn field_from_text(what: &str, name: &str, ty: &FieldTy, t: &str) -> Result<Field, Refusal> {
    let wrong = || {
        refuse(
            what,
            format!("its field `{name}` is `{t}`, which is not a {}", ty.name()),
        )
    };
    match ty {
        FieldTy::F64 { .. } => text_parse(t)
            .filter(|n| n.is_finite())
            .map(Field::Num)
            .ok_or_else(wrong),
        FieldTy::Int { .. } => text_parse(t)
            .filter(|n| n.is_finite() && n.fract() == 0.0)
            .map(|n| Field::Int(n as i64))
            .ok_or_else(wrong),
        FieldTy::Bool => match t {
            "true" => Ok(Field::Bool(true)),
            "false" => Ok(Field::Bool(false)),
            _ => Err(wrong()),
        },
        FieldTy::Str => Ok(Field::Str(t.to_owned())),
        FieldTy::Member(members) => match t.strip_prefix('.') {
            Some(m) if members.iter().any(|x| x == m) => Ok(Field::Member(m.to_owned())),
            _ => Err(refuse(
                what,
                format!(
                    "its field `{name}` is `{t}`, which is not a case of the enum: write .<case> ({})",
                    members.join(", ")
                ),
            )),
        },
        FieldTy::Vec(n) => {
            let parts: Option<Vec<f64>> = t.split(',').map(|p| text_parse(p.trim())).collect();
            match parts {
                Some(v) if v.len() == usize::from(*n) && v.iter().all(|c| c.is_finite()) => Ok(Field::Vec(v)),
                _ => Err(refuse(
                    what,
                    format!(
                        "its field `{name}` is `{t}`, which is not a {} of {} numbers",
                        ty.name(),
                        n
                    ),
                )),
            }
        }
        FieldTy::Points { .. } => Err(refuse(
            what,
            format!("its field `{name}` is a list of points, which a command cannot write; a view sends it"),
        )),
        FieldTy::Any => Err(refuse(
            what,
            format!(
                "its field `{name}` is a type the kinds do not hold, which a command cannot write; a view sends it"
            ),
        )),
    }
}

fn text_parse(t: &str) -> Option<f64> {
    t.parse::<f64>().ok()
}

fn zero_in(lo: f64, hi: f64) -> f64 {
    if lo.is_finite() && 0.0 < lo {
        lo
    } else if hi.is_finite() && 0.0 > hi {
        hi
    } else {
        0.0
    }
}
