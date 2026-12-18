//! Typed nodes lowered to what the browser reads (`[attr.table]`'s DOM names): attributes as strings,
//! the CSS ones gathered into one `style`, colors and enums spelled as CSS and SVG spell them, and the
//! event kinds each node's gestures ask the page to forward.

use crate::dom::{Accumulating, Canvas, DomNode, Gestures};
use crate::node::{Color, Element, GestureKind, Node, Surface, Transform, Value};
use crate::table::{AttrTy, Dom, Ns};
use bench_rt::fmt::js_f64;
use wb_abi::schema::{event, gesture_mark, hold_mark};

/// The kit's three font stacks (`face`).
pub const FACE_SANS: &str = "system-ui, -apple-system, \"Segoe UI\", sans-serif";
pub const FACE_SERIF: &str = "Georgia, \"Times New Roman\", serif";
pub const FACE_MONO: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";

/// What the page shows in a native control now, from an element (`Options::value_of`).
pub type ValueOf<'a> = &'a dyn Fn(&Element) -> Option<String>;

/// The range a native input takes where its element names none: a bound input's target's ends (`[gesture.range]`),
/// a played input's Control's record (`[control.record]`), and `step` 1 for an `int` target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputRange {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
}

/// What a bound input's range is, from its element (`Options::range_of`).
pub type RangeOf<'a> = &'a dyn Fn(&Element) -> Option<InputRange>;

/// One option of a native `select` the kit fills (`[gesture.options]`): a select bound to an enum target or played by
/// a choice Control, which a view writes with no children; a select a view lists itself holds its own `option`s.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionSpec {
    pub value: String,
    pub text: String,
    pub selected: bool,
}

/// The options of a `select` element with no children of its own (`Options::options_of`).
pub type OptionsOf<'a> = &'a dyn Fn(&Element) -> Option<Vec<OptionSpec>>;

/// What a caller adds to lowering.
#[derive(Default)]
pub struct Options<'a> {
    /// The options a `select` lists, one `option` element each: the leaf that knows the target's type
    /// supplies them.
    pub options_of: Option<OptionsOf<'a>>,
    /// The value a native control shows now, which the view does not write (`[gesture.bind]`): the
    /// leaf that knows a target's value supplies it, and it becomes the `value` property.
    pub value_of: Option<ValueOf<'a>>,
    /// The `min`, `max` and `step` a bound input takes from its target where the element writes none (`[gesture.range]`).
    pub range_of: Option<RangeOf<'a>>,
    /// The Controls whose pickers and drops the elements that name them carry (`file_gestures`).
    pub files: Option<&'a [crate::controls::Control]>,
}

/// Lowers nodes, numbering the elements it makes in document order from 1 (`DomNode::src`).
pub struct Lowering<'a> {
    next_src: u32,
    opts: &'a Options<'a>,
    /// Lowering the children of an SVG element (not of a `foreignObject`): a surface there is a `foreignObject`.
    in_svg: bool,
}

/// A surface's canvas, and the rectangle it was given (`x`, `y`, `width`, `height`, in the units of the place it is in).
pub struct Placed {
    pub canvas: DomNode,
    pub rect: Option<[f64; 4]>,
}

/// A tree lowered as it is, with no frame: the page's HTML or SVG as written.
pub fn lower(n: &Node, opts: &Options) -> DomNode {
    Lowering::new(opts).node(n)
}

