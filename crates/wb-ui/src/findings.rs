//! What the render check says about the nodes a view made (`[render.check]`): an attribute on a tag that
//! does not take it, a frame rule broken, two siblings with one key. Each finding is a code, what is
//! wrong and what to write. The checker owns what it can read without a run; these need a rendered tree.

use crate::node::{Element, GestureKind, Node, Transform, Value};
use crate::table::attr_id;

/// The most passes an accumulating surface may ask for: its sum is an `f32` count of passes, exact below 2^24, and a page
/// that draws a million passes of a picture is not a picture a view meant.
pub const MAX_PASSES: i64 = 1_000_000;

/// One finding of the render check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// `W007`, `W016`, `W020` or `G008` (VIEW-CODES.md).
    pub code: &'static str,
    pub message: String,
    pub fix: String,
}

impl Finding {
    /// A code the table of VIEW-CODES.md calls a warning (W013, W015, W019); every other is an error.
    pub fn is_warning(&self) -> bool {
        matches!(self.code, "W013" | "W015" | "W019")
    }

    /// An image the page cannot draw (`[image.size]`).
    pub fn w016(message: impl Into<String>, fix: impl Into<String>) -> Finding {
        Finding {
            code: "W016",
            message: message.into(),
            fix: fix.into(),
        }
    }

    /// An accumulating surface whose `passes` the page cannot run (`[gpu.accumulate]`).
    pub fn w020(message: impl Into<String>, fix: impl Into<String>) -> Finding {
        Finding {
            code: "W020",
            message: message.into(),
            fix: fix.into(),
        }
    }

    /// Two lifted texts that cross in the smallest pane (`[land.overlap]`, a warning).
    pub fn w019(message: impl Into<String>, fix: impl Into<String>) -> Finding {
        Finding {
            code: "W019",
            message: message.into(),
            fix: fix.into(),
        }
    }

    pub fn w007(message: impl Into<String>, fix: impl Into<String>) -> Finding {
        Finding {
            code: "W007",
            message: message.into(),
            fix: fix.into(),
        }
    }
}

/// Every attribute set on a tag that does not take it (`[attr.misplaced]`, W007), in document order.
pub fn misplaced(n: &Node) -> Vec<Finding> {
    let mut out = Vec::new();
    visit(n, &mut |e| {
        for (id, _) in e.attrs.iter() {
            let a = id.info();
            if !a.tags.takes(e.tag.info()) {
                out.push(Finding::w007(
                    format!("`{}` is not an attribute of `.{}`", a.name, e.tag.name()),
                    format!(
                        "write `{}` only on the tags its row of the attribute table names (reference/VIEWS.md, `[attr.table]`)",
                        a.name
                    ),
                ));
            }
        }
    });
    visit_surfaces(n, &mut |s| {
        let rect = ["x", "y", "width", "height"];
        let given = rect.iter().filter(|a| s.attrs.get(a).is_some()).count();
        if given != 0 && given != 4 {
            out.push(Finding::w007(
                "a surface's rectangle is `x`, `y`, `width` and `height` together",
                "write all four, or none for the whole frame",
            ));
        }
        for (id, _) in s.attrs.iter() {
            let name = id.info().name;
            if name == "passes" && s.accumulate.is_some() {
                continue;
            }
            if name == "passes" {
                out.push(Finding::w007(
                    "`passes` is not an attribute of a `surface`: only `accumulate` takes it",
                    "write `accumulate(<shader>, .(…, passes: <n>))` with a shader of `(uv, pass)`, or drop `passes`",
                ));
            } else if !rect.contains(&name) && name != "key" && name != "title" {
                out.push(Finding::w007(
                    format!("`{name}` is not an attribute of a surface"),
                    "a surface takes `x`, `y`, `width`, `height`, `key` and `title` (and `passes` on `accumulate`); draw anything else in the shader, or over it with a sibling",
                ));
            }
        }
        if s.accumulate.is_some() {
            match s.attrs.get("passes") {
                Some(Value::Int(n)) if (1..=MAX_PASSES).contains(n) => {}
                Some(Value::Int(n)) => out.push(Finding::w020(
                    format!("`passes` is {n}, and an accumulating surface sums from 1 to {MAX_PASSES} passes"),
                    format!("compute `passes` from 1 to {MAX_PASSES}, `.clamped()` if it comes from a param"),
                )),
                _ => out.push(Finding::w020(
                    "an accumulating surface needs `passes: <n>`, how many passes its picture is the mean of",
                    "write `passes: <n>` among its attributes, an `int` from 1",
                )),
            }
        }
    });
    visit_images(n, &mut |i| {
        if let Err(r) = crate::image::judge(i) {
            out.push(Finding::w016(r.message(), r.fix()));
        }
    });
    option_rules(n, false, &mut out);
    send_rules(n, &mut out);
    hold_rules(n, &mut out);
    out
}

