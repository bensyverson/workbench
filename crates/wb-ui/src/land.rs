//! The frame rule, applied by the kit so an author does not (`[land.*]`): a framed view returns one
//! `.svg` whose geometry is in frame units, and an element with an `at` is lifted into a pixel layer at
//! its point. `land` gives the DOM tree the page holds:
//!
//! ```text
//! svg                                      the author's root, sized 100% by 100%, the box pointers report against
//!   svg wb-layer=frame viewBox=<extent>    the geometry, stretched to the box (strokes stay in pixels)
//!     [g transform=scale(1 -1)]            only where y runs up (`[land.y]`): the geometry flipped, nothing else
//!   svg wb-layer=at x=<percent> y=<percent>   one per lifted element: its origin is the frame point
//!                                          (a uniform fit also says `wb-fx`, `wb-fy`: the point as a fraction of the
//!                                          fitted drawing, which the page places inside the box; the root says `wb-aspect`)
//!     g class=wb-upright                   flipped back where a stack mirrors the view (`[land.mirror]`)
//!       g …                                one per gesture-holding element that held it, outermost first
//!         <the element>
//! ```
//!
//! Nothing is measured. The same author shape lands as the same shape, so the diff updates it in place.

use crate::dom::DomNode;
use crate::findings::{Finding, is_grip, misplaced, visit};
use crate::lower::{Lowering, Options};
use crate::node::{Extent, Fit, Node, Value};

/// A tree landed in its frame, and what could not land.
pub struct Landed {
    pub dom: DomNode,
    pub findings: Vec<Finding>,
}

