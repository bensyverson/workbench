//! The parity comparison: a GPU's readback held to the IR interpreter's reference pixels.
//!
//! The figure is one kit constant, [`TOLERANCE`], per color component; alpha must read back exactly 1.
//! A case may override the figure only with a stated reason ([`Figure::overridden`]). The worst
//! difference is reported with its param set and pixel, and with where its color came from: the
//! `return` the interpreter took, found in the Bench text and, through the line map, in the GLSL.
//!
//! Pixels are numbered as GL reads them back: row `y` counts from the bottom, `x` from the left, and a
//! set's pixels follow one another in that order. The crate does not run either side; a host hands in
//! the reference ([`Reference`]) and the floats the GPU gave back.

use crate::glsl::{Glsl, LineOrigin};
use bench_ir::SrcSpan;
use std::fmt;

/// The kit's figure for GLSL against the interpreter: the largest difference, per color component, that
/// counts as agreement. Measured in M2 (`project/2026-11-23-m2-findings.md`); a driver's `sin`, `exp` and
/// the rest are held to it, not to Bench's bits.
pub const TOLERANCE: f32 = 1e-3;

/// The figure a comparison holds the colors to, and why it is not the kit's when it is not.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    tolerance: f32,
    reason: Option<String>,
}

/// Why an override was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum FigureRefused {
    /// An override with no reason (or only blanks) stated.
    NoReason,
    /// A figure that is not a positive, finite number.
    NotAFigure(f32),
}

impl fmt::Display for FigureRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FigureRefused::NoReason => write!(
                f,
                "a figure other than the kit's {TOLERANCE} needs a stated reason; say why this case cannot meet it"
            ),
            FigureRefused::NotAFigure(x) => write!(f, "`{x}` is not a figure: give a positive, finite number"),
        }
    }
}

impl Figure {
    /// The kit's figure.
    pub fn kit() -> Figure {
        Figure {
            tolerance: TOLERANCE,
            reason: None,
        }
    }

    /// A case's own figure, with the reason it needs one. Alpha stays exact whatever the figure.
    pub fn overridden(tolerance: f32, reason: &str) -> Result<Figure, FigureRefused> {
        if !(tolerance.is_finite() && tolerance > 0.0) {
            return Err(FigureRefused::NotAFigure(tolerance));
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(FigureRefused::NoReason);
        }
        Ok(Figure {
            tolerance,
            reason: Some(reason.to_string()),
        })
    }

    pub fn tolerance(&self) -> f32 {
        self.tolerance
    }

    /// The stated reason of an override; `None` for the kit's figure.
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

/// The `return` that produced a reference pixel: the function it is in and its Bench span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorFrom {
    pub func: String,
    pub span: SrcSpan,
}

/// One param set's reference pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct RefSet {
    /// What names the set in a report (`angle=2.4 cx=75`).
    pub label: String,
    /// `width * height` colors, rows from the bottom.
    pub pixels: Vec<[f32; 4]>,
    /// Per pixel, an index into [`Reference::froms`]; `None` where the interpreter's return is not known.
    pub from: Vec<Option<usize>>,
}

/// What the interpreter says each pixel is, over every param set of a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub width: u32,
    pub height: u32,
    pub sets: Vec<RefSet>,
    pub froms: Vec<ColorFrom>,
}

/// A readback whose length is not the reference's, or a reference set that does not fill its grid (so some pixel
/// would go unchecked or past the readback).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeError {
    pub want: usize,
    pub got: usize,
    /// The reference set that is the wrong size; `None` when it is the readback.
    pub set: Option<usize>,
}

impl fmt::Display for ShapeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.set {
            None => write!(
                f,
                "the readback holds {} floats, but the reference's sets and grid need {} (RGBA32F per pixel, every set in order)",
                self.got, self.want
            ),
            Some(s) => write!(
                f,
                "the reference's set {s} holds {} pixels, but its grid needs {}",
                self.got, self.want
            ),
        }
    }
}

/// Where a pixel's color came from, in the Bench text and in the GLSL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub func: String,
    pub span: SrcSpan,
    /// 1-based GLSL lines that carry the span, through the line map.
    pub lines: Vec<usize>,
}

