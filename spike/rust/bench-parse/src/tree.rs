// A dynamic syntax tree (type name, range, ordered props) that mirrors the JS
// parser's plain objects, so the port stays line-for-line. A typed enum AST
// would be the production shape; this is a spike. `loc` is computed when the
// tree is written out, not per node.

use std::fmt::Write;

pub struct LineTable {
    starts: Vec<usize>,
}

impl LineTable {
    pub fn new(src: &[u16]) -> Self {
        let mut starts = vec![0];
        for (i, &c) in src.iter().enumerate() {
            if c == 10 {
                starts.push(i + 1);
            }
        }
        LineTable { starts }
    }

    /// Line from 1, column from 0.
    pub fn at(&self, offset: usize) -> (usize, usize) {
        let (mut lo, mut hi) = (0, self.starts.len() - 1);
        while lo < hi {
            let mid = (lo + hi + 1) >> 1;
            if self.starts[mid] <= offset {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        (lo + 1, offset - self.starts[lo])
    }
}

pub enum V {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Node(Box<Node>),
    List(Vec<V>),
    Obj(Vec<(&'static str, V)>),
    Range(usize, usize),
}

pub struct Node {
    pub ty: &'static str,
    pub start: usize,
    pub end: usize,
    pub props: Vec<(&'static str, V)>,
}

impl Node {
    pub fn str_prop(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| *k == key).and_then(|(_, v)| match v {
            V::Str(s) => Some(s.as_str()),
            _ => None,
        })
    }
}

impl From<Node> for V {
    fn from(n: Node) -> V {
        V::Node(Box::new(n))
    }
}
impl From<String> for V {
    fn from(s: String) -> V {
        V::Str(s)
    }
}
impl From<&str> for V {
    fn from(s: &str) -> V {
        V::Str(s.to_string())
    }
}
impl From<bool> for V {
    fn from(b: bool) -> V {
        V::Bool(b)
    }
}
impl From<f64> for V {
    fn from(n: f64) -> V {
        V::Num(n)
    }
}
impl From<Option<Node>> for V {
    fn from(n: Option<Node>) -> V {
        n.map_or(V::Null, V::from)
    }
}
impl From<Option<String>> for V {
    fn from(n: Option<String>) -> V {
        n.map_or(V::Null, V::Str)
    }
}
impl From<Option<Vec<Node>>> for V {
    fn from(n: Option<Vec<Node>>) -> V {
        n.map_or(V::Null, V::from)
    }
}
impl From<Vec<Node>> for V {
    fn from(n: Vec<Node>) -> V {
        V::List(n.into_iter().map(V::from).collect())
    }
}

pub struct Diag {
    pub code: &'static str,
    pub message: String,
    pub tip: String,
    pub start: usize,
    pub end: usize,
    pub edits: Option<Vec<(usize, usize, String)>>,
}

// ---- JSON out ----

pub fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_num(out: &mut String, n: f64) {
    if !n.is_finite() {
        out.push_str("null");
    } else if n == 0.0 {
        out.push('0');
    } else {
        let _ = write!(out, "{}", n);
    }
}

fn json_loc(out: &mut String, lines: &LineTable, start: usize, end: usize) {
    let (sl, sc) = lines.at(start);
    let (el, ec) = lines.at(end);
    let _ = write!(
        out,
        "\"loc\":{{\"start\":{{\"line\":{},\"column\":{}}},\"end\":{{\"line\":{},\"column\":{}}}}}",
        sl, sc, el, ec
    );
}

fn json_value(out: &mut String, lines: &LineTable, v: &V) {
    match v {
        V::Null => out.push_str("null"),
        V::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        V::Num(n) => json_num(out, *n),
        V::Str(s) => json_str(out, s),
        V::Node(n) => json_node(out, lines, n),
        V::List(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_value(out, lines, x);
            }
            out.push(']');
        }
        V::Obj(props) => {
            out.push('{');
            for (i, (k, x)) in props.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_str(out, k);
                out.push(':');
                json_value(out, lines, x);
            }
            out.push('}');
        }
        V::Range(a, b) => {
            let _ = write!(out, "[{},{}]", a, b);
        }
    }
}

pub fn json_node(out: &mut String, lines: &LineTable, n: &Node) {
    out.push_str("{\"type\":");
    json_str(out, n.ty);
    let _ = write!(out, ",\"range\":[{},{}],", n.start, n.end);
    json_loc(out, lines, n.start, n.end);
    for (k, v) in &n.props {
        out.push(',');
        json_str(out, k);
        out.push(':');
        json_value(out, lines, v);
    }
    out.push('}');
}

pub fn json_diag(out: &mut String, lines: &LineTable, d: &Diag) {
    out.push_str("{\"code\":");
    json_str(out, d.code);
    out.push_str(",\"severity\":\"error\",\"message\":");
    json_str(out, &d.message);
    out.push_str(",\"tip\":");
    json_str(out, &d.tip);
    out.push(',');
    json_loc(out, lines, d.start, d.end);
    let _ = write!(out, ",\"range\":[{},{}]", d.start, d.end);
    if let Some(edits) = &d.edits {
        out.push_str(",\"edits\":[");
        for (i, (a, b, t)) in edits.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"range\":[{},{}],\"text\":", a, b);
            json_str(out, t);
            out.push('}');
        }
        out.push(']');
    }
    out.push('}');
}