/// A number for an attribute without float noise: six decimals at most, none trailing.
fn num(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

/// What holds a lifted element: an ancestor with gestures, by the `src` it stands for, and what it listens to.
struct Holder {
    src: u32,
    listens: Vec<u32>,
}

struct Ctx<'a, 'o> {
    lw: Lowering<'o>,
    extent: &'a Extent,
    lifted: Vec<DomNode>,
    findings: Vec<Finding>,
}

/// Lands `root` in `extent`. With no extent, or one with no area, nothing lands: the tree is the page's
/// as written, and a frame point or a Grip in it is a finding (`[land.at]`, `[grip.handle]`).
pub fn land(root: &Node, extent: Option<&Extent>, opts: &Options) -> Landed {
    let mut findings = Vec::new();
    let mut lw = Lowering::new(opts);
    let Some(extent) = extent.filter(|e| e.is_box()) else {
        visit(root, &mut |e| {
            if e.attrs.get("at").is_some() {
                findings.push(Finding::w007(
                    format!("`at` on `.{}` is in a view with no frame: a frame point lands only in a view that declares one", e.tag.name()),
                    "give the view a frame (`-> Node @ <frame>`), or place the element with CSS and remove `at`",
                ));
            }
            if is_grip(e) {
                findings.push(Finding::w007(
                    format!(
                        "a grip on `.{}` is in a view with no frame, so its pointer has no frame point",
                        e.tag.name()
                    ),
                    "give the view a frame (`-> Node @ <frame>`)",
                ));
            }
        });
        let mut dom = lw.node(root);
        dom.mark_box = true;
        findings.extend(misplaced(root));
        return Landed { dom, findings };
    };
    let framed = match root {
        Node::El(r) if r.tag.name() == "svg" => r,
        _ => {
            findings.push(Finding::w007(
                format!(
                    "a framed view returns one `.svg` root, and this returns {}",
                    match root {
                        Node::El(r) => format!("`.{}`", r.tag.name()),
                        Node::Text(_) => "text".to_owned(),
                        Node::Surface(_) => "a surface".to_owned(),
                        Node::Image(_) => "an image".to_owned(),
                    }
                ),
                "return `el(.svg, .(), [<geometry in frame units>, <labels and handles with at:>])`",
            ));
            let mut dom = lw.node(root);
            dom.mark_box = true;
            findings.extend(misplaced(root));
            return Landed { dom, findings };
        }
    };
    let mut cx = Ctx {
        lw,
        extent,
        lifted: Vec::new(),
        findings,
    };
    if framed.attrs.get("width").is_some() || framed.attrs.get("height").is_some() {
        cx.findings.push(Finding::w007(
            "the root `.svg` of a framed view has no size: the kit sizes it to the view's box",
            "remove `width` and `height` from the root, and write the geometry in frame units",
        ));
    }
    let mut dom = cx.lw.shell(framed);
    dom.mark_box = true;
    dom.attrs.insert("width".into(), "100%".into());
    dom.attrs.insert("height".into(), "100%".into());
    if extent.fit == Fit::Uniform {
        // a lifted layer's percents are of the fitted drawing, which the page places inside the box (`[land.units]`)
        dom.attrs.insert("wb-fit".into(), "uniform".into());
        // not `num`: six decimals would round a very tall drawing's proportions to 0, and the page then keeps the percents
        dom.attrs.insert(
            "wb-aspect".into(),
            ((extent.max[0] - extent.min[0]) / (extent.max[1] - extent.min[1])).to_string(),
        );
    }
    let mut around: Vec<Holder> = Vec::new();
    let geometry = cx.geometry(&framed.kids, &mut around);
    let e = cx.extent;
    let (w, h) = (e.max[0] - e.min[0], e.max[1] - e.min[1]);
    let top = if e.y_up { -e.max[1] } else { e.min[1] };
    let mut layer = layer("frame")
        .with_attr(
            "viewBox",
            &format!("{} {} {} {}", num(e.min[0]), num(top), num(w), num(h)),
        )
        .with_attr(
            "preserveAspectRatio",
            match e.fit {
                Fit::Stretch => "none",
                Fit::Uniform => "xMidYMid meet",
            },
        )
        .with_attr("width", "100%")
        .with_attr("height", "100%");
    layer.kids = if e.y_up {
        vec![
            DomNode::element("g", true)
                .with_attr("transform", "scale(1 -1)")
                .with_kids(geometry),
        ]
    } else {
        geometry
    };
    dom.kids.push(layer);
    dom.kids.append(&mut cx.lifted);
    let mut findings = cx.findings;
    findings.extend(misplaced(root));
    Landed { dom, findings }
}

fn layer(which: &str) -> DomNode {
    DomNode::element("svg", true)
        .with_attr("wb-layer", which)
        .with_attr("overflow", "visible")
}

impl Ctx<'_, '_> {
    /// The children of an element of the geometry, each lifted element taken out into its own layer.
    fn geometry(&mut self, kids: &[Node], around: &mut Vec<Holder>) -> Vec<DomNode> {
        let mut out = Vec::new();
        for k in kids {
            if let Node::Surface(s) = k {
                self.lift_surface(s);
                continue;
            }
            if let Node::Image(i) = k {
                // part of the geometry: it keeps its place in the drawing order, where a surface is lifted above it
                out.push(self.lw.svg_image(i, self.extent.y_up));
                continue;
            }
            let Node::El(e) = k else {
                out.push(self.lw.node(k));
                continue;
            };
            if let Some(Value::Vec2(p)) = e.attrs.get("at") {
                // a lifted element is drawn in pixels around its own origin: an `at` inside it has no frame to be a point in
                for inner in &e.kids {
                    visit(inner, &mut |i| {
                        if i.attrs.get("at").is_some() {
                            self.findings.push(Finding::w007(
                                format!(
                                    "`at` on `.{}` is inside a lifted element, which draws in pixels around its own origin, so it lands nowhere",
                                    i.tag.name()
                                ),
                                "give each lifted element its own `at` in the geometry, and position what is inside it with `x`, `y`, `dx` and `dy` in pixels",
                            ));
                        }
                    });
                }
                let held = self.lw.node(k);
                self.lift(held, *p, around);
                continue;
            }
            if e.tag.name() == "text" {
                self.findings.push(Finding::w007(
                    "a `.text` in the geometry is sized in frame units, a few pixels high in one frame and huge in another",
                    "give it `at: vec2(<x>, <y>)` and write it around the origin in pixels: `el(.text, .(at: vec2(<x>, <y>), dx: <pixels>, dy: <pixels>), [text(<string>)])`",
                ));
            }
            let mut shell = self.lw.shell(e);
            let holds = shell.gestures.is_some();
            if holds {
                around.push(Holder {
                    src: shell.src,
                    listens: shell.listens.clone(),
                });
            }
            shell.kids = self.geometry(&e.kids, around);
            if holds {
                around.pop();
            }
            out.push(shell);
        }
        out
    }

    /// A surface in the geometry: its canvas in a `foreignObject` of a pixel layer, sized as the rectangle is of the box
    /// (the rectangle is frame units; none given is the whole frame). The layer comes after the geometry, so it draws
    /// above it (a stacking order among siblings is not kept).
    fn lift_surface(&mut self, s: &crate::node::Surface) {
        let e = self.extent;
        let (w, h) = (e.max[0] - e.min[0], e.max[1] - e.min[1]);
        let crate::lower::Placed { mut canvas, rect } = self.lw.surface(s, e.y_up);
        let [rx, ry, rw, rh] = rect.unwrap_or([e.min[0], e.min[1], w, h]);
        if rect.is_none()
            && let Some(c) = &mut canvas.canvas
        {
            // none given is the whole frame, so the shader's input is the frame's own units (`[gpu.pixel]`)
            c.frame = if e.y_up {
                [e.min[0], e.min[1], w, h]
            } else {
                [e.min[0], e.max[1], w, -h]
            };
        }
        let x = (rx - e.min[0]) / w * 100.0;
        let y = if e.y_up {
            (e.max[1] - (ry + rh)) / h * 100.0
        } else {
            (ry - e.min[1]) / h * 100.0
        };
        let mut o = DomNode::element("foreignObject", true)
            .with_attr("x", &format!("{}%", num(x)))
            .with_attr("y", &format!("{}%", num(y)))
            .with_attr("width", &format!("{}%", num(rw / w * 100.0)))
            .with_attr("height", &format!("{}%", num(rh / h * 100.0)));
        if e.fit == Fit::Uniform {
            // the fractions of the fitted drawing the page places the canvas by
            for (k, v) in [
                ("wb-fx", x / 100.0),
                ("wb-fy", y / 100.0),
                ("wb-fw", rw / w),
                ("wb-fh", rh / h),
            ] {
                o = o.with_attr(k, &num(v));
            }
        }
        o.key = canvas.key.take();
        o.kids = vec![canvas];
        self.lifted.push(layer("at").with_kids(vec![o]));
    }

    /// Puts a lowered element in its own pixel layer, held by what held it.
    fn lift(&mut self, el: DomNode, at: [f64; 2], around: &[Holder]) {
        let e = self.extent;
        let (w, h) = (e.max[0] - e.min[0], e.max[1] - e.min[1]);
        let x = (at[0] - e.min[0]) / w * 100.0;
        let y = if e.y_up {
            (e.max[1] - at[1]) / h * 100.0
        } else {
            (at[1] - e.min[1]) / h * 100.0
        };
        let held = around.iter().rev().fold(el, |inner, holder| {
            let mut g = DomNode::element("g", true);
            g.holds = Some(holder.src);
            g.listens = holder.listens.clone();
            g.kids = vec![inner];
            g
        });
        let upright = DomNode::element("g", true)
            .with_attr("class", "wb-upright")
            .with_kids(vec![held]);
        let mut at_layer = layer("at")
            .with_attr("x", &format!("{}%", num(x)))
            .with_attr("y", &format!("{}%", num(y)))
            .with_kids(vec![upright]);
        if e.fit == Fit::Uniform {
            // the page places this layer by these fractions of the fitted drawing, over the percents of the box
            at_layer = at_layer
                .with_attr("wb-fx", &num(x / 100.0))
                .with_attr("wb-fy", &num(y / 100.0));
        }
        self.lifted.push(at_layer);
    }
}
