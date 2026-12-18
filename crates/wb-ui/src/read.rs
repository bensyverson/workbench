//! Reads a render's result, a bench-rt value of `packages/view`'s `Node`, into [`Node`]s. Names, not
//! positions: the case, field and member names come from the checked program, so a reordered field of
//! the package does not misread, and an attribute the table lacks is refused, never dropped.

use crate::node::{
    Accumulate, Attrs, Color, Element, Extent, Fit, Gesture, GestureKind, Image, Ink, Node, Surface, Transform, Value,
};
use crate::table::{AttrId, AttrTy, attr_id, tag};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, UiEntryKind};
use bench_rt::{Rec, Val};
use std::cell::RefCell;
use std::collections::HashMap;

/// Why a value is no node.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadError {
    /// Not a case of `Node`; the text is what it was.
    NotANode(String),
    NotAnExtent(String),
    /// The tree is deeper than `MAX_DEPTH`.
    TooDeep,
    /// A tag `Tag` has but the table lacks.
    UnknownTag(String),
    /// A field of `Attrs` the table lacks.
    UnknownAttr(String),
    /// An attribute's value is not of the type the table gives it.
    BadValue {
        attr: String,
        found: String,
    },
}

/// The deepest tree a view may return: the diff and the browser's own layout recurse as deep, so a deeper
/// tree is a finding, not a stack overflow.
pub const MAX_DEPTH: usize = 256;

/// What a record's fields are called, read once per declaration.
type Names = Vec<Option<AttrId>>;

/// Reads values of one checked program.
pub struct Reader<'a> {
    ck: &'a Checked,
    attr_fields: RefCell<HashMap<DeclRef, std::rc::Rc<Names>>>,
}

impl<'a> Reader<'a> {
    pub fn new(ck: &'a Checked) -> Reader<'a> {
        Reader {
            ck,
            attr_fields: RefCell::new(HashMap::new()),
        }
    }

    /// A view's result as a node.
    pub fn node(&self, v: &Val) -> Result<Node, ReadError> {
        self.node_at(v, 0)
    }

    fn node_at(&self, v: &Val, depth: usize) -> Result<Node, ReadError> {
        if depth > MAX_DEPTH {
            return Err(ReadError::TooDeep);
        }
        let Val::Case(rec) = v else {
            return Err(ReadError::NotANode(v.show()));
        };
        let (case, fields) = self.case(rec).ok_or_else(|| ReadError::NotANode(v.show()))?;
        match case {
            "text" => match field(&rec.fields, fields, "value") {
                Some(Val::Str(s)) => Ok(Node::Text((**s).clone())),
                _ => Err(ReadError::NotANode(v.show())),
            },
            "el" => {
                let (Some(Val::Enum(d, i)), Some(attrs), Some(Val::List(kids))) = (
                    field(&rec.fields, fields, "tag"),
                    field(&rec.fields, fields, "attrs"),
                    field(&rec.fields, fields, "kids"),
                ) else {
                    return Err(ReadError::NotANode(v.show()));
                };
                let tag_name = self.member(*d, *i).ok_or_else(|| ReadError::NotANode(v.show()))?;
                let tag = tag(&tag_name).ok_or(ReadError::UnknownTag(tag_name))?;
                Ok(Node::El(Element {
                    tag,
                    attrs: self.attrs(attrs)?,
                    kids: kids
                        .iter()
                        .map(|k| self.node_at(k, depth + 1))
                        .collect::<Result<_, _>>()?,
                }))
            }
            "surface" => match (
                field(&rec.fields, fields, "shader"),
                field(&rec.fields, fields, "attrs"),
            ) {
                (Some(shader @ Val::Func(_)), Some(attrs)) => Ok(Node::Surface(Surface {
                    shader: shader.clone(),
                    attrs: self.attrs(attrs)?,
                    accumulate: None,
                })),
                _ => Err(ReadError::NotANode(v.show())),
            },
            "accumulate" | "accumulateShown" => {
                let show = match (case, field(&rec.fields, fields, "show")) {
                    ("accumulate", _) => None,
                    (_, Some(show @ Val::Func(_))) => Some(show.clone()),
                    _ => return Err(ReadError::NotANode(v.show())),
                };
                match (
                    field(&rec.fields, fields, "shader"),
                    field(&rec.fields, fields, "attrs"),
                ) {
                    (Some(shader @ Val::Func(_)), Some(attrs)) => Ok(Node::Surface(Surface {
                        shader: shader.clone(),
                        attrs: self.attrs(attrs)?,
                        accumulate: Some(Accumulate { show }),
                    })),
                    _ => Err(ReadError::NotANode(v.show())),
                }
            }
            "image" => match (
                field(&rec.fields, fields, "width"),
                field(&rec.fields, fields, "height"),
                field(&rec.fields, fields, "rgba"),
            ) {
                (Some(Val::Int(width)), Some(Val::Int(height)), Some(Val::Bytes(rgba))) => Ok(Node::Image(Image {
                    width: *width,
                    height: *height,
                    rgba: rgba.clone(),
                })),
                _ => Err(ReadError::NotANode(v.show())),
            },
            _ => Err(ReadError::NotANode(v.show())),
        }
    }

    /// The extent of the frame `frame` of the language whose root builder is `root` (a `frame <F>(st, p) -> Extent`
    /// entry; another package's frame of the same name is another frame, `[frame.nominal]`): a frame declared
    /// `frame <F>: <dims> in <unit>` fits its view's box uniformly, any other stretches (`[land.units]`).
    pub fn extent_of(&self, v: &Val, root: DeclRef, frame: &str) -> Result<Extent, ReadError> {
        let mut e = self.extent(v)?;
        let unit = self
            .ck
            .uis
            .iter()
            .filter(|u| u.root == root)
            .flat_map(|u| &u.entries)
            .any(|en| en.kind == UiEntryKind::Frame && en.name == frame && en.unit.is_some());
        if unit {
            e.fit = Fit::Uniform;
        }
        Ok(e)
    }

    /// A frame's extent, stretched: the caller knows no frame.
    pub fn extent(&self, v: &Val) -> Result<Extent, ReadError> {
        let bad = || ReadError::NotAnExtent(v.show());
        let Val::Record(rec) = v else { return Err(bad()) };
        let Some(DeclInfo::Record { fields }) = self.ck.decl(rec.decl) else {
            return Err(bad());
        };
        let vec2 = |name: &str| match field(&rec.fields, fields, name) {
            Some(Val::Vec(_, c) | Val::VecF(_, c)) => Some([c[0], c[1]]),
            _ => None,
        };
        let y_up = match field(&rec.fields, fields, "y") {
            Some(Val::Enum(d, i)) => self.member(*d, *i).as_deref() == Some("up"),
            _ => false,
        };
        Ok(Extent {
            min: vec2("min").ok_or_else(bad)?,
            max: vec2("max").ok_or_else(bad)?,
            y_up,
            fit: Default::default(),
        })
    }

    fn case<'c>(&'c self, rec: &Rec) -> Option<(&'c str, &'c [FieldSig])> {
        match self.ck.decl(rec.decl)? {
            DeclInfo::Union { cases } => {
                let c = cases.get(rec.index as usize)?;
                Some((c.name.as_str(), c.fields.as_slice()))
            }
            _ => None,
        }
    }