impl<'a> Lowering<'a> {
    pub fn new(opts: &'a Options<'a>) -> Lowering<'a> {
        Lowering {
            next_src: 0,
            opts,
            in_svg: false,
        }
    }

    pub fn node(&mut self, n: &Node) -> DomNode {
        match n {
            Node::Text(t) => DomNode::text(t),
            Node::Surface(s) => self.unframed_surface(s),
            Node::Image(i) => self.image(i),
            Node::El(e) => {
                let mut d = self.shell(e);
                let outer = self.in_svg;
                self.in_svg = e.tag.info().ns == Ns::Svg && e.tag.name() != "foreignObject";
                d.kids = e.kids.iter().map(|k| self.node(k)).collect();
                self.in_svg = outer;
                if e.kids.is_empty()
                    && let Some(options) = self.opts.options_of.and_then(|f| f(e))
                {
                    d.kids = options.into_iter().map(option_node).collect();
                } else if e.tag.name() == "select" {
                    own_options(&mut d);
                }
                d
            }
        }
    }

    /// A surface's `<canvas>`, marked so the page reports its size, with the frame its pixels stand for: the rectangle
    /// when it has one (`y_up` says which way the units run), else the unit square, y up (GL's own).
    pub fn surface(&mut self, s: &Surface, y_up: bool) -> Placed {
        self.next_src += 1;
        let num = |name: &str| match s.attrs.get(name) {
            Some(Value::Num(x)) => Some(*x),
            _ => None,
        };
        let rect = match (num("x"), num("y"), num("width"), num("height")) {
            (Some(x), Some(y), Some(w), Some(h)) => Some([x, y, w, h]),
            _ => None,
        };
        let frame = match rect {
            Some([x, y, w, h]) if y_up => [x, y, w, h],
            Some([x, y, w, h]) => [x, y + h, w, -h],
            None => [0.0, 0.0, 1.0, 1.0],
        };
        let mut canvas = DomNode::element("canvas", false);
        canvas.src = self.next_src;
        canvas.mark_box = true;
        canvas.canvas = Some(Canvas {
            shader: s.shader.clone(),
            frame,
            accumulate: s.accumulate.as_ref().map(|a| Accumulating {
                passes: match s.attrs.get("passes") {
                    Some(Value::Int(n)) => *n,
                    _ => 0,
                },
                show: a.show.clone(),
            }),
        });
        canvas
            .attrs
            .insert("style".into(), "display:block;width:100%;height:100%".into());
        if let Some(Value::Str(t)) = s.attrs.get("title") {
            canvas.attrs.insert("title".into(), t.clone());
        }
        if let Some(Value::Str(k)) = s.attrs.get("key") {
            canvas.key = Some(k.clone());
        }
        Placed { canvas, rect }
    }

    /// An image's `<canvas>` (`[image.node]`): its size is the image's, in CSS pixels, scaled down to fit a narrower box
    /// and drawn without smoothing; the pixels ride the node for the diff to send when they are new. An image the page
    /// cannot draw (`image::judge`) is a canvas of no size, and its finding says why. In an `.svg` it is a `foreignObject`
    /// of the image's size, in that svg's units.
    fn image(&mut self, i: &crate::node::Image) -> DomNode {
        if self.in_svg {
            return self.svg_image(i, false);
        }
        self.canvas_of(i).0
    }

    /// An image in an `.svg`: a `foreignObject` of its size in the svg's units, at their origin. Where `y_up`, the units
    /// are a frame's geometry that the kit has flipped, so the object is flipped back to stand upright on the origin,
    /// its top row at `y` = its height (`[image.node]`).
    pub(crate) fn svg_image(&mut self, i: &crate::node::Image, y_up: bool) -> DomNode {
        let (canvas, w, h) = self.canvas_of(i);
        let mut o = DomNode::element("foreignObject", true);
        let y = if y_up { format!("-{h}") } else { "0".into() };
        for (k, v) in [
            ("x", "0".to_owned()),
            ("y", y),
            ("width", w.to_string()),
            ("height", h.to_string()),
        ] {
            o.attrs.insert(k.into(), v);
        }
        if y_up {
            o.attrs.insert("transform".into(), "scale(1 -1)".into());
        }
        o.kids = vec![canvas];
        o
    }

    /// An image's canvas and its size in pixels.
    fn canvas_of(&mut self, i: &crate::node::Image) -> (DomNode, u32, u32) {
        self.next_src += 1;
        let pixels = crate::image::judge(i).ok().flatten();
        let (w, h) = pixels.as_ref().map_or((0, 0), |p| (p.width, p.height));
        let mut canvas = DomNode::element("canvas", false);
        canvas.src = self.next_src;
        canvas.attrs.insert("width".into(), w.to_string());
        canvas.attrs.insert("height".into(), h.to_string());
        canvas.attrs.insert(
            "style".into(),
            "display:block;image-rendering:pixelated;max-width:100%;height:auto".into(),
        );
        canvas.pixels = pixels;
        (canvas, w, h)
    }

    /// A surface in a view with no frame: its rectangle is CSS pixels, y down, in an `.svg` (a `foreignObject`) and its
    /// size in a block of HTML.
    fn unframed_surface(&mut self, s: &Surface) -> DomNode {
        let Placed { mut canvas, rect } = self.surface(s, false);
        if self.in_svg {
            let mut o = DomNode::element("foreignObject", true);
            o.key = canvas.key.take();
            let [x, y, w, h] = rect.map_or(["0".into(), "0".into(), "100%".into(), "100%".into()], |r| {
                r.map(js_f64)
            });
            for (k, v) in [("x", x), ("y", y), ("width", w), ("height", h)] {
                o.attrs.insert(k.into(), v);
            }
            o.kids = vec![canvas];
            o
        } else {
            if let Some([_, _, w, h]) = rect {
                canvas.attrs.insert(
                    "style".into(),
                    format!("display:block;width:{}px;height:{}px", js_f64(w), js_f64(h)),
                );
            }
            canvas
        }
    }

    /// An element's own node, with no children.
    pub fn shell(&mut self, e: &Element) -> DomNode {
        self.next_src += 1;
        let info = e.tag.info();
        let html = info.ns == Ns::Html;
        let mut d = DomNode::element(info.name, info.ns == Ns::Svg);
        d.src = self.next_src;
        let mut css: Vec<(String, String)> = Vec::new();
        let mut gestures = Gestures::default();
        let (mut from, mut at) = (None, None);
        for (id, v) in e.attrs.iter() {
            let a = id.info();
            match a.dom {
                Dom::Kit => match v {
                    Value::Str(k) if a.name == "key" => d.key = Some(k.clone()),
                    Value::Gesture(g) => gestures.on = Some(g.clone()),
                    Value::Opaque(val) if a.name == "drag" => gestures.drag = Some(val.clone()),
                    Value::Opaque(val) if a.name == "drop" => gestures.drop = Some(val.clone()),
                    Value::Opaque(val) => gestures.over = Some(val.clone()),
                    Value::Vec2(p) if a.name == "from" => from = Some(*p),
                    Value::Vec2(p) if a.name == "at" => at = Some(*p),
                    _ => {}
                },
                Dom::Presence => {
                    let on = matches!(v, Value::Bool(true));
                    // an option's `checked` is the DOM's `selected` (`[gesture.options]`)
                    let name = if a.name == "checked" && e.tag.name() == "option" {
                        "selected"
                    } else {
                        a.name
                    };
                    if on {
                        d.attrs.insert(name.to_owned(), String::new());
                    }
                    if a.name == "checked" {
                        d.props.insert(name.to_owned(), on.to_string());
                    }
                }
                Dom::Css(prop) => css.push((prop.to_owned(), text_of(a.ty, v, true))),
                Dom::Same if html && a.name == "opacity" => css.push(("opacity".into(), text_of(a.ty, v, true))),
                Dom::Same => {
                    d.attrs.insert(a.name.to_owned(), text_of(a.ty, v, html));
                }
                Dom::Name(n) => {
                    d.attrs.insert(n.to_owned(), text_of(a.ty, v, html));
                }
            }
        }
        if !css.is_empty() {
            let mut style = css
                .iter()
                .map(|(p, v)| format!("{p}:{v}"))
                .collect::<Vec<_>>()
                .join(";");
            if let Some(user) = d.attrs.get("style") {
                style.push(';');
                style.push_str(user);
            }
            d.attrs.insert("style".into(), style);
        }
        // the radios of one Control (and instance) are one group, so the browser keeps one of them checked
        if e.tag.name() == "input"
            && matches!(e.attrs.get("kind"), Some(Value::Member(k)) if k == "radio")
            && let Some(g) = gestures.on.as_ref().and_then(crate::controls_view::read_generated)
        {
            let key = g.key.map(|k| format!("[{k}]")).unwrap_or_default();
            d.attrs.insert("name".into(), format!("wb-{}{key}", g.control));
        }
        gestures.start = from.or(at);
        if matches!(&gestures.on, Some(g) if g.kind == GestureKind::Hold) {
            d.attrs.insert(hold_mark::ATTR.into(), String::new());
        }
        if gestures.on.is_some() || gestures.drag.is_some() || gestures.over.is_some() || gestures.drop.is_some() {
            d.listens = listens_of(e, &gestures);
            // The page's stylesheet lets an element that takes a pointer gesture through a `hits: .marked` stack layer
            // (WORKBENCH.md `[wb.stack]`): mark exactly the elements the core's hit test presses there, the ones that
            // listen for a pointer down (headless `takes`), and nothing else.
            if d.listens.contains(&event::POINTER_DOWN) {
                d.attrs.insert(gesture_mark::ATTR.into(), String::new());
            }
            d.gestures = Some(gestures);
        }
        if let Some(range) = self.opts.range_of.and_then(|f| f(e)) {
            for (name, v) in [("min", range.min), ("max", range.max), ("step", range.step)] {
                if let Some(v) = v
                    && !d.attrs.contains_key(name)
                {
                    d.attrs.insert(name.to_owned(), js_f64(v));
                }
            }
        }
        if let Some(value) = self.opts.value_of.and_then(|f| f(e)) {
            d.props.insert("value".into(), value);
        }
        d
    }
}

