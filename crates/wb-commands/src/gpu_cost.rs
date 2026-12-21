//! `wb gpu`'s cost line: [`bench_gpu::estimate`] with its spans as the files and lines the author wrote.

use bench_check::Checked;
use bench_gpu::{Cost, Module, estimate};
use bench_ir::SrcSpan;
use wb_base::Value;

/// A surface's estimate, its loops named as `<file>:<line>`.
pub(crate) struct CostAt {
    cost: Cost,
    heaviest: Option<(String, usize)>,
    unbounded: Vec<(String, usize)>,
    /// An accumulating surface's shader runs once for each pass.
    per_pass: bool,
}

/// The estimate of `m`, whose file 0 is shown as `target`.
pub(crate) fn cost_at(c: &Checked, target: &str, m: &Module, per_pass: bool) -> CostAt {
    let cost = estimate(m);
    let at = |span: SrcSpan| {
        let file = c.files.get(span.file.0 as usize);
        let line = file
            .and_then(|f| f.text.get(..span.range.start))
            .map_or(0, |head| head.matches('\n').count() + 1);
        let name = match file {
            Some(f) if span.file.0 != 0 => f.path.to_string(),
            _ => target.to_string(),
        };
        (name, line)
    };
    CostAt {
        heaviest: cost.heaviest.map(|h| at(h.span)),
        unbounded: cost.unbounded.iter().map(|s| at(*s)).collect(),
        cost,
        per_pass,
    }
}

impl CostAt {
    pub(crate) fn show(&self) -> String {
        let per = if self.per_pass { "pixel per pass" } else { "pixel" };
        let mut s = format!(
            "cost (static, worst case): {} operations per {per}",
            self.cost.per_pixel
        );
        if let (Some(h), Some((file, line))) = (self.cost.heaviest, &self.heaviest) {
            s.push_str(&format!(
                "; heaviest loop {file}:{line}, {} iterations per {per}, {} operations",
                h.iterations, h.operations
            ));
        }
        s.push('\n');
        if self.cost.cut_short {
            s.push_str(
                "  the estimate was cut short: too many different calls to follow, so some loop bounds are not used\n",
            );
        }
        if let Some((file, line)) = self.unbounded.first() {
            s.push_str(&format!(
                "  {} loop{} with no static trip bound, counted once (first {file}:{line}): the true cost is higher\n",
                self.unbounded.len(),
                if self.unbounded.len() == 1 { "" } else { "s" }
            ));
        }
        s
    }

    pub(crate) fn json(&self) -> Value {
        let place = |(file, line): &(String, usize)| {
            vec![
                ("file", Value::string(file.clone())),
                ("line", Value::Number(*line as f64)),
            ]
        };
        let heaviest = match (self.cost.heaviest, &self.heaviest) {
            (Some(h), Some(at)) => {
                let mut fields = place(at);
                fields.push(("iterations", Value::Number(h.iterations as f64)));
                fields.push(("operations", Value::Number(h.operations as f64)));
                Value::object(fields)
            }
            _ => Value::Null,
        };
        Value::object([
            ("operations", Value::Number(self.cost.per_pixel as f64)),
            ("heaviest", heaviest),
            ("cutShort", Value::Bool(self.cost.cut_short)),
            (
                "unbounded",
                Value::Array(self.unbounded.iter().map(|at| Value::object(place(at))).collect()),
            ),
        ])
    }
}
