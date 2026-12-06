//! The composed record: what the composition planned, as one struct with a JSON form. wb-workbench's
//! check builds it, the composed run (`crate::workbench`) reads it, `wb show --json` prints its JSON,
//! and a page reads the same text. It lives here, below both, so there is one definition.

use wb_base::Value;

/// What the page shows (`[wb.page]`).
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Part(String),
    /// A generated view, by its case's name: `controls`, `editor`...
    View(String),
    Row(Vec<(f64, Cell)>),
    Column(Vec<(f64, Cell)>),
    Tabs(Vec<Cell>),
}

/// A workbench, composed (`[wb.check]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Composed {
    pub workbench: String,
    pub parts: Vec<PartRec>,
    /// The order parts step in within an instant: a producer before its consumer, a delayed wire read
    /// from the instant before (`[wb.order]`).
    pub order: Vec<String>,
    pub wires: Vec<WireRec>,
    pub param_wires: Vec<ParamWireRec>,
    /// Every slider of the file's parts, by its `let`.
    pub params: Vec<ParamRec>,
    pub edges: Vec<EdgeRec>,
    /// The clock source: `display` or `none`.
    pub clock: String,
    pub page: Option<Cell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartRec {
    pub name: String,
    pub package: String,
    /// `demand`, `frame` or `tick <n>/<d>` (seconds).
    pub clock: String,
    pub ports: Vec<PortRec>,
    /// The frames the part's package declares and the units its ports are tagged with.
    pub frames: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PortRec {
    pub name: String,
    /// `in` or `out`.
    pub direction: &'static str,
    /// `event`, `event-each`, `value` or `value-each`.
    pub kind: &'static str,
    /// The port's type as the package writes it.
    pub ty: String,
    /// An event's `max` (or `last`) a step.
    pub max: Option<usize>,
    pub last: bool,
    /// A value input with no default, or an input per declared name.
    pub required: bool,
    /// The declared names of a port per declared name.
    pub names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QueueRec {
    /// The most records that can wait when the consumer steps.
    pub bound: usize,
    /// What the consumer takes a step.
    pub max: usize,
    /// How many producer steps can fall between two consumer steps.
    pub steps: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConvRec {
    pub field: String,
    /// `quantity`, `point` or `vector`.
    pub kind: String,
    pub rate: bool,
    pub from: String,
    pub to: String,
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WireRec {
    pub from: String,
    pub to: String,
    /// `event` or `value`.
    pub kind: &'static str,
    pub from_type: String,
    pub to_type: String,
    pub delay: bool,
    pub overflow: Option<String>,
    /// Producer field and the consumer field it arrives as.
    pub renames: Vec<(String, String)>,
    /// The consumer fields a constant gives (`.set`).
    pub sets: Vec<SetRec>,
    pub conversions: Vec<ConvRec>,
    pub queue: Option<QueueRec>,
}

/// A wire constant: the consumer's field, the constant as Bench prints it, and its JSON form (bench-rt's,
/// in the field's type), which the composed run gives each value or record it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct SetRec {
    pub field: String,
    pub text: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamWireRec {
    pub from: String,
    pub param: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParamRec {
    pub name: String,
    /// `f64` or `int`.
    pub kind: &'static str,
    /// The parts whose chains hold it.
    pub read_by: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeRec {
    pub from: String,
    pub to: String,
    pub scale: Vec<f64>,
    pub offset: Vec<f64>,
}

fn s(x: &str) -> Value {
    Value::string(x)
}
fn n(x: usize) -> Value {
    Value::Number(x as f64)
}
fn strs(xs: &[String]) -> Value {
    Value::Array(xs.iter().map(|x| s(x)).collect())
}
fn nums(xs: &[f64]) -> Value {
    Value::Array(xs.iter().map(|x| Value::Number(*x)).collect())
}
fn pairs(xs: &[(String, String)]) -> Value {
    Value::Array(xs.iter().map(|(a, b)| Value::Array(vec![s(a), s(b)])).collect())
}
fn opt(x: &Option<String>) -> Value {
    x.as_deref().map_or(Value::Null, s)
}

fn cell(c: &Cell) -> Value {
    let items = |xs: &[(f64, Cell)]| {
        Value::Array(
            xs.iter()
                .map(|(w, c)| Value::Array(vec![Value::Number(*w), cell(c)]))
                .collect(),
        )
    };
    match c {
        Cell::Part(p) => Value::object([("part", s(p))]),
        Cell::View(v) => Value::object([("view", s(v))]),
        Cell::Row(xs) => Value::object([("row", items(xs))]),
        Cell::Column(xs) => Value::object([("column", items(xs))]),
        Cell::Tabs(xs) => Value::object([("tabs", Value::Array(xs.iter().map(cell).collect()))]),
    }
}

impl Composed {
    pub fn to_json(&self) -> Value {
        let ports = |ps: &[PortRec]| {
            Value::Array(
                ps.iter()
                    .map(|p| {
                        Value::object([
                            ("name", s(&p.name)),
                            ("direction", s(p.direction)),
                            ("kind", s(p.kind)),
                            ("type", s(&p.ty)),
                            ("max", p.max.map_or(Value::Null, n)),
                            ("last", Value::Bool(p.last)),
                            ("required", Value::Bool(p.required)),
                            ("names", strs(&p.names)),
                        ])
                    })
                    .collect(),
            )
        };
        Value::object([
            ("format", s("wb-composed")),
            ("workbench", s(&self.workbench)),
            (
                "parts",
                Value::Array(
                    self.parts
                        .iter()
                        .map(|p| {
                            Value::object([
                                ("name", s(&p.name)),
                                ("package", s(&p.package)),
                                ("clock", s(&p.clock)),
                                ("ports", ports(&p.ports)),
                                ("frames", strs(&p.frames)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("order", strs(&self.order)),
            (
                "wires",
                Value::Array(
                    self.wires
                        .iter()
                        .map(|w| {
                            Value::object([
                                ("from", s(&w.from)),
                                ("to", s(&w.to)),
                                ("kind", s(w.kind)),
                                ("fromType", s(&w.from_type)),
                                ("toType", s(&w.to_type)),
                                ("delay", Value::Bool(w.delay)),
                                ("overflow", opt(&w.overflow)),
                                ("renames", pairs(&w.renames)),
                                (
                                    "sets",
                                    Value::Array(
                                        w.sets
                                            .iter()
                                            .map(|x| {
                                                Value::object([
                                                    ("field", s(&x.field)),
                                                    ("text", s(&x.text)),
                                                    ("value", x.value.clone()),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                                (
                                    "conversions",
                                    Value::Array(
                                        w.conversions
                                            .iter()
                                            .map(|c| {
                                                Value::object([
                                                    ("field", s(&c.field)),
                                                    ("kind", s(&c.kind)),
                                                    ("rate", Value::Bool(c.rate)),
                                                    ("from", s(&c.from)),
                                                    ("to", s(&c.to)),
                                                    ("scale", nums(&c.scale)),
                                                    ("offset", nums(&c.offset)),
                                                    ("text", s(&c.text)),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                                (
                                    "queue",
                                    w.queue.as_ref().map_or(Value::Null, |q| {
                                        Value::object([("bound", n(q.bound)), ("max", n(q.max)), ("steps", n(q.steps))])
                                    }),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "paramWires",
                Value::Array(
                    self.param_wires
                        .iter()
                        .map(|w| Value::object([("from", s(&w.from)), ("param", s(&w.param))]))
                        .collect(),
                ),
            ),
            (
                "params",
                Value::Array(
                    self.params
                        .iter()
                        .map(|p| {
                            Value::object([("name", s(&p.name)), ("kind", s(p.kind)), ("readBy", strs(&p.read_by))])
                        })
                        .collect(),
                ),
            ),
            (
                "edges",
                Value::Array(
                    self.edges
                        .iter()
                        .map(|e| {
                            Value::object([
                                ("from", s(&e.from)),
                                ("to", s(&e.to)),
                                ("scale", nums(&e.scale)),
                                ("offset", nums(&e.offset)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("clock", s(&self.clock)),
            ("page", self.page.as_ref().map_or(Value::Null, cell)),
        ])
    }

    /// The JSON form, one value per line, indented: what the goldens hold and `wb show --json` prints.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        pretty(&self.to_json(), 0, &mut out);
        out.push('\n');
        out
    }
}

fn pretty(v: &Value, depth: usize, out: &mut String) {
    let pad = |d: usize| "  ".repeat(d);
    match v {
        Value::Array(xs) if xs.is_empty() => out.push_str("[]"),
        Value::Object(o) if o.is_empty() => out.push_str("{}"),
        Value::Array(xs) if xs.iter().all(|x| !matches!(x, Value::Array(_) | Value::Object(_))) => {
            out.push('[');
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                pretty(x, depth, out);
            }
            out.push(']');
        }
        Value::Array(xs) => {
            out.push_str("[\n");
            for (i, x) in xs.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                pretty(x, depth + 1, out);
                out.push_str(if i + 1 < xs.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        Value::Object(o) => {
            out.push_str("{\n");
            let len = o.len();
            for (i, (k, x)) in o.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&wb_base::canonical(&Value::string(k.as_str())));
                out.push_str(": ");
                pretty(x, depth + 1, out);
                out.push_str(if i + 1 < len { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        other => out.push_str(&wb_base::canonical(other)),
    }
}
