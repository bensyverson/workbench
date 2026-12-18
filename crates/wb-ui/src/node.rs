//! A view's nodes as Rust data: what `packages/view`'s `Node` holds once read from a run's value.
//! Attributes are typed where the core reads them (`[attr.typed]`); a gesture keeps the value the run
//! made, for the leaves that play it.

use crate::table::{AttrId, TagId, attr_id, tag};
use bench_rt::Val;

/// One of the kit's named inks (`[attr.color]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Paper,
    Ink,
    Dim,
    Hair,
    Shade,
    Accent,
    Good,
    Warn,
    Bad,
}

impl Ink {
    /// The ink a member of `Ink` names.
    pub fn from_member(name: &str) -> Option<Ink> {
        Some(match name {
            "paper" => Ink::Paper,
            "ink" => Ink::Ink,
            "dim" => Ink::Dim,
            "hair" => Ink::Hair,
            "shade" => Ink::Shade,
            "accent" => Ink::Accent,
            "good" => Ink::Good,
            "warn" => Ink::Warn,
            "bad" => Ink::Bad,
            _ => return None,
        })
    }

    /// The ink on a view's paper, which is light in both of the host's themes (`[paper.light]`): the retired JS panel module's light palette.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Ink::Paper => [255, 255, 255],
            Ink::Ink => [24, 24, 24],
            Ink::Dim => [118, 118, 118],
            Ink::Hair => [200, 200, 200],
            Ink::Shade => [236, 236, 236],
            Ink::Accent => [0, 92, 197],
            Ink::Good => [24, 122, 48],
            Ink::Warn => [168, 100, 0],
            Ink::Bad => [150, 28, 28],
        }
    }
}

/// A `Color` of `packages/view`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    /// Each channel from 0 to 1.
    Rgb {
        r: f64,
        g: f64,
        b: f64,
        a: f64,
    },
    Ink(Ink),
    /// SVG's `none`: nothing is painted and the shape takes no pointer.
    NoPaint,
    /// The element's text color.
    Current,
}

/// One step of an element's `transform`, in the order written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transform {
    Translate(f64, f64),
    /// Degrees.
    Rotate(f64),
    Scale(f64, f64),
}

impl Transform {
    /// Whether a headless pointer can be aimed through the step: a rectangle stays one under a translate, a scale and a
    /// quarter turn, and does not under another turn (wb-core's hit test refuses the same).
    pub fn keeps_rectangles(&self) -> bool {
        !matches!(self, Transform::Rotate(d) if d.rem_euclid(90.0) != 0.0)
    }
}

/// What an element's one `on:` gesture is, by the case of `Gesture` (`[gesture.one]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureKind {
    Grip,
    Send,
    Set,
    Bind,
    Play,
    /// A press that sends a trigger or button down and, at the release, up (`[gesture.hold]`): the `hold` case of
    /// `Gesture`, and what the generated controls view makes for its buttons and triggers. Its value is the kit's own
    /// tuple (`controls_view::gesture`), whichever made it.
    Hold,
    /// A click that opens the picker of a `.file` Control (`[host.gestures]`). The page opens it, from the attributes
    /// [`crate::file_gestures`] writes, so the core hears nothing of the click.
    Pick,
    /// A case of `Gesture` this crate does not know: it is kept and plays nothing.
    Other,
}

impl GestureKind {
    pub fn from_case(name: &str) -> GestureKind {
        match name {
            "grip" => GestureKind::Grip,
            "send" => GestureKind::Send,
            "set" => GestureKind::Set,
            "bind" => GestureKind::Bind,
            "play" => GestureKind::Play,
            "hold" => GestureKind::Hold,
            "pick" => GestureKind::Pick,
            _ => GestureKind::Other,
        }
    }
}

/// An `on:` gesture: its kind, and the value the run made, as the leaves that play gestures read it.
#[derive(Clone, Debug)]
pub struct Gesture {
    pub kind: GestureKind,
    pub val: Val,
}

/// An attribute's value, by the table's type.
#[derive(Clone, Debug)]
pub enum Value {
    Num(f64),
    Int(i64),
    Bool(bool),
    Str(String),
    Vec2([f64; 2]),
    Points(Vec<[f64; 2]>),
    Nums(Vec<f64>),
    Color(Color),
    /// A member of an enum (`Cap`, `Anchor`, `Face`, `InputKind`, …), by name.
    Member(String),
    Transforms(Vec<Transform>),
    Gesture(Gesture),
    /// A `drag:` or `over:` value, kept as the run made it (leaf `drag`).
    Opaque(Val),
}

impl PartialEq for Value {
    /// Gestures and opaque values compare by bench-rt's `==` (IEEE), the rest by their data.
    fn eq(&self, other: &Value) -> bool {
        use Value::{Bool, Color, Gesture, Int, Member, Num, Nums, Opaque, Points, Str, Transforms, Vec2};
        match (self, other) {
            (Num(a), Num(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Bool(a), Bool(b)) => a == b,
            (Str(a), Str(b)) | (Member(a), Member(b)) => a == b,
            (Vec2(a), Vec2(b)) => a == b,
            (Points(a), Points(b)) => a == b,
            (Nums(a), Nums(b)) => a == b,
            (Color(a), Color(b)) => a == b,
            (Transforms(a), Transforms(b)) => a == b,
            (Gesture(a), Gesture(b)) => a.kind == b.kind && bench_rt::val_eq(&a.val, &b.val),
            (Opaque(a), Opaque(b)) => bench_rt::val_eq(a, b),
            _ => false,
        }
    }
}

/// The attributes an element sets, in the table's order; one left out is absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attrs(Vec<(AttrId, Value)>);

impl Attrs {
    pub fn new() -> Attrs {
        Attrs::default()
    }