    fn member(&self, d: DeclRef, i: u32) -> Option<String> {
        match self.ck.decl(d)? {
            DeclInfo::Enum { members } => members.get(i as usize).cloned(),
            _ => None,
        }
    }

    fn attrs(&self, v: &Val) -> Result<Attrs, ReadError> {
        let Val::Record(rec) = v else {
            return Err(ReadError::NotANode(v.show()));
        };
        let names = self.names_of(rec.decl)?;
        let mut out = Attrs::new();
        for (slot, val) in rec.fields.iter().enumerate() {
            if matches!(val, Val::None) {
                continue;
            }
            let id = names
                .get(slot)
                .copied()
                .flatten()
                .ok_or_else(|| ReadError::UnknownAttr(slot.to_string()))?;
            out.set(id, self.value(id, val)?);
        }
        Ok(out)
    }

    /// The table's attribute of each field of the `Attrs` record `d`, refusing a field the table lacks.
    fn names_of(&self, d: DeclRef) -> Result<std::rc::Rc<Names>, ReadError> {
        if let Some(n) = self.attr_fields.borrow().get(&d) {
            return Ok(n.clone());
        }
        let Some(DeclInfo::Record { fields }) = self.ck.decl(d) else {
            return Err(ReadError::NotANode("attributes".into()));
        };
        let names: Names = fields
            .iter()
            .map(|f| {
                attr_id(&f.name)
                    .ok_or_else(|| ReadError::UnknownAttr(f.name.clone()))
                    .map(Some)
            })
            .collect::<Result<_, _>>()?;
        let names = std::rc::Rc::new(names);
        self.attr_fields.borrow_mut().insert(d, names.clone());
        Ok(names)
    }