/// A `select` that lists its own options (`[gesture.options]`): each option's `value` is its place among them, which a
/// pick reports and [`picked_option`] reads back, each is selected or not, and the select forwards the pick.
fn own_options(select: &mut DomNode) {
    let mut any = false;
    for (i, o) in select.kids.iter_mut().filter(|k| k.tag() == Some("option")).enumerate() {
        o.attrs.insert("value".into(), i.to_string());
        o.props.entry("selected".into()).or_insert_with(|| "false".into());
        any = true;
    }
    if any && select.gestures.is_none() {
        select.listens = vec![event::CHANGE_VALUE];
    }
}

/// The option a pick on a `select` that lists its own options names by its `value` (`own_options`), if there is one.
pub fn picked_option<'d>(select: &'d DomNode, value: &str) -> Option<&'d DomNode> {
    let i: usize = value.parse().ok()?;
    select.kids.iter().filter(|k| k.tag() == Some("option")).nth(i)
}

fn option_node(o: OptionSpec) -> DomNode {
    let mut d = DomNode::element("option", false)
        .with_attr("value", &o.value)
        .with_kids(vec![DomNode::text(&o.text)]);
    d.props.insert("selected".into(), o.selected.to_string());
    d
}

/// The event kinds a node's gestures need the page to forward, sorted. The one place that says it: a
/// leaf that plays a gesture differently changes it here.
pub fn listens_of(e: &Element, g: &Gestures) -> Vec<u32> {
    const POINTER: [u32; 4] = [
        event::POINTER_DOWN,
        event::POINTER_MOVE,
        event::POINTER_UP,
        event::POINTER_CANCEL,
    ];
    let mut out: Vec<u32> = Vec::new();
    if g.drag.is_some() {
        out.extend(POINTER);
    }
    if let Some(on) = &g.on {
        match on.kind {
            GestureKind::Grip => out.extend(POINTER),
            // a click is held to its press (the retired JS view module's press.js), so the press is forwarded too
            GestureKind::Send => out.extend([event::POINTER_DOWN, event::ACTIVATE]),
            GestureKind::Set if is_choice_input(e) => out.push(event::CHANGE_VALUE),
            // an option's pick is its select's `change` (`own_options`)
            GestureKind::Set if e.tag.name() == "option" => {}
            GestureKind::Set => out.extend([event::POINTER_DOWN, event::ACTIVATE]),
            // a release outside the view puts the control's old value back (`[gesture.release]`)
            GestureKind::Bind | GestureKind::Play => {
                out.extend([
                    event::POINTER_UP,
                    event::POINTER_CANCEL,
                    event::INPUT,
                    event::CHANGE_VALUE,
                ]);
            }
            // the press sends down, the release (or a lost pointer) sends up; a click sends nothing
            // the moves tell a slide from one place to the next (`[gesture.hold]`); the page sends them only while a pointer is held
            GestureKind::Hold => out.extend([
                event::POINTER_DOWN,
                event::POINTER_MOVE,
                event::POINTER_UP,
                event::POINTER_CANCEL,
            ]),
            // the page opens the picker itself, inside the click (`file_gestures`)
            GestureKind::Pick | GestureKind::Other => {}
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// A checkbox or radio: it sends on `change`, not on a click.
fn is_choice_input(e: &Element) -> bool {
    e.tag.name() == "input" && matches!(e.attrs.get("kind"), Some(Value::Member(k)) if k == "checkbox" || k == "radio")
}

fn text_of(ty: AttrTy, v: &Value, html: bool) -> String {
    match v {
        Value::Num(x) => js_f64(*x),
        Value::Int(x) => x.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => s.clone(),
        Value::Vec2([x, y]) => format!("{} {}", js_f64(*x), js_f64(*y)),
        Value::Points(ps) => ps
            .iter()
            .map(|[x, y]| format!("{},{}", js_f64(*x), js_f64(*y)))
            .collect::<Vec<_>>()
            .join(" "),
        Value::Nums(ns) => ns.iter().map(|n| js_f64(*n)).collect::<Vec<_>>().join(" "),
        Value::Color(c) => color_css(*c, html),
        Value::Member(m) => match ty {
            AttrTy::Face => match m.as_str() {
                "serif" => FACE_SERIF,
                "mono" => FACE_MONO,
                _ => FACE_SANS,
            }
            .to_owned(),
            _ => m.clone(),
        },
        Value::Transforms(ts) => ts
            .iter()
            .map(|t| match t {
                Transform::Translate(x, y) => format!("translate({} {})", js_f64(*x), js_f64(*y)),
                Transform::Rotate(d) => format!("rotate({})", js_f64(*d)),
                Transform::Scale(x, y) => format!("scale({} {})", js_f64(*x), js_f64(*y)),
            })
            .collect::<Vec<_>>()
            .join(" "),
        Value::Gesture(_) | Value::Opaque(_) => String::new(),
    }
}

/// A color as CSS and SVG write it. Nothing painted is `none` in SVG and `transparent` in CSS.
pub fn color_css(c: Color, html: bool) -> String {
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let byte = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    match c {
        Color::Rgb { r, g, b, a } if a >= 1.0 => hex([byte(r), byte(g), byte(b)]),
        Color::Rgb { r, g, b, a } => format!(
            "rgba({},{},{},{})",
            byte(r),
            byte(g),
            byte(b),
            js_f64(a.clamp(0.0, 1.0))
        ),
        Color::Ink(i) => hex(i.rgb()),
        Color::NoPaint if html => "transparent".to_owned(),
        Color::NoPaint => "none".to_owned(),
        Color::Current => "currentColor".to_owned(),
    }
}
