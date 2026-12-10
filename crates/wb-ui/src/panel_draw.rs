//! What a page draws of a solved panel (`the retired JS panel module`'s "What a page must do with a solved box"): each box at the
//! solver's place, each line of text its own element, the scroll gutter, a header row that sticks, tabs whose choice
//! is the page's own, a slider as a native range input. The result is a [`DomNode`] tree that `View` diffs against
//! the last one, so an element keeps its scroll position, and a slider a person is moving stays under their hand,
//! whatever is added or removed around it: every element has a `key`, its identity among its siblings (its own
//! `key`, else its column in a gridRow, else its place among the unkeyed boxes of its type).
//!
//! Every size and place here is the solver's; the browser is asked to measure nothing.

use crate::dom::{DomNode, Gestures};
use crate::lower::listens_of;
use crate::node::{Attrs, Element, Gesture};
use crate::panel_read::{PanelGesture, gesture_index};
use crate::table::tag;
use bench_rt::fmt::js_f64;
use std::collections::HashMap;
use wb_abi::schema::event;
use wb_base::Value;
use wb_panel::{EDGES, LINE, Line, NodeType, SCROLLBAR, SIZE, SolvedBox, stringify};

/// What an element does when pressed or moved. A node's `src` is its index here, plus one.
#[derive(Clone, Debug)]
pub enum Meta {
    /// A press sends once: the box's gesture, by its place in `Read::gestures`.
    Press(usize),
    /// A slider's own: the gesture it is bound to.
    Bind(usize),
    /// Sends nothing and lets nothing around it send.
    Off,
    /// Shows child `index` of the tabs box `id` (`Panel::tabs`).
    Tab { id: String, index: usize },
}

/// A solved panel's static style, for a host element with the class `wb-panel`: one monospace face at the solver's
/// size, with nothing that would make a line wider than it measured. A scroll bar is the browser's own at the width
/// the solver reserves: `scrollbar-width` or `scrollbar-color` other than `auto`, even one inherited from the page,
/// would make an engine drop the `::-webkit-scrollbar` rules and pick its own width.
pub fn panel_style() -> String {
    format!(
        "\n.wb-panel {{ display: block; position: relative; isolation: isolate; width: 100%; height: 100%; overflow: clip; background: var(--panel-paper); color: var(--panel-ink);\n  font: 400 {size}px/{line}px ui-monospace, Menlo, Consolas, monospace; font-variant-ligatures: none; font-kerning: none; letter-spacing: normal; text-align: left; -webkit-text-size-adjust: none; text-size-adjust: none; }}\n.wb-panel * {{ box-sizing: border-box; margin: 0; padding: 0; scrollbar-width: auto; scrollbar-color: auto; }}\n.wb-panel *::-webkit-scrollbar {{ width: {bar}px; }}\n.wb-panel *::-webkit-scrollbar-track {{ background: var(--panel-shade); }}\n.wb-panel *::-webkit-scrollbar-thumb {{ background: var(--panel-dim); border-radius: {round}px; min-height: {line}px; }}\n@supports not selector(::-webkit-scrollbar) {{ .wb-panel * {{ scrollbar-width: thin; scrollbar-color: var(--panel-dim) var(--panel-shade); }} }}\n.wb-panel span {{ white-space: pre; }}\n.wb-panel button {{ border: 0; background: none; font: inherit; color: inherit; border-radius: 0; text-align: left; }}\n.wb-panel button:disabled {{ cursor: default; }}\n.wb-panel input[type=\"range\"] {{ min-width: 0; }}\n",
        size = js_f64(SIZE),
        line = js_f64(LINE),
        bar = js_f64(SCROLLBAR),
        round = js_f64(SCROLLBAR / 2.0),
    )
}

