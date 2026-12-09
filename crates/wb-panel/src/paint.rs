//! A solved box and what is in it, drawn: the picture's look, which shows where things are, not how a page would
//! (the retired JS panel module's paint.js).

use crate::canvas::{Canvas, Ink, Rect};
use crate::layout::SCROLLBAR;
use crate::measure::LINE;
use crate::node::NodeType;
use crate::props::EDGES;
use crate::solve::{Line, SolvedBox};
use std::collections::HashMap;
use wb_base::Value;

/// Which child each tabs box (by path) shows, the first if absent, and the offset from the solver's places to the
/// picture's.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub tabs: HashMap<String, usize>,
    pub dx: f64,
    pub dy: f64,
}

fn moved(r: Rect, v: &View) -> Rect {
    Rect {
        x: r.x + v.dx,
        y: r.y + v.dy,
        ..r
    }
}

fn rect_of(b: &SolvedBox) -> Rect {
    Rect {
        x: b.x,
        y: b.y,
        w: b.w,
        h: b.h,
    }
}

fn within(a: Rect, b: Option<Rect>) -> Rect {
    let Some(b) = b else { return a };
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect {
        x,
        y,
        w: (f64::min(a.x + a.w, b.x + b.w) - x).max(0.0),
        h: (f64::min(a.y + a.h, b.y + b.h) - y).max(0.0),
    }
}

/// Whether the box scrolls over more than it shows.
pub fn overfull(b: &SolvedBox) -> bool {
    b.content.is_some_and(|c| c > b.h + 0.01)
}

/// The children a view shows: of a tabs box, one.
pub fn shown<'a>(b: &'a SolvedBox, view: &View) -> &'a [SolvedBox] {
    if b.kind == NodeType::Tabs {
        let at = view.tabs.get(&b.path).copied().unwrap_or(0).min(b.children.len());
        &b.children[at..(at + 1).min(b.children.len())]
    } else {
        &b.children
    }
}

fn ink(name: Option<&str>, otherwise: Ink) -> Ink {
    name.and_then(Ink::named).unwrap_or(otherwise)
}

fn content(c: &mut Canvas, b: &SolvedBox, view: &View) {
    let p = &b.props;
    let r = moved(rect_of(b), view);
    let line =
        |c: &mut Canvas, l: &Line, color: Ink, bold: bool| c.text(l.x + view.dx, l.y + view.dy, &l.text, color, bold);
    let lines = b.lines.as_deref().unwrap_or(&[]);
    match b.kind {
        NodeType::Text => {
            for l in lines {
                line(c, l, ink(p.text("color"), Ink::Ink), p.flag("bold"));
            }
        }
        NodeType::Button => {
            let disabled = p.flag("disabled");
            if disabled {
                c.fill(r, Ink::Shade);
            }
            let tone = ink(p.text("tone"), Ink::Dim);
            c.stroke(r, if disabled { Ink::Hair } else { tone }, false);
            for l in lines {
                let color = if disabled {
                    Ink::Dim
                } else {
                    ink(p.text("tone"), Ink::Ink)
                };
                line(c, l, color, false);
            }
        }
        NodeType::Slider | NodeType::Meter => {
            let (min, max, value) = (
                p.number("min").unwrap_or(0.0),
                p.number("max").unwrap_or(1.0),
                p.number("value").unwrap_or(0.0),
            );
            let part = if max > min {
                ((value - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if b.kind == NodeType::Meter {
                c.stroke(
                    Rect {
                        x: r.x,
                        y: r.y + 2.0,
                        w: r.w,
                        h: r.h - 4.0,
                    },
                    Ink::Dim,
                    false,
                );
                c.fill(
                    Rect {
                        x: r.x,
                        y: r.y + 3.0,
                        w: r.w * part,
                        h: r.h - 6.0,
                    },
                    ink(p.text("tone"), Ink::Dim),
                );
            } else {
                let middle = r.y + (r.h / 2.0).floor();
                let knob = 5.0_f64.min(r.w);
                let off = p.flag("disabled");
                let track = Rect {
                    x: r.x,
                    y: middle - 1.5,
                    w: r.w,
                    h: 3.0,
                };
                c.fill(track, Ink::Hair);
                c.fill(
                    Rect { w: r.w * part, ..track },
                    if off { Ink::Dim } else { Ink::Accent },
                );
                c.fill(
                    Rect {
                        x: r.x + (r.w - knob).max(0.0) * part,
                        y: r.y + 1.5,
                        w: knob,
                        h: r.h - 3.0,
                    },
                    if off { Ink::Dim } else { Ink::Ink },
                );
            }
        }
        NodeType::Tabs => {
            let on = view.tabs.get(&b.path).copied().unwrap_or(0);
            for (i, tab) in b.strip.as_deref().unwrap_or(&[]).iter().enumerate() {
                let area = Rect {
                    x: tab.x,
                    y: tab.y,
                    w: tab.w,
                    h: tab.h,
                };
                if i == on {
                    c.fill(moved(area, view), Ink::Shade);
                }
                line(c, &tab.label, if i == on { Ink::Ink } else { Ink::Dim }, i == on);
                if i == on {
                    c.fill(
                        Rect {
                            x: tab.x + view.dx,
                            y: tab.y + tab.h - 1.0 + view.dy,
                            w: tab.w,
                            h: 1.0,
                        },
                        Ink::Ink,
                    );
                }
            }
        }
        _ => {}
    }
}

/// The edges a `line` prop names: `true` is all four.
fn edges(v: Option<&Value>) -> Vec<&str> {
    match v {
        Some(Value::Bool(true)) => EDGES.to_vec(),
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Draws a box and what it holds. A scrolling box lets be seen only what is inside it.
pub fn paint(c: &mut Canvas, b: &SolvedBox, view: &View, clip: Option<Rect>) {
    let p = &b.props;
    let r = moved(rect_of(b), view);
    c.clip(clip);
    if let Some(background) = p.text("background").and_then(Ink::named) {
        c.fill(r, background);
    }
    content(c, b, view);
    for edge in edges(p.get("line")) {
        let along = edge == "top" || edge == "bottom";
        c.fill(
            Rect {
                x: if edge == "right" { r.x + r.w - 1.0 } else { r.x },
                y: if edge == "bottom" { r.y + r.h - 1.0 } else { r.y },
                w: if along { r.w } else { 1.0 },
                h: if along { 1.0 } else { r.h },
            },
            Ink::Hair,
        );
    }
    let inner = if p.scroll() { Some(within(r, clip)) } else { clip };
    for child in shown(b, view) {
        paint(c, child, view, inner);
    }
    if overfull(b) {
        // The bar at its start, in the gutter the solver keeps for it.
        c.clip(clip);
        let total = b.content.unwrap_or(0.0);
        let bar = Rect {
            x: r.x + r.w - SCROLLBAR,
            y: r.y,
            w: SCROLLBAR,
            h: r.h,
        };
        c.fill(bar, Ink::Shade);
        c.fill(
            Rect {
                h: r.h.min(LINE.max(r.h * r.h / total)),
                ..bar
            },
            Ink::Edge,
        );
    }
}
