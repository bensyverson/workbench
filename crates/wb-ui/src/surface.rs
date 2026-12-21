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

mod accum;

use crate::dom::Canvas;
use crate::view::View;
use bench_check::{Checked, DeclRef, FileId, Res};
use bench_gpu::{Entry, Failure, GType, Glsl, Module, Role, Uniform, UniformSource};
use bench_ir::{GpuSlot, Value};
use bench_rt::{FuncVal, Val};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use wb_abi::schema::gpu_type;
use wb_abi::{GpuTable, GpuTexture, GpuUniform, Request, schema::gpu_texture_format};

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
    /// The uniform rows; the texture rows are the frame's (a picture's size is a value), see [`table_for`].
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
    compiled: HashMap<(Place, Role), Result<Rc<Compiled>, String>>,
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
    table: GpuTable,
    words: Vec<u32>,
    /// The texels of each picture capture as words, in table order: what follows `words` in a draw.
    texels: Vec<u32>,
    captured: Vec<Val>,
    accumulate: Option<Accumulation>,
}

/// What an accumulating surface adds to its shader: how many passes its picture is the mean of, and its `show`, if it has
/// one (the shader's own entry then takes the pass index too).
pub struct Accumulation {
    pub passes: i64,
    pub show: Option<Box<Shader>>,
}

impl Accumulation {
    /// The GLSL of the program that draws the mean: the `show`'s, or the one that draws the mean as it is.
    pub fn show_glsl(&self) -> String {
        match &self.show {
            Some(s) => s.glsl().source.clone(),
            None => bench_gpu::emit_mean().source,
        }
    }

    /// That program's table (it lists the accumulator, as the pass program's does).
    pub fn show_table(&self) -> GpuTable {
        match &self.show {
            Some(s) => s.table().clone(),
            None => GpuTable {
                uniforms: Vec::new(),
                textures: vec![accum::accumulator_row()],
            },
        }
    }

    /// That program's words in a draw: its uniforms', then its texels (none for the mean as it is).
    pub fn show_words(&self) -> Vec<u32> {
        self.show.as_ref().map_or_else(Vec::new, |s| s.draw_words())
    }
}