    /// Sets `id`, keeping the table's order. Setting it again replaces the value.
    pub fn set(&mut self, id: AttrId, value: Value) {
        match self.0.binary_search_by_key(&id, |(i, _)| *i) {
            Ok(at) => self.0[at].1 = value,
            Err(at) => self.0.insert(at, (id, value)),
        }
    }

    /// The value of the attribute named `name`, if set.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.get_id(attr_id(name)?)
    }

    pub fn get_id(&self, id: AttrId) -> Option<&Value> {
        self.0
            .binary_search_by_key(&id, |(i, _)| *i)
            .ok()
            .map(|at| &self.0[at].1)
    }

    pub fn remove(&mut self, id: AttrId) -> Option<Value> {
        let at = self.0.binary_search_by_key(&id, |(i, _)| *i).ok()?;
        Some(self.0.remove(at).1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (AttrId, &Value)> {
        self.0.iter().map(|(i, v)| (*i, v))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// An element: a tag, its attributes and its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub tag: TagId,
    pub attrs: Attrs,
    pub kids: Vec<Node>,
}

/// A GPU surface (`[gpu.surface]`): a `gpu` function the page computes a rectangle of pixels from, and the
/// attributes that place it. `shader` is the function value as the run made it (`Val::Func`: the lambda and what
/// it captured), which `surface::Surfaces` turns into a program and its uniform words.
#[derive(Clone, Debug)]
pub struct Surface {
    pub shader: Val,
    pub attrs: Attrs,
    /// `Some` for an accumulating surface (`accumulate`, `[gpu.accumulate]`): its shader takes the pass index too.
    pub accumulate: Option<Accumulate>,
}

/// What an accumulating surface adds to a surface: the display function run on the mean, if it has one.
#[derive(Clone, Debug)]
pub struct Accumulate {
    pub show: Option<Val>,
}

impl PartialEq for Surface {
    /// The attributes by their data; the shader by bench-rt's `==`, which says two functions are never equal (not even a
    /// function and itself), so a surface equals no surface.
    fn eq(&self, other: &Surface) -> bool {
        bench_rt::val_eq(&self.shader, &other.shader)
            && self.attrs == other.attrs
            && match (&self.accumulate, &other.accumulate) {
                (None, None) => true,
                (Some(a), Some(b)) => match (&a.show, &b.show) {
                    (None, None) => true,
                    (Some(x), Some(y)) => bench_rt::val_eq(x, y),
                    _ => false,
                },
                _ => false,
            }
    }
}

/// An image (`[image.node]`): `width` by `height` pixels of row-major RGBA the run made. The size is as the run wrote it,
/// so a node can hold one that is wrong; `image::judge` says which.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: i64,
    pub height: i64,
    /// The run's own bytes, shared: reading a render copies none.
    pub rgba: std::rc::Rc<Vec<u8>>,
}

/// What a view returns (`[node.surface]`): an element, text, which is data and never markup, a GPU surface or an image.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    El(Element),
    Surface(Surface),
    Image(Image),
}

impl Node {
    /// An element made by hand (the tests' and the generated views' way): `attrs` by name, each of a
    /// type its attribute takes. Panics on a tag or attribute the table lacks.
    pub fn el(tag_name: &str, attrs: Vec<(&str, Value)>, kids: Vec<Node>) -> Node {
        let tag = tag(tag_name).unwrap_or_else(|| panic!("no tag {tag_name}"));
        let mut a = Attrs::new();
        for (name, v) in attrs {
            a.set(attr_id(name).unwrap_or_else(|| panic!("no attribute {name}")), v);
        }
        Node::El(Element { tag, attrs: a, kids })
    }

    pub fn text(s: &str) -> Node {
        Node::Text(s.to_owned())
    }
}

/// How a frame's extent fills the view's box (`[land.units]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Each axis stretched to the box's: the frame's axes differ in dimension (time against voltage).
    #[default]
    Stretch,
    /// One scale for both axes, the drawing centered, the spare space empty: the axes are the same dimension (mm and mm).
    Uniform,
}

/// A frame's extent (`[land.extent]`): its least and greatest point in the frame's units, which way y runs, and how it fills the box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub min: [f64; 2],
    pub max: [f64; 2],
    /// `y: .up` (`[land.y]`): `min` is then the bottom left.
    pub y_up: bool,
    pub fit: Fit,
}

impl Extent {
    /// Whether the extent is a 2-D box with positive, finite size on both axes (`max` above `min`), as a frame can be fitted to.
    pub fn is_box(&self) -> bool {
        (0..2).all(|i| self.max[i] > self.min[i] && (self.max[i] - self.min[i]).is_finite())
    }
}