/// An inline style: properties in the order first set, one that is set again keeping its place, one set to
/// nothing left out.
#[derive(Default)]
struct Style(Vec<(&'static str, Option<String>)>);

impl Style {
    fn set(&mut self, name: &'static str, value: impl Into<Option<String>>) {
        let value = value.into();
        match self.0.iter_mut().find(|(k, _)| *k == name) {
            Some(entry) => entry.1 = value,
            None => self.0.push((name, value)),
        }
    }

    fn text(&self) -> String {
        self.0
            .iter()
            .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}:{v}")))
            .collect::<Vec<_>>()
            .join(";")
    }
}

fn color(name: &str) -> String {
    format!("var(--panel-{name})")
}

fn px(n: f64) -> String {
    format!("{}px", js_f64(n))
}

/// A box's place in the element around it, whose own place is `at`.
fn placed(style: &mut Style, r: (f64, f64, f64, f64), at: (f64, f64)) {
    style.set("position", "absolute".to_owned());
    style.set("left", px(r.0 - at.0));
    style.set("top", px(r.1 - at.1));
    style.set("width", px(r.2));
    style.set("height", px(r.3));
}

/// Edges drawn inside the box, so a line takes no room.
fn edges(line: Option<&Value>) -> Option<String> {
    let drawn: Vec<&str> = match line {
        Some(Value::Bool(true)) => EDGES.to_vec(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        Some(Value::String(s)) => vec![s.as_str()],
        _ => return None,
    };
    let shadow = |e: &str| match e {
        "top" => "inset 0 1px 0 0",
        "right" => "inset -1px 0 0 0",
        "bottom" => "inset 0 -1px 0 0",
        _ => "inset 1px 0 0 0",
    };
    (!drawn.is_empty()).then(|| {
        drawn
            .iter()
            .map(|e| format!("{} {}", shadow(e), color("hair")))
            .collect::<Vec<_>>()
            .join(",")
    })
}

fn element(tag: &str, key: &str) -> DomNode {
    let mut d = DomNode::element(tag, false);
    d.key = Some(key.to_owned());
    d
}

/// One element for each line of text, at its own place.
fn spans(lines: &[Line], at: (f64, f64), name: &str) -> Vec<DomNode> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let mut s = element("span", &format!("{name}#{i}"));
            let mut style = Style::default();
            style.set("position", "absolute".to_owned());
            style.set("left", px(l.x - at.0));
            style.set("top", px(l.y - at.1));
            style.set("height", px(LINE));
            s.attrs.insert("style".into(), style.text());
            s.kids.push(DomNode::text(&l.text));
            s
        })
        .collect()
}

/// A prop of a box as the solver kept it.
fn prop<'a>(b: &'a SolvedBox, name: &str) -> Option<&'a Value> {
    b.props.get(name)
}

fn flag(b: &SolvedBox, name: &str) -> bool {
    b.props.flag(name)
}

/// Each child's identity among its siblings: its key, else its column in a gridRow, else its place among the
/// unkeyed ones of its type, so what of another type appears above it does not take its elements. A slider's holds
/// what it sends to as well: one that now sends elsewhere is another element, and a drag in flight never moves to
/// a new target. A child in `pins` (by solver path) keeps the place (`<kind>#<n>`) it had when a gesture in flight began
/// (`panel_track`), and no other child takes that place.
fn identities(children: &[SolvedBox], gestures: &[PanelGesture], pins: &HashMap<String, String>) -> Vec<String> {
    let pinned: Vec<&String> = children.iter().filter_map(|c| pins.get(&c.path)).collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    children
        .iter()
        .map(|c| {
            let kind = c.kind.as_str();
            let to = match (
                c.kind,
                prop(c, "send").and_then(gesture_index).and_then(|i| gestures.get(i)),
            ) {
                (NodeType::Slider, Some(g)) => format!(">{}", stringify(&Value::string(g.target.clone()))),
                _ => String::new(),
            };
            if let Some(k) = prop(c, "key") {
                return format!("{kind}:{}{to}", stringify(k));
            }
            if let Some(col) = c.col {
                return format!("{kind}@{col}{to}");
            }
            if let Some(pin) = pins.get(&c.path) {
                return format!("{pin}{to}");
            }
            loop {
                let n = seen.entry(kind).or_insert(0);
                let at = *n;
                *n += 1;
                let place = format!("{kind}#{at}");
                if !pinned.contains(&&place) {
                    return format!("{place}{to}");
                }
            }
        })
        .collect()
}