    fn value(&self, id: AttrId, v: &Val) -> Result<Value, ReadError> {
        let info = id.info();
        let bad = || ReadError::BadValue {
            attr: info.name.to_owned(),
            found: v.show(),
        };
        Ok(match (info.ty, v) {
            (AttrTy::Num | AttrTy::Unit, Val::F64(x)) => Value::Num(*x),
            (AttrTy::Num | AttrTy::Unit, Val::Int(x)) => Value::Num(*x as f64),
            (AttrTy::Int, Val::Int(x)) => Value::Int(*x),
            (AttrTy::Bool, Val::Bool(b)) => Value::Bool(*b),
            (AttrTy::Str, Val::Str(s)) => Value::Str((**s).clone()),
            (AttrTy::Vec2, Val::Vec(_, c) | Val::VecF(_, c)) => Value::Vec2([c[0], c[1]]),
            (AttrTy::Points, Val::List(items)) => Value::Points(
                items
                    .iter()
                    .map(|p| match p {
                        Val::Vec(_, c) | Val::VecF(_, c) => Ok([c[0], c[1]]),
                        _ => Err(bad()),
                    })
                    .collect::<Result<_, _>>()?,
            ),
            (AttrTy::Nums, Val::List(items)) => Value::Nums(
                items
                    .iter()
                    .map(|n| match n {
                        Val::F64(x) => Ok(*x),
                        Val::Int(x) => Ok(*x as f64),
                        _ => Err(bad()),
                    })
                    .collect::<Result<_, _>>()?,
            ),
            (AttrTy::Color, Val::Case(rec)) => Value::Color(self.color(rec).ok_or_else(bad)?),
            (
                AttrTy::Cap
                | AttrTy::Join
                | AttrTy::Anchor
                | AttrTy::Baseline
                | AttrTy::Weight
                | AttrTy::Face
                | AttrTy::InputKind,
                Val::Enum(d, i),
            ) => Value::Member(self.member(*d, *i).ok_or_else(bad)?),
            (AttrTy::Transforms, Val::List(items)) => Value::Transforms(
                items
                    .iter()
                    .map(|t| match t {
                        Val::Case(rec) => self.transform(rec).ok_or_else(bad),
                        _ => Err(bad()),
                    })
                    .collect::<Result<_, _>>()?,
            ),
            (AttrTy::Gesture, Val::Case(rec)) => {
                let (case, fields) = self.case(rec).ok_or_else(bad)?;
                // a `hold` is the generated form's held gesture with the place the view named (`ROLE_PLACE`): one reading plays both
                if case == "hold" {
                    let (Some(Val::Str(control)), Some(Val::Int(index))) = (
                        field(&rec.fields, fields, "control"),
                        field(&rec.fields, fields, "index"),
                    ) else {
                        return Err(bad());
                    };
                    let role = format!("{}{index}", crate::controls_hold::ROLE_PLACE);
                    return Ok(crate::controls_view::gesture(
                        GestureKind::Hold,
                        control,
                        &role,
                        None,
                        "",
                    ));
                }
                Value::Gesture(Gesture {
                    kind: GestureKind::from_case(case),
                    val: v.clone(),
                })
            }
            (AttrTy::Drag | AttrTy::Over | AttrTy::Drop, _) => Value::Opaque(v.clone()),
            _ => return Err(bad()),
        })
    }

    fn color(&self, rec: &Rec) -> Option<Color> {
        let (case, fields) = self.case(rec)?;
        let num = |name: &str| match field(&rec.fields, fields, name)? {
            Val::F64(x) => Some(*x),
            Val::Int(x) => Some(*x as f64),
            _ => None,
        };
        Some(match case {
            "rgb" => Color::Rgb {
                r: num("r")?,
                g: num("g")?,
                b: num("b")?,
                a: num("a").unwrap_or(1.0),
            },
            "ink" => match field(&rec.fields, fields, "of")? {
                Val::Enum(d, i) => Color::Ink(Ink::from_member(&self.member(*d, *i)?)?),
                _ => return None,
            },
            "noPaint" => Color::NoPaint,
            "current" => Color::Current,
            _ => return None,
        })
    }

    fn transform(&self, rec: &Rec) -> Option<Transform> {
        let (case, fields) = self.case(rec)?;
        let num = |name: &str| match field(&rec.fields, fields, name)? {
            Val::F64(x) => Some(*x),
            _ => None,
        };
        Some(match case {
            "translate" => Transform::Translate(num("x")?, num("y")?),
            "rotate" => Transform::Rotate(num("degrees")?),
            "scale" => Transform::Scale(num("x")?, num("y")?),
            _ => return None,
        })
    }
}

/// The value of the field called `name`, by the declaration's field list.
fn field<'v>(values: &'v [Val], sigs: &[FieldSig], name: &str) -> Option<&'v Val> {
    values.get(sigs.iter().position(|f| f.name == name)?)
}
