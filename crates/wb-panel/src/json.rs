//! A solved panel as plain data, in the shape the retired JS panel module's `solve` and `inspect` return it: what a page draws and what
//! a golden compares.

use crate::node::NodeType;
use crate::solve::{Diagnostic, Inspected, Line, Problem, Solved, SolvedBox, TabLabel};
use crate::ui::SendSite;
use wb_base::Value;

/// A number as the data holds it: `-0` is `0`.
fn n(x: f64) -> Value {
    Value::Number(x + 0.0)
}

fn s(x: &str) -> Value {
    Value::string(x)
}

impl Line {
    pub fn to_value(&self) -> Value {
        Value::object([
            ("text", s(&self.text)),
            ("x", n(self.x)),
            ("y", n(self.y)),
            ("w", n(self.w)),
        ])
    }
}

impl TabLabel {
    pub fn to_value(&self) -> Value {
        Value::object([
            ("x", n(self.x)),
            ("y", n(self.y)),
            ("w", n(self.w)),
            ("h", n(self.h)),
            ("label", self.label.to_value()),
        ])
    }
}

impl SolvedBox {
    pub fn to_value(&self) -> Value {
        let mut m = vec![
            ("type", s(self.kind.as_str())),
            ("path", s(&self.path)),
            ("x", n(self.x)),
            ("y", n(self.y)),
            ("w", n(self.w)),
            ("h", n(self.h)),
            ("props", Value::object(self.props.iter().map(|(k, v)| (k, v.clone())))),
            (
                "children",
                Value::Array(self.children.iter().map(SolvedBox::to_value).collect()),
            ),
        ];
        if let Some(col) = self.col {
            m.push(("col", n(col as f64)));
        }
        if let Some(text) = &self.text {
            m.push(("text", s(text)));
        }
        if let Some(lines) = &self.lines {
            m.push(("lines", Value::Array(lines.iter().map(Line::to_value).collect())));
        }
        if let Some(strip) = &self.strip {
            m.push(("strip", Value::Array(strip.iter().map(TabLabel::to_value).collect())));
        }
        if let Some(columns) = &self.columns {
            m.push(("columns", Value::Array(columns.iter().map(|c| n(*c)).collect())));
        }
        if let Some(content) = self.content {
            m.push(("content", n(content)));
        }
        Value::object(m)
    }
}

impl Diagnostic {
    pub fn to_value(&self) -> Value {
        Value::object([
            ("code", s(&self.code)),
            ("message", s(&self.message)),
            ("fix", s(&self.fix)),
            ("severity", s("error")),
            ("path", s(&self.path)),
        ])
    }
}

impl Solved {
    pub fn to_value(&self) -> Value {
        Value::object([
            (
                "cell",
                Value::object([("width", n(self.width)), ("height", n(self.height))]),
            ),
            ("root", self.root.to_value()),
            (
                "diagnostics",
                Value::Array(self.diagnostics.iter().map(Diagnostic::to_value).collect()),
            ),
        ])
    }
}

impl Problem {
    pub fn to_value(&self) -> Value {
        let mut m = vec![("number", n(self.number as f64)), ("kind", s(self.kind.as_str()))];
        if let Some(axis) = self.axis {
            m.push(("axis", s(axis.as_str())));
        }
        m.push(("path", s(&self.path)));
        m.push(("paths", Value::Array(self.paths.iter().map(|p| s(p)).collect())));
        m.push(("detail", s(&self.detail)));
        m.push(("fix", s(&self.fix)));
        m.push(("unseen", Value::Bool(self.unseen)));
        Value::object(m)
    }
}

impl Inspected {
    pub fn to_value(&self) -> Value {
        let Value::Object(mut m) = self.solved.to_value() else {
            unreachable!("a solved panel is an object")
        };
        m.insert(
            "problems".into(),
            Value::Array(self.problems.iter().map(Problem::to_value).collect()),
        );
        Value::Object(m)
    }
}

impl SendSite {
    pub fn to_value(&self) -> Value {
        let mut m = vec![
            ("path", s(&self.path)),
            ("type", s(self.kind.as_str())),
            ("send", self.send.clone()),
            ("disabled", Value::Bool(self.disabled)),
        ];
        if let (NodeType::Slider, Some((min, max, step))) = (self.kind, self.range) {
            let mut range = vec![("min", n(min)), ("max", n(max))];
            if let Some(step) = step {
                range.push(("step", n(step)));
            }
            m.push(("range", Value::object(range)));
        }
        Value::object(m)
    }
}