/// One pixel's miss.
#[derive(Clone, Debug, PartialEq)]
pub struct Worst {
    pub set: usize,
    pub label: String,
    pub x: u32,
    pub y: u32,
    /// 0 to 3: red, green, blue, alpha.
    pub component: usize,
    pub want: [f32; 4],
    pub got: [f32; 4],
    /// The component's absolute difference; infinity for a NaN or infinite read.
    pub diff: f32,
    pub from: Option<Located>,
}

/// One param set's result.
#[derive(Clone, Debug, PartialEq)]
pub struct SetReport {
    pub label: String,
    pub worst_diff: f32,
    /// Pixels with a color component past the figure.
    pub over: usize,
    /// Pixels whose alpha did not read exactly 1.
    pub alpha_misses: usize,
}

/// The comparison of a readback with its reference.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub figure: Figure,
    pub width: u32,
    pub height: u32,
    pub sets: Vec<SetReport>,
    /// The color component with the largest difference over every set; `None` when no pixel was compared, which is not a pass.
    pub worst: Option<Worst>,
    /// The first pixel whose alpha was not exactly 1.
    pub alpha: Option<Worst>,
}

impl Report {
    /// Every color within the figure and every alpha exactly 1.
    pub fn ok(&self) -> bool {
        // no worst means no pixel was compared (an empty grid or no set), which agrees with nothing
        self.alpha.is_none() && self.worst.as_ref().is_some_and(|w| w.diff <= self.figure.tolerance)
    }

    /// The report as text. `files` gives a file's name and text by its id, to point into the Bench text; a file it does
    /// not know is named by its span.
    pub fn show(&self, files: &dyn Fn(u32) -> Option<(String, String)>) -> String {
        let mut out = String::new();
        let verdict = if self.ok() { "ok" } else { "FAIL" };
        let sets = self.sets.len();
        out.push_str(&format!(
            "parity {verdict}: {sets} set{} of {}x{}\n",
            if sets == 1 { "" } else { "s" },
            self.width,
            self.height
        ));
        match self.figure.reason() {
            None => out.push_str(&format!(
                "  kit figure {} per component, alpha exactly 1\n",
                self.figure.tolerance()
            )),
            Some(why) => out.push_str(&format!(
                "  figure overridden to {} because {why}; alpha exactly 1\n",
                self.figure.tolerance()
            )),
        }
        for s in &self.sets {
            out.push_str(&format!(
                "  set {}: worst {:.6}, {} over, {} alpha\n",
                s.label, s.worst_diff, s.over, s.alpha_misses
            ));
        }
        if let Some(w) = &self.worst {
            out.push_str(&worst_text("worst", w, files));
        }
        if let Some(a) = &self.alpha {
            out.push_str(&worst_text("first alpha miss", a, files));
        }
        out
    }
}

fn name_of(component: usize) -> &'static str {
    ["red", "green", "blue", "alpha"][component.min(3)]
}

fn worst_text(what: &str, w: &Worst, files: &dyn Fn(u32) -> Option<(String, String)>) -> String {
    let mut s = format!(
        "{what} {:.6} at set {} ({}) pixel ({}, {}) {}: want {}, got {}\n",
        w.diff,
        w.set,
        w.label,
        w.x,
        w.y,
        name_of(w.component),
        w.want[w.component],
        w.got[w.component]
    );
    s.push_str(&format!("  want {:?}\n  got  {:?}\n", w.want, w.got));
    match &w.from {
        None => s.push_str("  its color's source is not known\n"),
        Some(from) => {
            s.push_str(&format!("  its color is the `return` in `{}` at ", from.func));
            match files(from.span.file.0) {
                Some((name, text)) => {
                    let (line, col) = line_col(&text, from.span.range.start);
                    let shown = text.get(from.span.range.start..from.span.range.end).unwrap_or("");
                    s.push_str(&format!("{name}:{line}:{col}  {shown}\n"));
                }
                None => s.push_str(&format!("{}\n", from.span)),
            }
            if from.lines.is_empty() {
                s.push_str("  no GLSL line carries it\n");
            } else {
                let list: Vec<String> = from.lines.iter().map(usize::to_string).collect();
                s.push_str(&format!(
                    "  GLSL {} {}\n",
                    if list.len() == 1 { "line" } else { "lines" },
                    list.join(", ")
                ));
            }
        }
    }
    s
}

