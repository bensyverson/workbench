//! A view's GPU surfaces as requests to the page (`[gpu.surface]`): each canvas the view holds is given its
//! shader's program (made once, kept by what it is) and, when its inputs changed, a draw with the uniforms' words.
//!
//! ```text
//! canvas (a `Val::Func`) ──slot──▶ lifted function ──bench-gpu──▶ GLSL + uniform table   (once a build)
//! captured values, params, size, frame ────────────────────────▶ words                    (every draw)
//! ```
//!
//! The shader is found by the lambda's place in the text (its file and expression), which the IR lowering
//! (`bench_ir::lower_gpu_slots`) lifted to a function with the lambda's captures as leading parameters. The whole
//! file is lowered once for each build, so a slider that rewrites a param's literal is a new build whose program has
//! the same text: the program is the one the page already has and only the words change. The page owns the canvas,
//! its size and the draw; nothing here knows what a picture is for.

use crate::dom::Canvas;
use crate::view::View;
use bench_check::{Checked, DeclRef, FileId, Res};
use bench_gpu::{Entry, Failure, GType, Glsl, Module, Uniform, UniformSource};
use bench_ir::{GpuSlot, Value};
use bench_rt::{FuncVal, Val};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use wb_abi::schema::gpu_type;
use wb_abi::{GpuTable, GpuUniform, Request};

/// A refusal as its author reads it: the code, `file:line:column`, the source it points at, the
/// functions it came through, then the words.
fn show_refusal(ck: &Checked, program: &bench_ir::Program, n: &bench_gpu::NotLowered) -> String {
    let Some(file) = ck.files.get(n.span.file.0 as usize) else {
        return n.to_string();
    };
    let at = n.span.range.start.min(file.text.len());
    let head = file.text.get(..at).unwrap_or("");
    let (line, col) = (
        head.matches('\n').count() + 1,
        head.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1,
    );
    let seen = file.text.get(n.span.range.start..n.span.range.end).unwrap_or("");
    let shown = if seen.is_empty() || seen.chars().count() > 60 || seen.contains('\n') {
        String::new()
    } else {
        format!(" (`{seen}`)")
    };
    let through: Vec<&str> = n
        .via
        .iter()
        .filter_map(|f| program.funcs.get(f.index()).map(|f| f.name.as_str()))
        .collect();
    let through = if through.is_empty() {
        String::new()
    } else {
        format!(", through `{}`", through.join("` > `"))
    };
    format!("{} {}:{line}:{col}{shown}{through}: {}", n.code, file.path, n.message)
}

/// A surface the GPU refused, or one whose uniforms cannot be made: it draws nothing until its text is fixed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The canvas node.
    pub node: u32,
    pub message: String,
}

/// What an update asks of the page, and what it could not do.
#[derive(Debug, Default)]
pub struct Update {
    /// `GpuProgram` for each program the page does not have, then `GpuDraw` for each canvas that must be drawn again.
    pub requests: Vec<Request>,
    pub refused: Vec<Refusal>,
}

/// What a shader is made of, once for a build: its program and where each word of its uniforms comes from.
struct Compiled {
    glsl: Glsl,
    entry: Entry,
    table: GpuTable,
    module: Module,
    /// Each non-function capture of the lambda, as an index into its captured values.
    captured: Vec<usize>,
    /// The words that do not change between draws of this build: params read at the top level.
    fixed: Vec<(usize, Vec<u32>)>,
}

/// The surfaces of one live view, and what the page has been told of them.
#[derive(Default)]
pub struct Surfaces {
    /// What the last update saw of the files, to know a new build.
    build: Option<u64>,
    /// The tokens of that build, to tell a param's new value from an edit that changes a shader.
    seen: crate::param_edit::Seen,
    /// How many times a file was lowered: a drag step is not one.
    lowerings: u32,
    lowered: Option<Rc<Lowered>>,
    compiled: HashMap<Place, Result<Rc<Compiled>, String>>,
    /// The programs the page holds, by the text and table it was sent.
    programs: HashMap<(String, Vec<u8>), u32>,
    /// What each canvas was last drawn with, by the scope (the view) it is in and its node.
    drawn: HashMap<(u32, u32), Drawn>,
    /// The generation of the view each scope last saw.
    generation: HashMap<u32, u32>,
}

/// A surface's shader with everything it is made of: see [`Surfaces::shader`].
pub struct Shader {
    lowered: Rc<Lowered>,
    compiled: Rc<Compiled>,
    words: Vec<u32>,
    captured: Vec<Val>,
}

