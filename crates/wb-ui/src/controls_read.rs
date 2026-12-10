//! Reads what the run made into typed Controls: a declared kind's `.<kind>(…)` value (a case of the
//! kit's `ControlKind`), and the record a gesture carries. Names come from the checked program, never
//! positions. A payload that is no well-typed record is refused (N012), never trusted: a view can
//! build a `Gesture.send` whose record is any text.

use crate::controls::{
    ChoiceLook, Control, Curve, Field, FieldDecl, FieldTy, Kind, Midi, N012, NumberLook, PointsLook, Record, Refusal,
    Schema,
};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig};
use bench_eval::ControlDecl;
use bench_rt::{Rec, Val};

/// A `Key` member as `KeyboardEvent.code` spells it: `keyA` is `KeyA`, `arrowUp` is `ArrowUp`.
pub fn key_code(member: &str) -> String {
    let mut c = member.chars();
    match c.next() {
        Some(f) => f.to_ascii_uppercase().to_string() + c.as_str(),
        None => String::new(),
    }
}

fn field<'v>(values: &'v [Val], sigs: &[FieldSig], name: &str) -> Option<&'v Val> {
    values.get(sigs.iter().position(|f| f.name == name)?)
}

fn member(ck: &Checked, d: DeclRef, i: u32) -> Option<String> {
    match ck.decl(d)? {
        DeclInfo::Enum { members } => members.get(i as usize).cloned(),
        _ => None,
    }
}

fn num(v: Option<&Val>) -> Option<f64> {
    match v? {
        Val::F64(x) => Some(*x),
        Val::Int(i) => Some(*i as f64),
        _ => None,
    }
}