/// A `hold` on an `.input`, `.select` or `.textarea` (they have a value of their own) or on an element with a `drag:` (the
/// press is the hold's, `[gesture.one]`).
fn hold_rules(n: &Node, out: &mut Vec<Finding>) {
    visit(n, &mut |e| {
        let is_hold = matches!(e.attrs.get("on"), Some(Value::Gesture(g)) if g.kind == GestureKind::Hold);
        if !is_hold {
            return;
        }
        if matches!(e.tag.name(), "input" | "select" | "textarea") {
            out.push(Finding::w007(
                format!("a `hold` on `.{}`, which has a value of its own", e.tag.name()),
                "hold with a `.button` or any non-control element; bind a native control with `bind(<target>)` or `play(<input>, <value>)`",
            ));
        }
        if e.attrs.get("drag").is_some() {
            out.push(Finding::w007(
                "a `hold` and a `drag:` on one element",
                "the press is the hold's: put the `drag:` on another element",
            ));
        }
    });
}

/// A `send` on an `.input`, `.select` or `.textarea` (`[gesture.send]`): they have a value of their own, which
/// `bind` or `play` carries. A `.button` may send, since a click is all it does.
fn send_rules(n: &Node, out: &mut Vec<Finding>) {
    visit(n, &mut |e| {
        let is_send = matches!(e.attrs.get("on"), Some(Value::Gesture(g)) if g.kind == GestureKind::Send);
        if is_send && matches!(e.tag.name(), "input" | "select" | "textarea") {
            out.push(Finding::w007(
                format!("a `send` on `.{}`, which has a value of its own", e.tag.name()),
                "bind it to a target with `bind(<target>)`, or to a Control with `play(<input>, <value>)`; a `.button` or any non-control element can send",
            ));
        }
    });
}

/// A select a view lists itself (`[gesture.options]`): an option sits in a `.select` and sends only a `set`, and a
/// select either binds a target (the kit lists its options) or lists its own, never both.
fn option_rules(n: &Node, in_select: bool, out: &mut Vec<Finding>) {
    let Node::El(e) = n else { return };
    let gesture = match e.attrs.get("on") {
        Some(Value::Gesture(g)) => Some(g.kind),
        _ => None,
    };
    let rows = "write `el(.select, .(), [el(.option, .(checked: <bool>, on: set(<target>, <value>)), [text(<label>)]), …])` (reference/VIEWS.md, `[gesture.options]`)";
    match e.tag.name() {
        "option" if !in_select => out.push(Finding::w007("an `.option` is written only inside a `.select`", rows)),
        "option" if gesture.is_some_and(|k| k != GestureKind::Set) => out.push(Finding::w007(
            "an `.option` sends only a `set`: its pick writes its value to the target",
            rows,
        )),
        "select" if gesture.is_some() && e.kids.iter().any(|k| matches!(k, Node::El(o) if o.tag.name() == "option")) => {
            out.push(Finding::w007(
                "a `.select` with `on:` lists its target's options itself, so it holds no `.option` of its own",
                "write `el(.select, .(on: bind(<target>)), [])` for an enum or `int in` target, or the options with no `on:` on the select",
            ))
        }
        _ => {}
    }
    for k in &e.kids {
        option_rules(k, e.tag.name() == "select", out);
    }
}

