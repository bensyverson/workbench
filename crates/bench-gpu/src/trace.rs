//! The pixel debugger's CPU form: one pixel of a surface's lifted function run on the IR interpreter with a tracer,
//! each step carrying its Bench span. The GPU reports only its output; this is where a person sees which operation made
//! a color. The interpreter is the reference ([`compare`](crate::compare) holds the GLSL to it), so the trace is the
//! reference's own run, not a second implementation.

use crate::lower::Entry;
use bench_ir::interp::{Event, Interp, NodeRef, Tracer};
use bench_ir::{Program, SrcSpan};
use bench_rt::{Budget, Engine, Outcome, Val};
use std::rc::Rc;

/// The entry name a traced run is called by.
const ENTRY: &str = "wb_gpu_trace";

/// How many steps a trace keeps before it is cut: a loop in a pixel function could run for the whole budget.
pub const MAX_STEPS: usize = 20_000;

/// One node the interpreter ran.
#[derive(Clone, Debug)]
pub struct Step {
    /// The function it ran in, by name (a lifted lambda is named by its declaration and ordinal).
    pub func: String,
    /// An expression or a statement of that function.
    pub node: NodeRef,
    /// Where it is in the file the span names.
    pub span: SrcSpan,
    /// The locals it read or wrote, by name, with their values then.
    pub locals: Vec<(String, Val)>,
    /// What an expression computed or a `return` gave; none for other statements.
    pub value: Option<Val>,
}

/// A pixel's run.
#[derive(Clone, Debug)]
pub struct PixelTrace {
    pub steps: Vec<Step>,
    /// Whether `steps` was cut at its cap; `result` is still the whole run's.
    pub truncated: bool,
    /// What the function returned: the pixel's color.
    pub result: Val,
}

struct Steps<'p> {
    prog: &'p Program,
    cap: usize,
    steps: Vec<Step>,
    truncated: bool,
}

impl Tracer for Steps<'_> {
    fn node(&mut self, e: &Event<'_>) {
        // a core library body or a helper lowering made has no source of its own: its steps would all name the call site
        let Some(f) = self.prog.funcs.get(e.func.index()).filter(|f| f.counted) else {
            return;
        };
        if self.steps.len() >= self.cap {
            self.truncated = true;
            return;
        }
        self.steps.push(Step {
            func: f.name.clone(),
            node: e.node,
            span: e.span,
            locals: e
                .touched
                .iter()
                .map(|(l, v)| (f.local(*l).map_or("?".to_string(), |l| l.name.clone()), v.clone()))
                .collect(),
            value: e.value.cloned(),
        });
    }
}

/// The input a pixel's function is called with: the center of pixel `(i, j)` of a `size` grid over `frame` (`x, y, width,
/// height`), `j` counting from the bottom as GL reads back. The shader's own arithmetic, in f32:
/// `wb_frame.xy + gl_FragCoord.xy / wb_resolution * wb_frame.zw`.
pub fn pixel_input(frame: [f64; 4], size: (u32, u32), i: u32, j: u32) -> [f32; 2] {
    let frame: [f32; 4] = frame.map(|x| x as f32);
    [
        frame[0] + (i as f32 + 0.5) / size.0 as f32 * frame[2],
        frame[1] + (j as f32 + 0.5) / size.1 as f32 * frame[3],
    ]
}

/// The pixel input as the vec2f the lifted function takes.
pub fn pixel_val(input: [f32; 2]) -> Val {
    Val::VecF(2, Rc::new([f64::from(input[0]), f64::from(input[1]), 0.0, 0.0]))
}

/// A function's result as the color the shader writes: a vec3f (alpha 1) or a vec4f.
pub fn color_of(v: &Val) -> Option<[f32; 4]> {
    match v {
        Val::VecF(n, a) if *n >= 3 => Some([
            a[0] as f32,
            a[1] as f32,
            a[2] as f32,
            if *n == 4 { a[3] as f32 } else { 1.0 },
        ]),
        _ => None,
    }
}

/// Pixel `(i, j)` of a readback of a `size` grid: RGBA32F floats, rows from the bottom as `readPixels` gives them. None
/// outside the grid or past the end of a short readback.
pub fn pixel_at(floats: &[f32], size: (u32, u32), i: u32, j: u32) -> Option<[f32; 4]> {
    if i >= size.0 || j >= size.1 {
        return None;
    }
    let at = 4 * (j as usize * size.0 as usize + i as usize);
    floats.get(at..at + 4)?.try_into().ok()
}

/// Runs `entry` on the IR interpreter with `captured` (its leading parameters, as a shader's captured values) and the
/// pixel's `input`, keeping each step up to [`MAX_STEPS`].
pub fn trace_pixel(prog: &Program, entry: Entry, captured: &[Val], input: &Val) -> Result<PixelTrace, String> {
    trace_pixel_capped(prog, entry, captured, input, MAX_STEPS)
}

/// [`trace_pixel`] keeping at most `cap` steps.
pub fn trace_pixel_capped(
    prog: &Program,
    entry: Entry,
    captured: &[Val],
    input: &Val,
    cap: usize,
) -> Result<PixelTrace, String> {
    let func = prog
        .funcs
        .get(entry.func.index())
        .ok_or_else(|| "the entry is not a function of the program".to_string())?;
    if func.params.len() != captured.len() + 1 {
        return Err(format!(
            "`{}` takes {} parameter{}, not the {} captured value{} and one pixel input given",
            func.name,
            func.params.len(),
            if func.params.len() == 1 { "" } else { "s" },
            captured.len(),
            if captured.len() == 1 { "" } else { "s" },
        ));
    }
    let mut run = prog.clone();
    run.entries.push((ENTRY.to_string(), entry.func));
    let tracer = Steps {
        prog,
        cap,
        steps: Vec::new(),
        truncated: false,
    };
    let mut it = Interp::with_tracer(&run, tracer).map_err(|e| format!("the IR interpreter could not start: {e:?}"))?;
    let mut args = captured.to_vec();
    args.push(input.clone());
    let done = it.execute(ENTRY, args, Budget::default());
    let result = match done.result {
        Ok(Outcome::Value(v)) => v,
        other => return Err(format!("`{}` gave {other:?}, not a value", func.name)),
    };
    let t = it.into_tracer();
    Ok(PixelTrace {
        steps: t.steps,
        truncated: t.truncated,
        result,
    })
}
