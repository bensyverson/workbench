//! The kit's pieces: small components written with the nodes alone.

use crate::node::{Child, Node};
use crate::ui::{self, props};
use crate::values::{Size, num};
use wb_base::Value;

/// What a field's value or a table's cell may be: a node is placed as it is, `Null` leaves its place empty, and the
/// rest is written as a text.
#[derive(Clone, Debug)]
pub enum Content {
    Text(String),
    Number(f64),
    Bool(bool),
    Node(Node),
    Null,
}

impl From<&str> for Content {
    fn from(s: &str) -> Content {
        Content::Text(s.into())
    }
}

impl From<f64> for Content {
    fn from(n: f64) -> Content {
        Content::Number(n)
    }
}

impl From<Node> for Content {
    fn from(n: Node) -> Content {
        Content::Node(n)
    }
}

impl Content {
    fn shown(&self) -> Option<String> {
        match self {
            Content::Text(s) => Some(s.clone()),
            Content::Number(n) => Some(num(*n)),
            Content::Bool(b) => Some(b.to_string()),
            Content::Node(_) | Content::Null => None,
        }
    }
}

/// One column of a table. `max_lines` says a cut of its strings is meant, after that many lines.
#[derive(Clone, Debug)]
pub struct Column {
    pub label: String,
    pub width: Size,
    pub align: Option<String>,
    pub max_lines: Option<usize>,
}

/// One row of a table: one cell for each column, and the gridRow's own props (`key`, `send`, `background`).
#[derive(Clone, Debug)]
pub struct Row {
    pub cells: Vec<Content>,
    pub props: Option<Value>,
}

fn s(v: &str) -> Value {
    Value::string(v)
}

fn flag() -> Value {
    Value::Bool(true)
}

/// A bold title over a line, with an optional note at the other end; no note, or `""`, is none.
pub fn heading(title: &str, note: Option<&str>) -> Node {
    let note = note
        .filter(|n| !n.is_empty())
        .map(|n| ui::text(n, Some(&props([("color", s("dim"))]))));
    ui::row(
        Some(&props([
            ("gap", Value::Number(8.0)),
            ("pad", Value::Array(vec![Value::Number(2.0), Value::Number(0.0)])),
            ("line", s("bottom")),
        ])),
        vec![
            ui::text(title, Some(&props([("bold", flag()), ("width", s("fill"))]))).into(),
            note.into(),
        ],
    )
}

/// A short outlined word; `tone` is the color it takes, `dim` with none.
pub fn badge(label: &str, tone: Option<&str>) -> Node {
    ui::row(
        Some(&props([
            ("width", s("fit")),
            ("pad", Value::Array(vec![Value::Number(0.0), Value::Number(4.0)])),
            ("line", flag()),
        ])),
        vec![
            ui::text(
                label,
                Some(&props([("bold", flag()), ("color", s(tone.unwrap_or("dim")))])),
            )
            .into(),
        ],
    )
}

fn content_child(value: Content, text_props: Value) -> Child {
    match value {
        Content::Node(n) => Child::Node(n),
        Content::Null => Child::Null,
        other => Child::Node(ui::text(&other.shown().unwrap_or_default(), Some(&text_props))),
    }
}

/// A label, and a value at the other end; `extra` are the row's props: `key`, `send`, `background`.
pub fn field(label: &str, value: Content, extra: Option<&Value>) -> Node {
    let mut row = wb_base::OrderedMap::new();
    row.insert("gap".to_string(), Value::Number(8.0));
    row.insert("justifyContent".to_string(), s("space_between"));
    if let Some(Value::Object(more)) = extra {
        for (k, v) in more.iter() {
            row.insert(k.clone(), v.clone());
        }
    }
    ui::row(
        Some(&Value::Object(row)),
        vec![
            ui::text(label, Some(&props([("color", s("dim"))]))).into(),
            content_child(value, props([("width", s("fill")), ("align", s("end"))])),
        ],
    )
}

/// What a list shows with nothing in it.
pub fn empty(message: &str) -> Node {
    ui::col(
        Some(&props([("pad", Value::Number(8.0))])),
        vec![
            ui::text(
                message,
                Some(&props([
                    ("color", s("dim")),
                    ("wrap", flag()),
                    ("width", s("fill")),
                    ("align", s("center")),
                ])),
            )
            .into(),
        ],
    )
}

pub const NOTHING: &str = "Nothing here.";

/// Items top to bottom in a box that scrolls; it scrolls only where every box around it has a height of its own.
pub fn list<T>(items: &[T], mut item: impl FnMut(&T, usize) -> Child, message: Option<&str>, gap: Option<f64>) -> Node {
    if items.is_empty() {
        return empty(message.unwrap_or(NOTHING));
    }
    let children = items.iter().enumerate().map(|(i, each)| item(each, i)).collect();
    ui::col(
        Some(&props([
            ("height", s("fill")),
            ("scroll", flag()),
            ("gap", Value::Number(gap.unwrap_or(4.0))),
        ])),
        children,
    )
}

/// Columns that line up, under a header that stays while the rows scroll.
pub fn table<T>(columns: &[Column], items: &[T], mut row: impl FnMut(&T, usize) -> Row, message: Option<&str>) -> Node {
    if items.is_empty() {
        return empty(message.unwrap_or(NOTHING));
    }
    let cell = |value: Content, column: Option<&Column>| {
        let mut p = vec![("width", s("fill"))];
        if let Some(a) = column.and_then(|c| c.align.as_deref()) {
            p.push(("align", s(a)));
        }
        let lines = column.and_then(|c| c.max_lines);
        if let Some(n) = lines {
            p.push(("maxLines", Value::Number(n as f64)));
        }
        if lines.is_some_and(|n| n > 1) {
            p.push(("wrap", flag()));
        }
        content_child(value, Value::object(p.into_iter().map(|(k, v)| (k.to_string(), v))))
    };
    let header: Vec<Child> = columns
        .iter()
        .map(|c| {
            let mut p = vec![("width", s("fill"))];
            if let Some(a) = &c.align {
                p.push(("align", s(a)));
            }
            p.push(("color", s("dim")));
            Child::Node(ui::text(
                &c.label,
                Some(&Value::object(p.into_iter().map(|(k, v)| (k.to_string(), v)))),
            ))
        })
        .collect();
    let mut rows = vec![Child::Node(ui::grid_row(
        Some(&props([("header", flag()), ("line", s("bottom"))])),
        header,
    ))];
    for (i, each) in items.iter().enumerate() {
        let made = row(each, i);
        // A cell past the last column is for the grid to refuse.
        let cells = made
            .cells
            .into_iter()
            .enumerate()
            .map(|(at, v)| cell(v, columns.get(at)))
            .collect();
        rows.push(Child::Node(ui::grid_row(made.props.as_ref(), cells)));
    }
    let widths = Value::Array(columns.iter().map(|c| c.width.to_value()).collect());
    let grid = ui::grid(
        Some(&props([
            ("columns", widths),
            ("gap", Value::Number(6.0)),
            ("pad", Value::Array(vec![Value::Number(0.0), Value::Number(4.0)])),
        ])),
        rows,
    );
    ui::col(
        Some(&props([("height", s("fill")), ("scroll", flag())])),
        vec![grid.into()],
    )
}