impl Shader {
    /// The lowered Bench IR the shader was made from (its lifted functions included).
    pub fn program(&self) -> &bench_ir::Program {
        &self.lowered.program
    }
    /// The lifted function and how many of its leading parameters are captures.
    pub fn entry(&self) -> Entry {
        self.compiled.entry
    }
    pub fn module(&self) -> &Module {
        &self.compiled.module
    }
    /// The GLSL text, its line map and the module's uniforms.
    pub fn glsl(&self) -> &Glsl {
        &self.compiled.glsl
    }
    /// The table the page is sent: the module's uniforms, then the resolution and the frame.
    pub fn table(&self) -> &GpuTable {
        &self.compiled.table
    }
    /// The words of a draw, in the table's order.
    pub fn words(&self) -> &[u32] {
        &self.words
    }
    /// The captured values that become uniforms, in the order of the lifted function's leading parameters.
    pub fn captured(&self) -> &[Val] {
        &self.captured
    }
}

struct Lowered {
    program: bench_ir::Program,
    slots: Vec<GpuSlot>,
}

/// Where a shader is written: a lambda by its expression, a named function by its declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Place {
    Lambda(u32, usize),
    Named(u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    program: u32,
    size: (u32, u32),
    words: Vec<u32>,
}

impl Surfaces {
    pub fn new() -> Surfaces {
        Surfaces::default()
    }

    /// How many times the file was lowered to find its shaders.
    pub fn lowerings(&self) -> u32 {
        self.lowerings
    }

    /// Forgets what each canvas of `scope` was drawn with (its host was emptied, so the page's canvases are new
    /// elements); the programs the page holds stay, and so do the other scopes' draws.
    pub fn forget_draws(&mut self, scope: u32) {
        self.drawn.retain(|(s, _), _| *s != scope);
        self.generation.remove(&scope);
    }

    /// Forgets what the page was told: the next update sends every program and draws every canvas (the core restarted, or
    /// the page's programs were dropped).
    pub fn forget(&mut self) {
        self.programs.clear();
        self.drawn.clear();
        self.generation.clear();
        self.compiled.clear();
        self.build = None;
        self.lowered = None;
    }

    /// The requests that make the page show `view`'s canvases as the build `ck` computes them. `size_of` is the size the
    /// page last reported for a canvas node (in pixels); a canvas it has not reported is not drawn yet. `scope` names the
    /// view among several drawn at once (their programs are shared, their draws are each their own).
    pub fn update(
        &mut self,
        scope: u32,
        ck: &Checked,
        view: &View,
        size_of: &dyn Fn(u32) -> Option<(u32, u32)>,
    ) -> Update {
        let canvases = view.canvases();
        if self.generation.get(&scope) != Some(&view.generation()) {
            // the ids started over: a node id may now name another element
            self.generation.insert(scope, view.generation());
            self.drawn.retain(|(s, _), _| *s != scope);
        }
        self.drawn
            .retain(|(s, id), _| *s != scope || canvases.iter().any(|c| c.id == *id));
        let mut out = Update::default();
        if canvases.is_empty() {
            return out;
        }
        self.on_build(ck);
        for c in canvases {
            let Some(size) = size_of(c.id).filter(|(w, h)| *w > 0 && *h > 0) else {
                continue;
            };
            let compiled = match self.compile(ck, c.canvas) {
                Ok(k) => k,
                Err(message) => {
                    out.refused.push(Refusal { node: c.id, message });
                    self.drawn.remove(&(scope, c.id));
                    continue;
                }
            };
            let words = match words_of(&compiled, c.canvas, size) {
                Ok(w) => w,
                Err(message) => {
                    out.refused.push(Refusal { node: c.id, message });
                    self.drawn.remove(&(scope, c.id));
                    continue;
                }
            };
            let key = (compiled.glsl.source.clone(), compiled.table.encode());
            let program = match self.programs.get(&key) {
                Some(id) => *id,
                None => {
                    let id = self.programs.len() as u32 + 1;
                    out.requests.push(Request::GpuProgram {
                        id,
                        glsl: key.0.clone(),
                        table: key.1.clone(),
                    });
                    self.programs.insert(key, id);
                    id
                }
            };
            let now = Drawn { program, size, words };
            if self.drawn.get(&(scope, c.id)) != Some(&now) {
                out.requests.push(Request::GpuDraw {
                    program,
                    node: c.id,
                    width: size.0,
                    height: size.1,
                    words: now.words.clone(),
                });
                self.drawn.insert((scope, c.id), now);
            }
        }
        out
    }

