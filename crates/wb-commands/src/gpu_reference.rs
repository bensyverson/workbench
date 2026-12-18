//! The reference of `wb gpu`: a surface's pixel function run on the IR interpreter at each pixel's center, with the
//! `return` each color came from.

use bench_gpu::compare::ColorFrom;
use bench_gpu::{pixel_input, pixel_val};
use bench_ir::interp::{Event, Interp, NodeRef, Tracer};
use bench_ir::{ExprKind, FuncId, Program, SrcSpan, StmtKind};
use bench_rt::{Budget, Engine, Outcome, Val};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wb_ui::surface::Shader;

/// The entry name the reference run is called by.
const ENTRY: &str = "wb_gpu_parity";
/// The entry name of an accumulating surface's `show`.
const SHOW: &str = "wb_gpu_show";

/// One `return` the interpreter ran: where it is, and whether its value is a call's result (so the color came
/// from further in).
struct Taken {
    func: FuncId,
    span: SrcSpan,
    passes_through: bool,
}

struct Returns<'p> {
    prog: &'p Program,
    log: Rc<RefCell<Vec<Taken>>>,
}

impl Tracer for Returns<'_> {
    const EXPRS: bool = false;
    fn node(&mut self, e: &Event<'_>) {
        let NodeRef::Stmt(s) = e.node else { return };
        let Some(f) = self.prog.funcs.get(e.func.index()).filter(|f| f.counted) else {
            return;
        };
        let Some(StmtKind::Return(value)) = f.stmts.get(s.index()).map(|s| &s.kind) else {
            return;
        };
        let passes_through = value
            .and_then(|v| f.exprs.get(v.index()))
            .is_some_and(|x| matches!(&x.kind, ExprKind::Call { func, .. } if self.prog.funcs.get(func.index()).is_some_and(|c| c.counted)));
        self.log.borrow_mut().push(Taken {
            func: e.func,
            span: e.span,
            passes_through,
        });
    }
}

/// The returns taken over every set of a grid, each once.
#[derive(Default)]
pub(crate) struct Froms {
    pub(crate) list: Vec<ColorFrom>,
    known: HashMap<(String, SrcSpan), usize>,
}

impl Froms {
    fn index(&mut self, func: &str, span: SrcSpan) -> usize {
        if let Some(i) = self.known.get(&(func.to_string(), span)) {
            return *i;
        }
        self.list.push(ColorFrom {
            func: func.to_string(),
            span,
        });
        self.known.insert((func.to_string(), span), self.list.len() - 1);
        self.list.len() - 1
    }
}

/// The reference of one param set: a color per pixel (rows from the bottom, as GL reads back) and, per pixel, an
/// index into `froms` for the `return` it came from.
pub(crate) struct Reference {
    pub(crate) colors: Vec<[f32; 4]>,
    pub(crate) from: Vec<Option<usize>>,
}

/// Runs the shader's pixel function on every pixel of a `size` grid over `frame` and gives the colors. `froms` collects the
/// returns taken, shared by every set so that a report names each once.
///
/// An accumulating surface's reference is its DEFINITION (`[gpu.accumulate]`): at each pixel the shader runs for the passes
/// 0 to `passes` - 1 and the colors are summed in `f32`, in pass order, then divided once by `passes` and given to `show`.
pub(crate) fn reference(
    shader: &Shader,
    frame: [f64; 4],
    size: (u32, u32),
    passes: Option<u32>,
    froms: &mut Froms,
) -> Result<Reference, String> {
    let entry = shader.entry();
    let mut prog = shader.program().clone();
    prog.entries.push((ENTRY.to_string(), entry.func));
    let show = shader.accumulation().and_then(|a| a.show.as_deref());
    if let Some(s) = show {
        prog.entries.push((SHOW.to_string(), s.entry().func));
    }
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut it = Interp::with_tracer(
        &prog,
        Returns {
            prog: shader.program(),
            log: log.clone(),
        },
    )
    .map_err(|e| format!("the IR interpreter could not start: {e:?}"))?;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut colors = Vec::with_capacity(w * h);
    let mut from = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let point = pixel_val(pixel_input(frame, size, x as u32, y as u32));
            let mut run = |entry: &str, args: Vec<Val>| -> Result<[f32; 4], String> {
                log.borrow_mut().clear();
                match &it.execute(entry, args, Budget::default()).result {
                    Ok(Outcome::Value(Val::VecF(n, a))) if *n >= 3 => Ok([
                        a[0] as f32,
                        a[1] as f32,
                        a[2] as f32,
                        if *n == 4 { a[3] as f32 } else { 1.0 },
                    ]),
                    other => Err(format!(
                        "the IR interpreter gave {other:?} at pixel ({x}, {y}), not a color"
                    )),
                }
            };
            let color = if let Some(a) = shader.accumulation() {
                let n = passes.unwrap_or(a.passes.clamp(1, i64::from(u32::MAX)) as u32);
                let mut sum = [0.0f32; 4];
                for k in 0..n {
                    let mut args: Vec<Val> = shader.captured().to_vec();
                    args.push(point.clone());
                    args.push(Val::Int(i64::from(k)));
                    let c = run(ENTRY, args)?;
                    for (s, c) in sum.iter_mut().zip(c) {
                        *s += c;
                    }
                }
                let mean = sum.map(|s| s / n as f32);
                match show {
                    Some(s) => {
                        let mut args: Vec<Val> = s.captured().to_vec();
                        args.push(Val::VecF(4, std::rc::Rc::new(mean.map(f64::from))));
                        run(SHOW, args)?
                    }
                    None => mean,
                }
            } else {
                let mut args: Vec<Val> = shader.captured().to_vec();
                args.push(point);
                run(ENTRY, args)?
            };
            let log = log.borrow();
            let origin = log.iter().rev().find(|r| !r.passes_through).or(log.last());
            let index = origin.map(|r| froms.index(&prog.funcs[r.func.index()].name, r.span));
            colors.push(color);
            from.push(index);
        }
    }
    Ok(Reference { colors, from })
}