/// What drawing needs besides the box.
pub struct Ctx<'a> {
    pub gestures: &'a [PanelGesture],
    /// The child each tabs box shows, by the id its labels' `Meta::Tab` gives; the first if absent.
    pub tabs: &'a HashMap<String, usize>,
    pub metas: &'a mut Vec<Meta>,
    /// The solver path of each of `metas`' boxes (a tab's label: its tabs box).
    pub paths: &'a mut Vec<String>,
    /// The identities a gesture in flight keeps, by solver path (`panel_track`).
    pub pins: &'a HashMap<String, String>,
}

/// Where a box is drawn.
struct At {
    key: String,
    id: String,
    /// A box around it scrolls.
    scrolls: bool,
    /// A header row in the flow of its grid: its `top`, `margin-top` and `margin-left`.
    flow: Option<[String; 3]>,
    /// A header row with nothing to scroll is painted paper, since the rows do not pass under it.
    paper: bool,
}

fn meta(ctx: &mut Ctx, m: Meta, path: &str) -> u32 {
    ctx.metas.push(m);
    ctx.paths.push(path.to_owned());
    ctx.metas.len() as u32
}

fn gesture_of(ctx: &Ctx, i: usize) -> Option<Gesture> {
    ctx.gestures.get(i).map(|g| g.gesture.clone())
}

/// Makes `node` an element that does something: `src` names what, and a gesture is kept for the core to play.
fn acts(node: &mut DomNode, ctx: &mut Ctx, m: Meta, path: &str, gesture: Option<Gesture>, slider: bool) {
    node.src = meta(ctx, m, path);
    let mut listens = Vec::new();
    if let Some(g) = gesture {
        let gestures = Gestures {
            on: Some(g),
            drag: None,
            over: None,
            drop: None,
            start: None,
        };
        let tag = tag(if slider { "input" } else { "div" }).expect("the table has div and input");
        let host = Element {
            tag,
            attrs: Attrs::new(),
            kids: Vec::new(),
        };
        listens = listens_of(&host, &gestures);
        node.gestures = Some(gestures);
    } else {
        // a press that does nothing is still seen, so it stops the one around it and a click is held to its press
        listens.extend([event::POINTER_DOWN, event::ACTIVATE]);
    }
    node.listens = listens;
}