fn keys(ck: &Checked, v: Option<&Val>) -> Vec<String> {
    match v {
        Some(Val::List(items)) => items
            .iter()
            .filter_map(|k| match k {
                Val::Enum(d, i) => member(ck, *d, *i).map(|m| key_code(&m)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The record a `Nudge`, `Cycle`, `Midi` or `Notes` value is, with its fields by name.
fn record_of<'v>(ck: &'v Checked, v: Option<&'v Val>) -> Option<(&'v Rec, &'v [FieldSig])> {
    let Val::Record(r) = v? else { return None };
    match ck.decl(r.decl)? {
        DeclInfo::Record { fields } => Some((r, fields.as_slice())),
        _ => None,
    }
}

impl Kind {
    /// The kind from the value of a `control <input> = .<kind>(…)` entry; `buttons` takes its
    /// names from the record type's fields (`names`).
    pub fn read(ck: &Checked, v: &Val, names: &[String]) -> Option<Kind> {
        let Val::Case(rec) = v else { return None };
        let DeclInfo::Union { cases } = ck.decl(rec.decl)? else {
            return None;
        };
        let case = cases.get(rec.index as usize)?;
        let get = |n: &str| field(&rec.fields, &case.fields, n);
        let enum_name = |n: &str| match get(n) {
            Some(Val::Enum(d, i)) => member(ck, *d, *i),
            _ => None,
        };
        Some(match case.name.as_str() {
            "buttons" => Kind::Buttons {
                buttons: names.to_vec(),
                keys: match get("keys") {
                    Some(Val::List(items)) => items.iter().map(|l| keys(ck, Some(l))).collect(),
                    _ => Vec::new(),
                },
                gamepad: match get("gamepad") {
                    Some(Val::List(items)) => items
                        .iter()
                        .filter_map(|i| match i {
                            Val::Int(i) => Some(*i),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                },
            },
            "toggle" => Kind::Toggle {
                keys: keys(ck, get("keys")),
            },
            "number" => {
                let (down, up) = match record_of(ck, get("keys")) {
                    Some((r, f)) => (
                        keys(ck, field(&r.fields, f, "down")),
                        keys(ck, field(&r.fields, f, "up")),
                    ),
                    None => (Vec::new(), Vec::new()),
                };
                let midi = record_of(ck, get("midi")).and_then(|(r, f)| {
                    Some(Midi {
                        cc: num(field(&r.fields, f, "cc"))? as u8,
                        channel: num(field(&r.fields, f, "channel")).map(|c| c as u8),
                    })
                });
                Kind::Number {
                    step: num(get("step")),
                    curve: if enum_name("curve").as_deref() == Some("log") {
                        Curve::Log
                    } else {
                        Curve::Linear
                    },
                    look: match enum_name("look").as_deref() {
                        Some("knob") => NumberLook::Knob,
                        Some("field") => NumberLook::Field,
                        _ => NumberLook::Slider,
                    },
                    down,
                    up,
                    axis: num(get("axis")).map(|a| a as i64),
                    midi,
                }
            }
            "vector" => Kind::Vector,
            "color" => Kind::Color,
            "choice" => {
                let (prev, next) = match record_of(ck, get("keys")) {
                    Some((r, f)) => (
                        keys(ck, field(&r.fields, f, "prev")),
                        keys(ck, field(&r.fields, f, "next")),
                    ),
                    None => (Vec::new(), Vec::new()),
                };
                Kind::Choice {
                    look: match enum_name("look").as_deref() {
                        Some("tabs") => ChoiceLook::Tabs,
                        Some("radio") => ChoiceLook::Radio,
                        Some("menu") => ChoiceLook::Menu,
                        _ => ChoiceLook::Auto,
                    },
                    prev,
                    next,
                }
            }
            "text" => Kind::Text {
                max: num(get("max")).map_or(crate::controls::TEXT_MAX, |m| m as usize),
                lines: num(get("lines")).map_or(1, |m| m as usize),
            },
            "pick" => Kind::Pick,
            "points" => Kind::Points {
                look: if enum_name("look").as_deref() == Some("list") {
                    PointsLook::List
                } else {
                    PointsLook::Curve
                },
            },
            "triggers" => Kind::Triggers {
                count: num(get("count"))? as usize,
                first: num(get("first")).unwrap_or(0.0) as i64,
                keys: keys(ck, get("keys")),
                midi: record_of(ck, get("midi")).map(|(r, f)| num(field(&r.fields, f, "channel")).map(|c| c as u8)),
            },
            "record" => Kind::Record,
            "file" => Kind::File {
                accept: match get("accept") {
                    Some(Val::List(xs)) => xs
                        .iter()
                        .filter_map(|x| match x {
                            Val::Str(s) => Some(s.to_string()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                },
                multiple: matches!(get("multiple"), Some(Val::Bool(true))),
            },
            _ => return None,
        })
    }
}

impl Control {
    /// A Control from a built package's declaration: its evaluated `.<kind>(…)`, the type of the Event
    /// input it plays (or, with a `to:`, the target's type: its record is `{ value }` and it writes
    /// the target's address, `[control.to]`) and the first line of its doc comment.
    pub fn read(ck: &Checked, d: &ControlDecl) -> Option<Control> {
        // `[control.auto]`: an optional target takes `none`, so its record may leave `value` out
        let auto = d
            .target
            .as_ref()
            .is_some_and(|t| ck.types.optional_inner(t.ty).is_some());
        let schema = match &d.target {
            Some(t) => Schema {
                fields: vec![FieldDecl {
                    name: "value".to_owned(),
                    ty: crate::controls::field_ty(ck, t.ty),
                    has_default: auto,
                    default: None,
                }],
            },
            None => Schema::of(ck, d.record)?,
        };
        let names: Vec<String> = schema.fields.iter().map(|f| f.name.clone()).collect();
        let kind = Kind::read(ck, &d.kind, &names)?;
        let mut c = Control::new(&d.item.entry.name, kind, schema);
        // a Control with no doc is titled by its name read as words
        c.label = if d.item.label == d.item.entry.name {
            crate::controls_multi::readable(&d.item.entry.name)
        } else {
            d.item.label.clone()
        };
        c.note = d.item.note.clone();
        if let Val::Case(rec) = &d.kind
            && let Some(DeclInfo::Union { cases }) = ck.decl(rec.decl)
            && let Some(case) = cases.get(rec.index as usize)
            && let Some(Val::Str(u)) = field(&rec.fields, &case.fields, "unit")
        {
            c.unit = Some((**u).clone());
        }
        c.labels = d.labels.clone();
        c.label_traps = d.label_traps.clone();
        c.shows = d.shows.clone();
        if let Some(t) = &d.target {
            c.to = Some(t.address.clone());
            c.input = false;
            c.auto = auto;
        }
        Some(c)
    }
}

fn unreadable(why: String) -> Refusal {
    Refusal {
        code: N012,
        message: format!(
            "a record sent by a view is no well-typed record ({why}), so it is not logged and the run is unchanged"
        ),
    }
}

impl Record {
    /// A record from the value a gesture carries, by the Control's schema. A payload that is no record
    /// (a view can write any text there), or a field of the wrong shape, is refused with N012.
    pub fn read(ck: &Checked, v: &Val, schema: &Schema) -> Result<Record, Refusal> {
        let Val::Record(rec) = v else {
            return Err(unreadable(format!("it is {}", v.show())));
        };
        let Some(DeclInfo::Record { fields }) = ck.decl(rec.decl) else {
            return Err(unreadable("it is no record".into()));
        };
        let mut out = Record::new();
        for (sig, val) in fields.iter().zip(rec.fields.iter()) {
            if matches!(val, Val::None) {
                continue;
            }
            let f =
                field_of(ck, val).ok_or_else(|| unreadable(format!("its field `{}` is {}", sig.name, val.show())))?;
            out.set(&sig.name, f);
        }
        let _ = schema;
        Ok(out)
    }
}

/// What the state `state` holds at the fields `path` (a Control's `shows:`), as a Control's field shows it; `None` when
/// the path leaves the state or ends at a kind of value no field is.
pub fn state_field(ck: &Checked, state: &Val, path: &[String]) -> Option<Field> {
    let mut at = state;
    for name in path {
        let Val::Record(r) = at else { return None };
        let DeclInfo::Record { fields } = ck.decl(r.decl)? else {
            return None;
        };
        at = r.fields.get(fields.iter().position(|f| f.name == *name)?)?;
    }
    field_of(ck, at)
}

/// The field a Bench value is, for a record: `None` for one a record's fields do not hold.
pub fn field_of(ck: &Checked, v: &Val) -> Option<Field> {
    Some(match v {
        Val::F64(x) => Field::Num(*x),
        Val::Int(i) => Field::Int(*i),
        Val::Bool(b) => Field::Bool(*b),
        Val::Str(s) => Field::Str((**s).clone()),
        Val::Enum(d, i) => Field::Member(member(ck, *d, *i)?),
        Val::Vec(n, c) | Val::VecF(n, c) => Field::Vec(c[..*n as usize].to_vec()),
        // an optional's `none` (`[control.auto]`)
        Val::None => Field::Auto(None),
        Val::List(items) => Field::Points(
            items
                .iter()
                .map(|p| match p {
                    Val::Vec(_, c) | Val::VecF(_, c) => Some([c[0], c[1]]),
                    _ => None,
                })
                .collect::<Option<_>>()?,
        ),
        _ => return None,
    })
}

/// The value of a record field's default when the declaration writes it as a literal, read from the
/// checked file's syntax (the checker keeps the default's expression, not its value): a number (an
/// `int` field takes only a whole one), a bool, a text with no `{}` in it, a member `.<name>`, or a
/// `vec2` or `vec3` of numbers. A computed default (a constant, a call) is `None`, and so is one the
/// field's type could not hold.
pub(crate) fn literal_default(ck: &Checked, d: DeclRef, e: bench_syntax::ast::ExprId, ty: &FieldTy) -> Option<Field> {
    use bench_syntax::ast::{ExprKind, StringPart};
    let ast = &ck.file(d.file).parsed.ast;
    let number = |e: bench_syntax::ast::ExprId| match &ast[e].kind {
        ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
        _ => None,
    };
    match (&ast[e].kind, ty) {
        (ExprKind::Paren(inner), _) => literal_default(ck, d, *inner, ty),
        (ExprKind::Int { value, .. } | ExprKind::Float { value, .. }, FieldTy::F64 { .. }) => Some(Field::Num(*value)),
        (ExprKind::Int { value, .. }, FieldTy::Int { .. }) => Some(Field::Int(*value as i64)),
        (ExprKind::Bool(b), FieldTy::Bool) => Some(Field::Bool(*b)),
        (ExprKind::String(parts), FieldTy::Str) => parts
            .iter()
            .map(|p| match p {
                StringPart::Text { value, .. } => Some(value.as_str()),
                _ => None,
            })
            .collect::<Option<String>>()
            .map(Field::Str),
        (ExprKind::Dot { name, args: None }, FieldTy::Member(members)) => {
            members.contains(name).then(|| Field::Member(name.clone()))
        }
        (ExprKind::Call { callee, args }, FieldTy::Vec(n)) => {
            let ExprKind::Ident(f) = &ast[*callee].kind else {
                return None;
            };
            if *f != format!("vec{n}") || args.len() != usize::from(*n) {
                return None;
            }
            args.iter()
                .map(|a| number(a.value))
                .collect::<Option<Vec<f64>>>()
                .map(Field::Vec)
        }
        _ => None,
    }
}
