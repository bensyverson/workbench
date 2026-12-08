//! A top-level param's slider as the page draws it (`[param.slider]`), the one drawing both pages share: a workbench's
//! `.params` pane (`live_bench`) and a Program's generated `params` view (`live::params`). A row is a range input that
//! travels the param's curve, a number field beside it that settles on change, and the unit; this module draws it, keeps
//! the input elements as the run moves the value, and reads what an event on either holds. What a drag writes, and where,
//! is each page's own.

use crate::nodes::Nodes;
use crate::tab_title::readable;
use bench_eval::Literal;
use wb_abi::schema::event;
use wb_run::composed::ParamCurve;
use wb_ui::controls::Curve;
use wb_ui::param_slider;

/// A slider: a param read off the checked file.
#[derive(Clone, Debug)]
pub(crate) struct Slider {
    pub name: String,
    /// The first line of its `///` doc, else its name read as words.
    pub title: String,
    /// The rest of the doc: the row's tooltip.
    pub note: Option<String>,
    /// What it measures, shown after its field.
    pub unit: Option<String>,
    /// A workbench's part whose run gives its value; empty on a Program's page.
    pub part: String,
    pub range: (f64, f64),
    pub int: bool,
    /// How its range input's travel maps to the range (`[param.curve]`).
    pub curve: Curve,
}

impl Slider {
    /// A slider of the param `name` with its `///` doc, `unit:`, `curve:` and range.
    pub fn of(
        name: &str,
        doc: Option<&str>,
        unit: Option<String>,
        curve: ParamCurve,
        range: Option<(f64, f64)>,
        int: bool,
    ) -> Slider {
        let (title, note) = split_doc(doc, name);
        Slider {
            name: name.to_owned(),
            title,
            note,
            unit,
            part: String::new(),
            range: range.unwrap_or((0.0, 1.0)),
            int,
            curve: match curve {
                ParamCurve::Linear => Curve::Linear,
                ParamCurve::Log => Curve::Log,
            },
        }
    }

    /// The literal that writes `v` as this param's value.
    pub fn literal(&self, v: f64) -> Literal {
        if self.int {
            Literal::Int(v as i64)
        } else {
            Literal::F64(v)
        }
    }

    /// The value an INPUT or CHANGE event holds, from the range input (`from_range`: a place along its curve, a drag, landing
    /// on a readable number) or the number field (what was typed), held to the range.
    pub fn value_of(&self, from_range: bool, raw: &str) -> Option<f64> {
        let v = raw.trim().parse::<f64>().ok()?;
        let (lo, hi) = self.range;
        let v = if from_range {
            param_slider::value_at(v, self.range, self.curve, self.int)
        } else if self.int {
            v.round()
        } else {
            v
        };
        Some(v.clamp(lo.min(hi), hi.max(lo)))
    }

    /// What the range input holds for `value`: its place along the curve.
    fn position(&self, value: f64) -> f64 {
        param_slider::position(value, self.range, self.curve)
    }

    /// What the elements hold for `value`: the range input's min, max, step and place; the field's text; its min and max.
    fn attrs(&self, value: f64) -> [String; 7] {
        let [slo, shi, step] = param_slider::input_attrs(self.range, self.curve, self.int);
        [
            slo,
            shi,
            step,
            number(self.position(value)),
            shown_number(value),
            number(self.range.0),
            number(self.range.1),
        ]
    }
}

/// Whether two lists of sliders draw the same rows: all but a range, which a row follows (`Slider::refresh`).
pub(crate) fn sliders_alike(a: &[Slider], b: &[Slider]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            (&x.name, &x.title, &x.note, &x.unit, x.int, x.curve)
                == (&y.name, &y.title, &y.note, &y.unit, y.int, y.curve)
        })
}

/// A row's elements, and what each was last given: its range input's min, max, step and value; what its field shows; and
/// the field's min and max (the param's own range, which a log slider's travel is not).
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawn {
    pub input: u32,
    pub field: u32,
    attrs: [String; 7],
}