fn draw(b: &SolvedBox, at_box: (f64, f64), o: &At, ctx: &mut Ctx) -> DomNode {
    let disabled = flag(b, "disabled");
    let mut style = Style::default();
    placed(&mut style, (b.x, b.y, b.w, b.h), at_box);
    if b.kind == NodeType::Text {
        style.set(
            "color",
            color(prop(b, "color").and_then(Value::as_str).unwrap_or("ink")),
        );
        style.set("font-weight", flag(b, "bold").then(|| "700".to_owned()));
    }
    if let Some(bg) = prop(b, "background").and_then(Value::as_str) {
        style.set("background", color(bg));
    }
    style.set("box-shadow", edges(prop(b, "line")));
    let tone = prop(b, "tone").and_then(Value::as_str);
    if b.kind == NodeType::Button {
        style.set("background", disabled.then(|| color("shade")));
        style.set(
            "box-shadow",
            format!(
                "inset 0 0 0 1px {}",
                color(if disabled { "hair" } else { tone.unwrap_or("dim") })
            ),
        );
        style.set("color", color(if disabled { "dim" } else { tone.unwrap_or("ink") }));
    }
    if b.kind == NodeType::Slider {
        style.set("accent-color", color("accent"));
    }
    if flag(b, "scroll") {
        style.set("overflow-x", "hidden".to_owned());
        style.set("overflow-y", "auto".to_owned());
    }
    // a header row is in its grid's flow, which is what `sticky` takes: it stays at the top while the grid is in view
    if let Some([top, margin_top, margin_left]) = &o.flow {
        style.set("position", "sticky".to_owned());
        style.set("left", None);
        style.set("display", "block".to_owned());
        style.set("top", top.clone());
        style.set("margin-top", margin_top.clone());
        style.set("margin-left", margin_left.clone());
        style.set(
            "background",
            color(prop(b, "background").and_then(Value::as_str).unwrap_or("paper")),
        );
        style.set("z-index", "1".to_owned());
    } else if o.paper && prop(b, "background").is_none() {
        style.set("background", color("paper"));
    }

    let tag = match b.kind {
        NodeType::Button => "button",
        NodeType::Slider => "input",
        _ => "div",
    };
    let mut item = element(tag, &o.key);
    if b.kind == NodeType::Button {
        item.attrs.insert("type".into(), "button".into());
        if disabled {
            item.attrs.insert("disabled".into(), String::new());
        }
    }
    let send = prop(b, "send").and_then(gesture_index);
    if disabled {
        acts(&mut item, ctx, Meta::Off, &b.path, None, false);
    } else if let Some(i) = send {
        let slider = b.kind == NodeType::Slider;
        let m = if slider { Meta::Bind(i) } else { Meta::Press(i) };
        let gesture = gesture_of(ctx, i);
        if gesture.is_some() {
            acts(&mut item, ctx, m, &b.path, gesture, slider);
            if !slider {
                style.set("cursor", "pointer".to_owned());
            }
        }
    }
    inside(b, &mut item, disabled);
    let names = identities(&b.children, ctx.gestures, ctx.pins);
    let scrolls = o.scrolls || flag(b, "scroll");
    let place = |i: usize| format!("{}/{}", o.id, names[i]);

    match b.kind {
        NodeType::Tabs => {
            let chosen = ctx.tabs.get(&o.id).copied().unwrap_or(0);
            let shown = if chosen < b.children.len() { chosen } else { 0 };
            for (i, tab) in b.strip.iter().flatten().enumerate() {
                let on = i == shown;
                let mut label = element("button", &format!("tab#{i}"));
                label.attrs.insert("type".into(), "button".into());
                label.attrs.insert("role".into(), "tab".into());
                label.attrs.insert("aria-selected".into(), on.to_string());
                let mut s = Style::default();
                placed(&mut s, (tab.x, tab.y, tab.w, tab.h), (b.x, b.y));
                s.set("cursor", "pointer".to_owned());
                s.set("color", color(if on { "ink" } else { "dim" }));
                s.set("font-weight", on.then(|| "700".to_owned()));
                s.set("background", on.then(|| color("shade")));
                s.set("box-shadow", on.then(|| format!("inset 0 -1px 0 0 {}", color("ink"))));
                label.attrs.insert("style".into(), s.text());
                label.kids = spans(std::slice::from_ref(&tab.label), (tab.x, tab.y), "label");
                acts(
                    &mut label,
                    ctx,
                    Meta::Tab {
                        id: o.id.clone(),
                        index: i,
                    },
                    &b.path,
                    None,
                    false,
                );
                item.kids.push(label);
            }
            // every child is drawn, so a hidden one keeps its scroll positions; `visibility` takes it from the pointer and keys
            for (i, c) in b.children.iter().enumerate() {
                let mut drawn = draw(c, (b.x, b.y), &child_at(&names, i, &place, scrolls, None, false), ctx);
                if i != shown {
                    let css = drawn.attrs.get("style").cloned().unwrap_or_default();
                    drawn.attrs.insert("style".into(), format!("{css};visibility:hidden"));
                }
                item.kids.push(drawn);
            }
        }
        NodeType::Grid if o.scrolls => {
            let mut bottom = b.y;
            let first = b.children.iter().find(|r| flag(r, "header")).map_or(b.y, |r| r.y);
            for (i, row) in b.children.iter().enumerate() {
                if !flag(row, "header") {
                    item.kids.push(draw(
                        row,
                        (b.x, b.y),
                        &child_at(&names, i, &place, scrolls, None, false),
                        ctx,
                    ));
                    continue;
                }
                let flow = [px(row.y - first), px(row.y - bottom), px(row.x - b.x)];
                bottom = row.y + row.h;
                item.kids.push(draw(
                    row,
                    (b.x, b.y),
                    &child_at(&names, i, &place, scrolls, Some(flow), false),
                    ctx,
                ));
            }
        }
        _ => {
            for (i, c) in b.children.iter().enumerate() {
                // with nothing to scroll a header row does not move, and is painted all the same
                let paper = c.kind == NodeType::GridRow && flag(c, "header");
                item.kids.push(draw(
                    c,
                    (b.x, b.y),
                    &child_at(&names, i, &place, scrolls, None, paper),
                    ctx,
                ));
            }
        }
    }
    if flag(b, "scroll") {
        let mut s = Style::default();
        s.set("position", "absolute".to_owned());
        s.set("left", "0px".to_owned());
        s.set("top", "0px".to_owned());
        s.set("width", "1px".to_owned());
        s.set("height", px(b.content.unwrap_or(0.0)));
        s.set("pointer-events", "none".to_owned());
        s.set("visibility", "hidden".to_owned());
        let mut spacer = element("div", "content");
        spacer.attrs.insert("style".into(), s.text());
        item.kids.push(spacer);
    }
    item.attrs.insert("style".into(), style.text());
    item
}