/// A `transform` the headless hit test cannot honor (W015, a warning): a turn that is not a multiple of 90 degrees, on an
/// element that takes a gesture, above one, or inside one. The page points through it; `wb run` cannot aim a pointer at
/// what it moves, and refuses the element when it is addressed.
pub fn unhittable_transforms(n: &Node) -> Vec<Finding> {
    fn takes(e: &Element) -> bool {
        e.attrs.get("on").is_some_and(|v| matches!(v, Value::Gesture(_))) || e.attrs.get("drag").is_some()
    }
    fn has_gesture(e: &Element) -> bool {
        takes(e) || e.kids.iter().any(|k| matches!(k, Node::El(k) if has_gesture(k)))
    }
    fn walk(n: &Node, under_gesture: bool, out: &mut Vec<Finding>) {
        let Node::El(e) = n else { return };
        if let Some(Value::Transforms(steps)) = e.attrs.get("transform")
            && let Some(Transform::Rotate(d)) = steps.iter().find(|s| !s.keeps_rectangles())
            && (under_gesture || has_gesture(e))
        {
            out.push(Finding {
                code: "W015",
                message: format!(
                    "`.{}` is turned by `rotate({d})`, which a headless pointer cannot be aimed through: `wb run` refuses the gesture it holds, or sits under",
                    e.tag.name()
                ),
                fix: "turn by a multiple of 90 degrees, or draw the shape already turned in the view's own units".into(),
            });
        }
        for k in &e.kids {
            walk(k, under_gesture || takes(e), out);
        }
    }
    let mut out = Vec::new();
    walk(n, false, &mut out);
    out
}

/// Every surface of the tree, parents first.
pub fn visit_surfaces(n: &Node, f: &mut dyn FnMut(&crate::node::Surface)) {
    match n {
        Node::Surface(s) => f(s),
        Node::El(e) => e.kids.iter().for_each(|k| visit_surfaces(k, f)),
        Node::Text(_) | Node::Image(_) => {}
    }
}

/// Every image of the tree, parents first.
pub fn visit_images(n: &Node, f: &mut dyn FnMut(&crate::node::Image)) {
    match n {
        Node::Image(i) => f(i),
        Node::El(e) => e.kids.iter().for_each(|k| visit_images(k, f)),
        Node::Text(_) | Node::Surface(_) => {}
    }
}

/// Two siblings with one `key` (`[node.key]`, G008's meaning).
pub fn duplicate_keys(n: &Node) -> Vec<Finding> {
    let mut out = Vec::new();
    visit(n, &mut |e| {
        let mut seen: Vec<&str> = Vec::new();
        for k in &e.kids {
            let Node::El(k) = k else { continue };
            if let Some(Value::Str(key)) = key_id().and_then(|id| k.attrs.get_id(id)) {
                if seen.contains(&key.as_str()) {
                    out.push(Finding {
                        code: "G008",
                        message: format!("two children of `.{}` have the key {key:?}", e.tag.name()),
                        fix: "give each sibling its own key".into(),
                    });
                }
                seen.push(key);
            }
        }
    });
    out
}

fn key_id() -> Option<crate::table::AttrId> {
    attr_id("key")
}

/// Every element of the tree, parents first.
pub fn visit(n: &Node, f: &mut dyn FnMut(&Element)) {
    if let Node::El(e) = n {
        f(e);
        for k in &e.kids {
            visit(k, f);
        }
    }
}

/// Whether the element is a Grip's handle.
pub fn is_grip(e: &Element) -> bool {
    matches!(e.attrs.get("on"), Some(Value::Gesture(g)) if g.kind == GestureKind::Grip)
}
