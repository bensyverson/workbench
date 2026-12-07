//! `wb gpu --pixel <i>,<j>`: the pixel debugger's CPU form. One pixel of the surface's lifted function run on the IR
//! interpreter with a tracer ([`bench_gpu::trace_pixel`]), each step with its Bench span, ending on the color; and, when a
//! readback is given, what the GPU drew at that pixel held to the kit's figure. The verb runs nothing on a GPU: a readback
//! (scripts/gpu-parity draws one) is the GPU half, and without one the verb says it was not read.

use crate::gpu::Built;
use crate::gpu_args::Args;
use crate::{Exit, Host, Output};
use bench_gpu::{PixelTrace, Step, color_of, pixel_at, pixel_input, pixel_val, trace_pixel};
use bench_ir::interp::NodeRef;

/// How many characters of a step's source a line shows.
const SNIPPET: usize = 60;

fn num(x: f32) -> String {
    x.to_string()
}

fn color_text(c: &[f32; 4]) -> String {
    c.iter().map(|x| num(*x)).collect::<Vec<_>>().join(" ")
}

fn line_col(text: &str, at: usize) -> (usize, usize) {
    let head = text.get(..at).unwrap_or(text);
    (
        head.matches('\n').count() + 1,
        head.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1,
    )
}

/// The source a span covers on one line, cut to [`SNIPPET`] characters.
fn snippet(text: &str, s: &Step) -> String {
    let src = text.get(s.span.range.start..s.span.range.end).unwrap_or("");
    let one: String = src.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > SNIPPET {
        let cut: String = one.chars().take(SNIPPET).collect();
        format!("{cut}...")
    } else {
        one
    }
}

fn step_line(n: usize, target: &str, text: &str, s: &Step) -> String {
    let (line, col) = line_col(text, s.span.range.start);
    let kind = match s.node {
        NodeRef::Expr(_) => "expr",
        NodeRef::Stmt(_) => "stmt",
    };
    let mut row = format!(
        "  {n:>4}  {kind}  {} {target}:{line}:{col}  {}",
        s.func,
        snippet(text, s)
    );
    if let Some(v) = &s.value {
        row.push_str(&format!("  = {}", v.show()));
    }
    if !s.locals.is_empty() {
        let set: Vec<String> = s
            .locals
            .iter()
            .map(|(name, v)| format!("{name} = {}", v.show()))
            .collect();
        row.push_str(&format!("  [{}]", set.join(", ")));
    }
    row
}

/// The GPU's float of each set at the pixel: from a whole grid per set, or one pixel's four floats per set.
fn gpu_pixels(a: &Args, path: &str, sets: usize, at: (u32, u32), host: &dyn Host) -> Result<Vec<[f32; 4]>, Output> {
    let fail = |why: String| Output::fail(Exit::Target, why);
    let bytes = host.read_bytes(path).map_err(|e| {
        fail(format!(
            "cannot read the readback `{path}`: {e}. It is RGBA32F floats, little-endian: every set's grid, or one pixel's four floats for each set.\n"
        ))
    })?;
    if bytes.len() % 4 != 0 {
        return Err(fail(format!(
            "the readback `{path}` is {} bytes, not a whole number of floats.\n",
            bytes.len()
        )));
    }
    let floats: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    let grid = a.grid.0 as usize * a.grid.1 as usize * 4;
    if floats.len() == sets * 4 && floats.len() != sets * grid {
        return Ok(floats.as_chunks::<4>().0.to_vec());
    }
    if floats.len() != sets * grid {
        return Err(fail(format!(
            "the readback `{path}` holds {} floats; `--pixel` reads {} (every set's {}x{} grid) or {} (one pixel per set).\n",
            floats.len(),
            sets * grid,
            a.grid.0,
            a.grid.1,
            sets * 4
        )));
    }
    (0..sets)
        .map(|s| {
            pixel_at(&floats[s * grid..(s + 1) * grid], a.grid, at.0, at.1)
                .ok_or_else(|| fail("the pixel is outside the readback.\n".to_string()))
        })
        .collect()
}

/// The report of one pixel over every set, and whether the GPU (when read) is within the figure.
pub(crate) fn pixel(a: &Args, built: &[Built], texts: &[String], at: (u32, u32), host: &dyn Host) -> Output {
    let gpu = match a.readback {
        Some(path) => match gpu_pixels(a, path, built.len(), at, host) {
            Ok(g) => Some(g),
            Err(o) => return o,
        },
        None => None,
    };
    let first = &built[0];
    let mut s = format!(
        "gpu {}: Program {}, view {}, surface {}\n",
        a.target, first.program, first.view, a.surface
    );
    let mut within = true;
    for (k, (b, text)) in built.iter().zip(texts).enumerate() {
        let input = pixel_input(b.frame, a.grid, at.0, at.1);
        s.push_str(&format!(
            "\npixel ({}, {}) of {}x{}, set {}: input {} {} (its center in the surface's frame)\n",
            at.0,
            at.1,
            a.grid.0,
            a.grid.1,
            b.label,
            num(input[0]),
            num(input[1])
        ));
        let t: PixelTrace = match trace_pixel(
            b.shader.program(),
            b.shader.entry(),
            b.shader.captured(),
            &pixel_val(input),
        ) {
            Ok(t) => t,
            Err(why) => return Output::fail(Exit::No, format!("{why}\n")),
        };
        s.push_str(&format!(
            "steps (the IR interpreter; {}{} in all)\n",
            t.steps.len(),
            if t.truncated { ", cut there" } else { "" }
        ));
        for (n, step) in t.steps.iter().enumerate() {
            s.push_str(&step_line(n + 1, a.target, text, step));
            s.push('\n');
        }
        let Some(cpu) = color_of(&t.result) else {
            return Output::fail(
                Exit::No,
                format!("the pixel function gave {}, not a color\n", t.result.show()),
            );
        };
        let last = t.steps.last().and_then(|l| l.value.as_ref()).map(|v| v.show());
        s.push_str(&format!(
            "color {} ({})\n",
            color_text(&cpu),
            if !t.truncated && last.as_deref() == Some(&t.result.show()) {
                "the last step's value"
            } else {
                "the run's result"
            }
        ));
        match &gpu {
            None => s.push_str(
                "GPU value not read: give `--readback <file>` (a grid, or this pixel's four floats); `node scripts/gpu-parity/cli.js pixel` draws it in a browser and reads it\n",
            ),
            Some(g) => {
                let g = g[k];
                // the kit's figure: per component, alpha exactly 1 (bench_gpu::compare)
                let tol = a.figure.tolerance();
                let diffs: Vec<f32> = (0..4).map(|i| (g[i] - cpu[i]).abs()).collect();
                let worst = diffs.iter().copied().fold(0.0f32, |m, d| if d.is_nan() || d > m { d } else { m });
                let ok = (0..3).all(|i| diffs[i] <= tol) && g[3] == 1.0;
                within &= ok;
                s.push_str(&format!(
                    "GPU value {}  worst difference {}  {}\n",
                    color_text(&g),
                    num(worst),
                    if ok {
                        format!("within the figure ({} per component, alpha exactly 1)", num(tol))
                    } else {
                        format!("OUTSIDE the figure ({} per component, alpha exactly 1)", num(tol))
                    }
                ));
            }
        }
    }
    Output {
        stdout: s,
        stderr: String::new(),
        exit: if within { Exit::Ok } else { Exit::No },
    }
}