/// The setting of child `i`: its identity, its id from the root, and what its parent decided.
fn child_at(
    names: &[String],
    i: usize,
    place: &dyn Fn(usize) -> String,
    scrolls: bool,
    flow: Option<[String; 3]>,
    paper: bool,
) -> At {
    At {
        key: names[i].clone(),
        id: place(i),
        scrolls,
        flow,
        paper,
    }
}

/// The parts of a box that are not its children: its text, a slider's input, a meter's bar.
fn inside(b: &SolvedBox, item: &mut DomNode, disabled: bool) {
    let num = |name: &str, default: f64| b.props.number(name).unwrap_or(default);
    let (min, max, value) = (num("min", 0.0), num("max", 1.0), num("value", 0.0));
    if let Some(lines) = &b.lines {
        item.kids.extend(spans(lines, (b.x, b.y), "line"));
    }
    match b.kind {
        NodeType::Slider => {
            item.props.insert("value".into(), js_f64(value));
            item.attrs.insert("type".into(), "range".into());
            item.attrs.insert("min".into(), js_f64(min));
            item.attrs.insert("max".into(), js_f64(max));
            item.attrs.insert(
                "step".into(),
                b.props.number("step").map_or_else(|| "any".into(), js_f64),
            );
            if disabled {
                item.attrs.insert("disabled".into(), String::new());
            }
        }
        NodeType::Meter => {
            let part = if max > min {
                ((value - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let bar = |key: &str, top: &str, width: f64, height: f64, extra: (&'static str, String)| {
                let mut s = Style::default();
                s.set("position", "absolute".to_owned());
                s.set("left", "0px".to_owned());
                s.set("top", top.to_owned());
                s.set("width", px(width));
                s.set("height", px(height));
                s.set(extra.0, extra.1);
                let mut d = element("div", key);
                d.attrs.insert("style".into(), s.text());
                d
            };
            let tone = b.props.text("tone").unwrap_or("dim");
            item.kids.push(bar(
                "outline",
                "2px",
                b.w,
                (b.h - 4.0).max(0.0),
                ("box-shadow", format!("inset 0 0 0 1px {}", color("dim"))),
            ));
            item.kids.push(bar(
                "fill",
                "3px",
                b.w * part,
                (b.h - 6.0).max(0.0),
                ("background", color(tone)),
            ));
        }
        _ => {}
    }
}

/// A solved panel as the elements a page shows. `root` is `solve`'s root.
pub fn draw_panel(root: &SolvedBox, ctx: &mut Ctx) -> DomNode {
    ctx.metas.clear();
    ctx.paths.clear();
    let at = At {
        key: root.kind.as_str().to_owned(),
        id: root.kind.as_str().to_owned(),
        scrolls: false,
        flow: None,
        paper: false,
    };
    draw(root, (0.0, 0.0), &at, ctx)
}