impl Shader {
    /// The accumulation of an accumulating surface (`[gpu.accumulate]`).
    pub fn accumulation(&self) -> Option<&Accumulation> {
        self.accumulate.as_ref()
    }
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
        &self.table
    }
    /// The uniforms' words of a draw, in the table's order.
    pub fn words(&self) -> &[u32] {
        &self.words
    }
    /// What the page is sent as a draw's words: the uniforms', then each picture's texels.
    pub fn draw_words(&self) -> Vec<u32> {
        let mut all = self.words.clone();
        all.extend_from_slice(&self.texels);
        all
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
            if let Some(acc) = &c.canvas.accumulate {
                self.update_accumulating(scope, ck, &c, acc, size, &mut out);
                continue;
            }
            let compiled = match self.compile(ck, &c.canvas.shader, Role::Pixel) {
                Ok(k) => k,
                Err(message) => {
                    out.refused.push(Refusal { node: c.id, message });
                    self.drawn.remove(&(scope, c.id));
                    continue;
                }
            };
            let captured = captures_of(&c.canvas.shader);
            let made = table_for(&compiled, captured)
                .and_then(|t| Ok((draw_words(&compiled, captured, Some(c.canvas.frame), size)?, t)));
            let (words, table) = match made {
                Ok(x) => x,
                Err(message) => {
                    out.refused.push(Refusal { node: c.id, message });
                    self.drawn.remove(&(scope, c.id));
                    continue;
                }
            };
            let key = (compiled.glsl.source.clone(), table.encode());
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
        let role = if canvas.accumulate.is_some() {
            Role::Pass
        } else {
            Role::Pixel
        };
        let mut shader = self.shader_of(ck, &canvas.shader, Some(canvas.frame), size, role)?;
        if let Some(a) = &canvas.accumulate {
            let show = match &a.show {
                Some(f) => Some(Box::new(self.shader_of(ck, f, None, size, Role::Show)?)),
                None => None,
            };
            shader.accumulate = Some(Accumulation { passes: a.passes, show });
        }
        Ok(shader)
    }

    /// One function value as the page would be sent it: `frame` is the surface's, and none for a `show`, which has no pixel.
    fn shader_of(
        &mut self,
        ck: &Checked,
        f: &Val,
        frame: Option<[f64; 4]>,
        size: (u32, u32),
        role: Role,
    ) -> Result<Shader, String> {
        let compiled = self.compile(ck, f, role)?;
        let held = captures_of(f);
        let mut table = table_for(&compiled, held)?;
        if role != Role::Pixel {
            // both programs of an accumulating surface read the sum so far
            table.textures.push(accum::accumulator_row());
        }
        let words = words_of(&compiled, held, frame, size)?;
        let texels = texels_of(&compiled, held)?;
        let captured = compiled.captured.iter().map(|i| held[*i].1.clone()).collect();
        let lowered = self.lowered(ck)?;
        Ok(Shader {
            lowered,
            compiled,
            table,
            words,
            texels,
            captured,
            accumulate: None,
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

    fn compile(&mut self, ck: &Checked, shader: &Val, role: Role) -> Result<Rc<Compiled>, String> {
        let Val::Func(f) = shader else {
            return Err("a surface's shader is not a function".to_owned());
        };
        let (place, captured) = match &**f {
            FuncVal::Lambda {
                file, expr, captures, ..
            } => (Place::Lambda(file.0, expr.index()), captures.as_slice()),
            FuncVal::Fn(d) => (Place::Named(d.file.0, d.index), &[][..]),
            FuncVal::Core(_) => return Err("a core function is not a shader".to_owned()),
        };
        if let Some(done) = self.compiled.get(&(place, role)) {
            return done.clone();
        }
        let done = self.compile_place(ck, place, captured, role);
        self.compiled.insert((place, role), done.clone());
        done
    }

    fn compile_place(
        &mut self,
        ck: &Checked,
        place: Place,
        captured: &[(bench_check::LocalId, Val)],
        role: Role,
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
        let (module, glsl) = match bench_gpu::compile_role(&lowered.program, entry, role) {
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
        // a record or list capture is one GLSL struct; the page sets it by its leaves (`u_scene.items[3].c`)
        let mut uniforms: Vec<GpuUniform> = crate::uniform_words::table_rows(&module);
        // a `show` has no pixel: the page's size and frame are for the surface's own shader
        if role != Role::Show {
            uniforms.push(host_row(bench_gpu::RESOLUTION, 2));
            uniforms.push(host_row(bench_gpu::FRAME, 4));
        }
        let fixed = fixed_param_words(&lowered.program, &module)?;
        Ok(Rc::new(Compiled {
            glsl,
            entry,
            table: GpuTable {
                uniforms,
                textures: Vec::new(),
            },
            module,
            captured: non_func,
            fixed,
        }))
    }
}

/// The captured values of a function value.
fn captures_of(shader: &Val) -> &[(bench_check::LocalId, Val)] {
    match shader {
        Val::Func(f) => match &**f {
            FuncVal::Lambda { captures, .. } => captures,
            _ => &[],
        },
        _ => &[],
    }
}

/// A captured `Picture` as it is held: its width, height and the length of its bytes. The bytes
/// are the page's to upload; they ride the draws, not the table's words.
fn picture_shape(v: &Val) -> (i64, i64, usize) {
    let Val::Record(r) = v else {
        return (0, 0, 0);
    };
    let int = |i: usize| match r.fields.get(i) {
        Some(Val::Int(x)) => *x,
        _ => 0,
    };
    let len = match r.fields.get(2) {
        Some(Val::Bytes(b)) => b.len(),
        _ => 0,
    };
    (int(0), int(1), len)
}

/// The texture row's size for a picture of this frame, or why it cannot be one: a size is a value,
/// so a side over the limit, a negative side or bytes that are not `width * height * 4` are a
/// run-time finding. An empty picture (a side of 0, no bytes) is no finding: it reads zero, its
/// texture is one texel (the page uploads one zero texel) and its `int` uniforms say 0.
fn texture_size(name: &str, (w, h, len): (i64, i64, usize)) -> Result<(u32, u32), String> {
    let max = i64::from(wb_abi::MAX_TEXTURE_SIZE);
    if w < 0 || h < 0 {
        return Err(format!(
            "the captured picture `{name}` has a negative size ({w} by {h})"
        ));
    }
    if w > max || h > max {
        return Err(format!(
            "the captured picture `{name}` is {w} by {h}, and a texture side may hold at most {max} texels"
        ));
    }
    let want = (w * h * 4) as usize;
    if len != want {
        return Err(format!(
            "the captured picture `{name}` is {w} by {h}, so its rgba must be {want} bytes, and it holds {len}"
        ));
    }
    if want == 0 {
        Ok((1, 1))
    } else {
        Ok((w as u32, h as u32))
    }
}

/// The table of one draw: the build's uniform rows and one texture row per `Picture` capture, sized
/// by this frame's picture (a size change is a new table, so a new program for the page).
fn table_for(k: &Compiled, captured: &[(bench_check::LocalId, Val)]) -> Result<GpuTable, String> {
    let mut table = k.table.clone();
    for p in k.module.picture_captures() {
        let at = k
            .captured
            .get(p.capture)
            .ok_or_else(|| format!("the capture {} of the shader is missing", p.capture))?;
        let tex = &k.module.uniforms[p.tex.0 as usize];
        let (width, height) = texture_size(&tex.leaf, picture_shape(&captured[*at].1))?;
        table.textures.push(GpuTexture {
            name: tex.name.clone(),
            format: gpu_texture_format::RGBA8,
            width,
            height,
        });
    }
    // the data textures follow the pictures': each row says its list's most, and each draw its own rows
    for d in k.module.data_captures() {
        let tex = &k.module.uniforms[d.tex.0 as usize];
        let (width, height) = d
            .texture_size()
            .ok_or_else(|| format!("the captured list `{}` is more than a data texture holds", tex.leaf))?;
        table.textures.push(GpuTexture {
            name: tex.name.clone(),
            format: gpu_texture_format::RGBA32UI,
            width,
            height,
        });
    }
    Ok(table)
}

fn host_row(name: &str, size: u32) -> GpuUniform {
    GpuUniform {
        name: name.to_owned(),
        ty: gpu_type::F32,
        size,
        len: 1,
    }
}

/// The words of every top-level param the shader reads, by offset in the uniform block: what the page uploads once. An
/// `Err` is a param whose value cannot be uploaded, which refuses the surface (`wb check` asks this too).
pub fn fixed_param_words(
    program: &bench_ir::Program,
    module: &bench_gpu::Module,
) -> Result<Vec<(usize, Vec<u32>)>, String> {
    let mut fixed = Vec::new();
    for u in &module.uniforms {
        if let UniformSource::Param(c) = u.source {
            let v = program.consts.get(c.index()).and_then(|k| k.value.as_ref());
            fixed.push((u.offset as usize, param_words(u, v)?));
        }
    }
    Ok(fixed)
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
fn capture_words(m: &bench_gpu::Module, u: &Uniform, v: &Val) -> Result<Vec<u32>, String> {
    crate::uniform_words::words(m, u.ty, v).map_err(|e| format!("the captured `{}`: {e}", u.leaf))
}

/// A picture's rgba bytes as the words a draw carries: each texel's four bytes are one word,
/// little-endian, so the page reads the bytes back as they were. An empty picture is one zero
/// texel, as its texture row says.
fn texel_words(rgba: Option<&[u8]>) -> Vec<u32> {
    match rgba {
        Some(b) if !b.is_empty() => b.as_chunks::<4>().0.iter().map(|t| u32::from_le_bytes(*t)).collect(),
        _ => vec![0],
    }
}

/// The words of a draw the page is sent: [`words_of`], then each texture's texels.
fn draw_words(
    k: &Compiled,
    captured: &[(bench_check::LocalId, Val)],
    frame: Option<[f64; 4]>,
    size: (u32, u32),
) -> Result<Vec<u32>, String> {
    let mut words = words_of(k, captured, frame, size)?;
    words.extend(texels_of(k, captured)?);
    Ok(words)
}

/// The texels of each picture capture as words, in table order.
fn texels_of(k: &Compiled, captured: &[(bench_check::LocalId, Val)]) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for p in k.module.picture_captures() {
        let at = k
            .captured
            .get(p.capture)
            .ok_or_else(|| format!("the capture {} of the shader is missing", p.capture))?;
        let rgba = match &captured[*at].1 {
            Val::Record(r) => match r.fields.get(2) {
                Some(Val::Bytes(b)) => Some(&b[..]),
                _ => None,
            },
            _ => None,
        };
        out.extend(texel_words(rgba));
    }
    for d in k.module.data_captures() {
        let at = k
            .captured
            .get(d.capture)
            .ok_or_else(|| format!("the capture {} of the shader is missing", d.capture))?;
        let (count, items) = list_words(k, &d, &captured[*at].1)?;
        let (w, h) = d.texture_size_for(count).ok_or("a list's data texture has no size")?;
        // the rows this draw carries, then their words: those cut off or added are the zeros past the count
        let mut texels = items;
        texels.resize(w as usize * h as usize * 4, 0);
        out.push(h);
        out.extend(texels);
    }
    Ok(out)
}

/// A list capture held in a data texture as its count and its item words: the list uniform's own word layout
/// (`uniform_words`), the count taken off the front. The words past the items are the list's zeros.
fn list_words(k: &Compiled, d: &bench_gpu::DataCapture, v: &Val) -> Result<(u32, Vec<u32>), String> {
    let tex = &k.module.uniforms[d.tex.0 as usize];
    let w = crate::uniform_words::words(&k.module, GType::Struct(d.list), v)
        .map_err(|e| format!("the captured `{}`: {e}", tex.leaf))?;
    let (count, items) = w.split_first().ok_or("an empty list encoding")?;
    Ok((*count, items.to_vec()))
}

/// The words of a draw: the module's uniforms, then the resolution and the frame.
fn words_of(
    k: &Compiled,
    captured: &[(bench_check::LocalId, Val)],
    frame: Option<[f64; 4]>,
    size: (u32, u32),
) -> Result<Vec<u32>, String> {
    let mut words = vec![0u32; k.module.words() as usize];
    let pics = k.module.picture_captures();
    let data = k.module.data_captures();
    for u in &k.module.uniforms {
        if let UniformSource::Capture(i) = u.source {
            // a picture's three uniforms are filled together below: the texture carries no words,
            // and the two `int`s are the picture's size
            if u.ty.is_texture() || pics.iter().any(|p| p.capture == i) || data.iter().any(|d| d.capture == i) {
                continue;
            }
            let at = k
                .captured
                .get(i)
                .ok_or_else(|| format!("the capture {i} of the shader is missing"))?;
            let w = capture_words(&k.module, u, &captured[*at].1)?;
            words[u.offset as usize..u.offset as usize + w.len()].copy_from_slice(&w);
        }
    }
    for p in &pics {
        let at = k
            .captured
            .get(p.capture)
            .ok_or_else(|| format!("the capture {} of the shader is missing", p.capture))?;
        // the size was held by `table_for`: the words say the picture's own size, 0 for an empty one
        let (w, h, _) = picture_shape(&captured[*at].1);
        words[k.module.uniforms[p.width.0 as usize].offset as usize] = w as i32 as u32;
        words[k.module.uniforms[p.height.0 as usize].offset as usize] = h as i32 as u32;
    }
    for d in &data {
        let at = k
            .captured
            .get(d.capture)
            .ok_or_else(|| format!("the capture {} of the shader is missing", d.capture))?;
        // the count is the list's one uniform word; the items ride the draw as texels
        let (count, _) = list_words(k, d, &captured[*at].1)?;
        words[k.module.uniforms[d.count.0 as usize].offset as usize] = count;
    }
    for (at, w) in &k.fixed {
        words[*at..*at + w.len()].copy_from_slice(w);
    }
    if let Some(frame) = frame {
        words.extend([(size.0 as f32).to_bits(), (size.1 as f32).to_bits()]);
        words.extend(frame.iter().map(|x| (*x as f32).to_bits()));
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::texel_words;

    #[test]
    fn a_texel_is_one_little_endian_word_and_an_empty_picture_one_zero_texel() {
        assert_eq!(
            texel_words(Some(&[1, 2, 3, 4, 255, 0, 0, 128])),
            [0x0403_0201, 0x8000_00ff]
        );
        assert_eq!(texel_words(Some(&[])), [0]);
        assert_eq!(texel_words(None), [0]);
    }
}