/// 1-based line and column (in characters) of a byte offset.
fn line_col(text: &str, at: usize) -> (usize, usize) {
    let head = text.get(..at).unwrap_or(text);
    let line = head.matches('\n').count() + 1;
    let col = head.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, col)
}

/// The 1-based GLSL lines that come from `span`: the ones that carry exactly it, else the ones whose span holds it.
pub fn lines_of(glsl: &Glsl, span: SrcSpan) -> Vec<usize> {
    let sources = |keep: &dyn Fn(SrcSpan) -> bool| -> Vec<usize> {
        glsl.lines
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                LineOrigin::Source { span: s, .. } if keep(*s) => Some(i + 1),
                _ => None,
            })
            .collect()
    };
    let exact = sources(&|s| s == span);
    if !exact.is_empty() {
        return exact;
    }
    sources(&|s| s.file == span.file && s.range.start <= span.range.start && span.range.end <= s.range.end)
}

/// A color component's miss: infinity for anything that is not a number.
fn miss(want: f32, got: f32) -> f32 {
    let d = (want - got).abs();
    if d.is_nan() { f32::INFINITY } else { d }
}

/// Holds `readback` (RGBA32F per pixel, every set of `reference` in order) to `reference` by `figure`.
pub fn compare(reference: &Reference, readback: &[f32], glsl: &Glsl, figure: &Figure) -> Result<Report, ShapeError> {
    let per_set = reference.width as usize * reference.height as usize * 4;
    let pixels = reference.width as usize * reference.height as usize;
    if let Some((i, s)) = reference
        .sets
        .iter()
        .enumerate()
        .find(|(_, s)| s.pixels.len() != pixels)
    {
        return Err(ShapeError {
            want: pixels,
            got: s.pixels.len(),
            set: Some(i),
        });
    }
    let want = per_set * reference.sets.len();
    if readback.len() != want {
        return Err(ShapeError {
            want,
            got: readback.len(),
            set: None,
        });
    }
    let miss_at = |set: usize, i: usize, component: usize, diff: f32| {
        let s = &reference.sets[set];
        let got = &readback[set * per_set + i * 4..set * per_set + i * 4 + 4];
        let from = s
            .from
            .get(i)
            .copied()
            .flatten()
            .and_then(|f| reference.froms.get(f))
            .map(|f| Located {
                func: f.func.clone(),
                span: f.span,
                lines: lines_of(glsl, f.span),
            });
        Worst {
            set,
            label: s.label.clone(),
            x: (i % reference.width as usize) as u32,
            y: (i / reference.width as usize) as u32,
            component,
            want: s.pixels[i],
            got: [got[0], got[1], got[2], got[3]],
            diff,
            from,
        }
    };
    let mut sets = Vec::new();
    let mut worst: Option<(usize, usize, usize, f32)> = None;
    let mut alpha: Option<(usize, usize)> = None;
    for (si, s) in reference.sets.iter().enumerate() {
        let base = si * per_set;
        let mut report = SetReport {
            label: s.label.clone(),
            worst_diff: 0.0,
            over: 0,
            alpha_misses: 0,
        };
        for (i, want) in s.pixels.iter().enumerate() {
            let got = &readback[base + i * 4..base + i * 4 + 4];
            let mut over = false;
            for c in 0..3 {
                let d = miss(want[c], got[c]);
                over |= d > figure.tolerance;
                report.worst_diff = report.worst_diff.max(d);
                if worst.is_none_or(|(_, _, _, w)| d > w) {
                    worst = Some((si, i, c, d));
                }
            }
            report.over += usize::from(over);
            if got[3] != 1.0 {
                report.alpha_misses += 1;
                alpha.get_or_insert((si, i));
            }
        }
        sets.push(report);
    }
    Ok(Report {
        figure: figure.clone(),
        width: reference.width,
        height: reference.height,
        sets,
        worst: worst.map(|(s, i, c, d)| miss_at(s, i, c, d)),
        alpha: alpha.map(|(s, i)| {
            let got = readback[s * per_set + i * 4 + 3];
            miss_at(s, i, 3, miss(1.0, got))
        }),
    })
}