impl Drawn {
    /// Whether `node` is this row's range input or its field.
    pub fn is(&self, node: u32) -> bool {
        node != 0 && (self.input == node || self.field == node)
    }

    /// The field is shown as the run holds it, whatever it was last given (a typed value the run held to its range).
    pub fn forget_field(&mut self) {
        self.attrs[4].clear();
    }
}

impl Slider {
    /// Draws the row in `pane` at `value`.
    pub fn draw(&self, nodes: &mut Nodes, pane: u32, value: f64) -> Drawn {
        let row = nodes.el(pane, "div", &[("class", "wb-row")]);
        let mut label = vec![("class", "wb-label")];
        if let Some(note) = &self.note {
            label.push(("title", note));
        }
        nodes.el_text(row, "span", &label, &self.title);
        let attrs = self.attrs(value);
        let [slo, shi, step, place, shown, lo, hi] = &attrs;
        let cell = nodes.el(row, "div", &[("class", "wb-ctl")]);
        let input = nodes.el(
            cell,
            "input",
            &[
                ("type", "range"),
                ("min", slo),
                ("max", shi),
                ("step", step),
                ("value", place),
                ("aria-label", &self.title),
                ("data-slider", &self.name),
            ],
        );
        nodes.listen(input, event::INPUT);
        nodes.listen(input, event::CHANGE_VALUE);
        // the value is a field of its own: typing settles on change, as the slider's release does
        let val = nodes.el(row, "div", &[("class", "wb-val")]);
        let field = nodes.el(
            val,
            "input",
            &[
                ("type", "number"),
                ("min", lo),
                ("max", hi),
                ("step", if self.int { "1" } else { "any" }),
                ("value", shown),
                ("aria-label", &self.title),
            ],
        );
        nodes.el_text(val, "span", &[("class", "wb-unit")], self.unit.as_deref().unwrap_or(""));
        nodes.listen(field, event::CHANGE_VALUE);
        Drawn { input, field, attrs }
    }

    /// Brings the row's elements to `value` and the range as an edit left it, patching only what differs.
    pub fn refresh(&self, nodes: &mut Nodes, drawn: &mut Drawn, value: f64) {
        if drawn.input == 0 {
            return;
        }
        let now = self.attrs(value);
        for (i, name) in ["min", "max", "step", "value"].iter().enumerate() {
            if drawn.attrs[i] != now[i] {
                nodes.attr(drawn.input, name, &now[i]);
            }
        }
        if drawn.field != 0 {
            for (i, name) in [(5, "min"), (6, "max"), (4, "value")] {
                if drawn.attrs[i] != now[i] {
                    nodes.attr(drawn.field, name, &now[i]);
                }
            }
        }
        drawn.attrs = now;
    }
}

/// A doc comment as a title and a note: its first line, and the rest (the convention of a Control or a view). With no
/// doc the title is the name read as words.
fn split_doc(doc: Option<&str>, name: &str) -> (String, Option<String>) {
    let Some(doc) = doc.map(str::trim).filter(|d| !d.is_empty()) else {
        return (readable(name), None);
    };
    match doc.split_once('\n') {
        Some((first, rest)) => (
            first.trim().to_owned(),
            Some(rest.trim().to_owned()).filter(|r| !r.is_empty()),
        ),
        None => (doc.to_owned(), None),
    }
}

/// A number as a field shows it: whole numbers plain, others to four decimals with no trailing zeros, so a long
/// fraction a drag leaves never overflows the value column.
fn shown_number(v: f64) -> String {
    if v.fract() == 0.0 || !v.is_finite() {
        return format!("{v}");
    }
    let t = format!("{v:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" || t.is_empty() {
        "0".to_owned()
    } else {
        t.to_owned()
    }
}

/// A number as the page shows it: an integer without a point, others as Rust writes them shortest.
fn number(v: f64) -> String {
    format!("{v}")
}