    /// The shader of `canvas` as the page would be sent it, whole: what the parity check holds to the interpreter.
    pub fn shader(&mut self, ck: &Checked, canvas: &Canvas, size: (u32, u32)) -> Result<Shader, String> {
        self.on_build(ck);
        let compiled = self.compile(ck, canvas)?;
        let words = words_of(&compiled, canvas, size)?;
        let captured = match &canvas.shader {
            Val::Func(f) => match &**f {
                FuncVal::Lambda { captures, .. } => compiled.captured.iter().map(|i| captures[*i].1.clone()).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let lowered = self.lowered(ck)?;
        Ok(Shader {
            lowered,
            compiled,
            words,
            captured,
        })
    }

    /// A new build drops what was lowered and compiled for the last.
    fn on_build(&mut self, ck: &Checked) {
        let mut h = DefaultHasher::new();
        for f in &ck.files {
            f.path.hash(&mut h);
            f.text.hash(&mut h);
        }
        let key = h.finish();
        if self.build != Some(key) {
            // a param's new value changes no shader: the lowering and the programs stay, and the words are read again.
            // A shader that reads a top-level param holds its value in the words it keeps, so it is made again
            let values_only = self.lowered.is_some()
                && self.seen.only_param_values(ck)
                && self
                    .compiled
                    .values()
                    .all(|c| c.as_ref().map_or(true, |k| k.fixed.is_empty()));
            self.build = Some(key);
            self.seen = crate::param_edit::Seen::of(ck);
            if !values_only {
                self.lowered = None;
                self.compiled.clear();
            }
        }
    }

    fn lowered(&mut self, ck: &Checked) -> Result<Rc<Lowered>, String> {
        if let Some(l) = &self.lowered {
            return Ok(l.clone());
        }
        self.lowerings += 1;
        let (program, slots) = bench_ir::lower_gpu_slots(ck).map_err(|e| format!("the file did not lower: {e}"))?;
        let l = Rc::new(Lowered { program, slots });
        self.lowered = Some(l.clone());
        Ok(l)
    }

    fn compile(&mut self, ck: &Checked, canvas: &Canvas) -> Result<Rc<Compiled>, String> {
        let Val::Func(f) = &canvas.shader else {
            return Err("a surface's shader is not a function".to_owned());
        };
        let (place, captured) = match &**f {
            FuncVal::Lambda {
                file, expr, captures, ..
            } => (Place::Lambda(file.0, expr.index()), captures.as_slice()),
            FuncVal::Fn(d) => (Place::Named(d.file.0, d.index), &[][..]),
            FuncVal::Core(_) => return Err("a core function is not a shader".to_owned()),
        };
        if let Some(done) = self.compiled.get(&place) {
            return done.clone();
        }
        let done = self.compile_place(ck, place, captured);
        self.compiled.insert(place, done.clone());
        done
    }

    fn compile_place(
        &mut self,
        ck: &Checked,
        place: Place,
        captured: &[(bench_check::LocalId, Val)],
    ) -> Result<Rc<Compiled>, String> {
        let lowered = self.lowered(ck)?;
        let slot = lowered
            .slots
            .iter()
            .find(|s| match place {
                Place::Lambda(file, expr) => s.file.0 == file && s.expr.index() == expr,
                Place::Named(file, index) => {
                    matches!(ck.file(s.file).expr(s.expr).map(|i| &i.res),
                        Some(Res::Func(d)) if *d == DeclRef { file: FileId(file), index })
                }
            })
            .ok_or_else(|| {
                "this function value was not seen to flow into a `gpu` place, so it is not lowered".to_owned()
            })?;
        if let Some(name) = &slot.captured_function {
            return Err(format!(
                "this lambda captures a function `{name}`, and a shader's captures are numbers: write the function as a top-level `fn`, or its body in the lambda"
            ));
        }
        let func = slot
            .func
            .ok_or_else(|| "this function value cannot be followed to its definition".to_owned())?;
        // the lambda's captures that are numbers become uniforms; a captured function is not one
        let non_func: Vec<usize> = (0..captured.len())
            .filter(|i| !matches!(captured[*i].1, Val::Func(_)))
            .collect();
        let entry = Entry {
            func,
            captures: non_func.len(),
        };
        let (module, glsl) = match bench_gpu::compile_framed(&lowered.program, entry) {
            Ok(x) => x,
            Err(Failure::Refused(rs)) => {
                return Err(rs
                    .iter()
                    .map(|n| show_refusal(ck, &lowered.program, n))
                    .collect::<Vec<_>>()
                    .join("; "));
            }
            Err(Failure::KitBug(fs)) => return Err(format!("a bug in the GPU lowering: {fs:?}")),
        };
        let mut uniforms: Vec<GpuUniform> = module
            .uniforms
            .iter()
            .map(|u| GpuUniform {
                name: u.name.clone(),
                ty: match u.ty {
                    GType::F32 | GType::Vec(_) => gpu_type::F32,
                    GType::I32 | GType::Bool => gpu_type::I32,
                    GType::U32 => gpu_type::U32,
                },
                size: u.ty.words(),
                len: u.count,
            })
            .collect();
        uniforms.push(host_row(bench_gpu::RESOLUTION, 2));
        uniforms.push(host_row(bench_gpu::FRAME, 4));
        let mut fixed = Vec::new();
        for u in &module.uniforms {
            if let UniformSource::Param(c) = u.source {
                let v = lowered.program.consts.get(c.index()).and_then(|k| k.value.as_ref());
                fixed.push((u.offset as usize, param_words(u, v)?));
            }
        }
        Ok(Rc::new(Compiled {
            glsl,
            entry,
            table: GpuTable { uniforms },
            module,
            captured: non_func,
            fixed,
        }))
    }
}

fn host_row(name: &str, size: u32) -> GpuUniform {
    GpuUniform {
        name: name.to_owned(),
        ty: gpu_type::F32,
        size,
        len: 1,
    }
}

/// A top-level param's value as its uniform's words: an `f64` rounded to `f32`, or an `int`.
fn param_words(u: &Uniform, v: Option<&Value>) -> Result<Vec<u32>, String> {
    let rec = match v {
        Some(Value::Param(_, r)) => Some(&**r),
        other => other,
    };
    match (rec, u.ty) {
        (Some(Value::Record(fs)), GType::F32) => match fs.first() {
            Some(Value::F64(x)) => Ok(vec![(*x as f32).to_bits()]),
            Some(Value::F32(x)) => Ok(vec![x.to_bits()]),
            other => Err(format!("the param `{}` holds {other:?}, not a number", u.leaf)),
        },
        (Some(Value::Record(fs)), GType::I32) => match fs.first() {
            Some(Value::Int(i)) => Ok(vec![*i as i32 as u32]),
            other => Err(format!("the param `{}` holds {other:?}, not an int", u.leaf)),
        },
        _ => Err(format!("the param `{}` has no value to upload", u.leaf)),
    }
}

/// One captured value as its uniform's words.
fn capture_words(u: &Uniform, v: &Val) -> Result<Vec<u32>, String> {
    let bad = || {
        format!(
            "the captured `{}` ({}) cannot be uploaded as {}",
            u.leaf,
            v.show(),
            u.ty.show()
        )
    };
    Ok(match (u.ty, v) {
        (GType::F32, Val::F64(x)) => vec![(*x as f32).to_bits()],
        (GType::I32, Val::Int(i)) => vec![*i as i32 as u32],
        (GType::U32, Val::Int(i)) => vec![*i as u32],
        (GType::Bool, Val::Bool(b)) => vec![u32::from(*b)],
        (GType::Vec(n), Val::VecF(m, a) | Val::Vec(m, a)) if n == *m => {
            a[..n as usize].iter().map(|x| (*x as f32).to_bits()).collect()
        }
        _ => return Err(bad()),
    })
}

/// The words of a draw: the module's uniforms, then the resolution and the frame.
fn words_of(k: &Compiled, canvas: &Canvas, size: (u32, u32)) -> Result<Vec<u32>, String> {
    let captured: &[(bench_check::LocalId, Val)] = match &canvas.shader {
        Val::Func(f) => match &**f {
            FuncVal::Lambda { captures, .. } => captures,
            _ => &[],
        },
        _ => &[],
    };
    let mut words = vec![0u32; k.module.words() as usize];
    for u in &k.module.uniforms {
        if let UniformSource::Capture(i) = u.source {
            let at = k
                .captured
                .get(i)
                .ok_or_else(|| format!("the capture {i} of the shader is missing"))?;
            let w = capture_words(u, &captured[*at].1)?;
            words[u.offset as usize..u.offset as usize + w.len()].copy_from_slice(&w);
        }
    }
    for (at, w) in &k.fixed {
        words[*at..*at + w.len()].copy_from_slice(w);
    }
    words.extend([(size.0 as f32).to_bits(), (size.1 as f32).to_bits()]);
    words.extend(canvas.frame.iter().map(|x| (*x as f32).to_bits()));
    Ok(words)
}
