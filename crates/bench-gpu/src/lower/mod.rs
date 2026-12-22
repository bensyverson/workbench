//! Lowering from Bench IR: one lifted lambda (captures first) and the functions it calls become a
//! verified [`Module`]. A capture is a uniform; the remaining parameter is the pixel's input.
//! Whatever the GPU cannot take is a [`NotLowered`] with a code and the Bench span.

mod agg;
mod escape;
mod expr;
mod prim;
mod stmt;

use crate::lir::*;
use crate::names::safe_name;
use crate::refuse::{Code, NotLowered};
use crate::role::Role;
use crate::verify::{Finding, verify};
use bench_ir::{FloatTy, FuncId, Function, IntTy, LocalId, ParamMode, SrcSpan, Ty, TypeId};
use std::collections::{HashMap, HashSet};

/// The most uniform `vec4` rows a fragment shader is promised: GLSL ES 3.00 guarantees 224
/// (`MAX_FRAGMENT_UNIFORM_VECTORS`). Rows are counted as std140 lays them out ([`Module::uniform_rows`]), with
/// [`HOST_UNIFORM_ROWS`] taken first.
pub const MAX_UNIFORMS: usize = 224;

/// The rows the host's own uniforms take: `wb_resolution` (a `vec2`) and `wb_frame` (a `vec4`, in a framed shader),
/// each whole, since lowering does not know which `main` is emitted.
pub const HOST_UNIFORM_ROWS: u64 = 2;

/// The most texture units a fragment shader has: the ES 3.0 floor of `MAX_TEXTURE_IMAGE_UNITS`,
/// what both WebGL engines the kit tests report. A texture row costs none of the uniform rows;
/// past 16 textures is R012.
pub const MAX_TEXTURE_UNITS: usize = 16;

/// What to lower: a lifted function and how many of its leading parameters are captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub func: FuncId,
    pub captures: usize,
}

/// Why lowering gave no module.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// The program uses something the GPU cannot take: the author's to fix.
    Refused(Vec<NotLowered>),
    /// The module lowering made breaks a LIR invariant: a kit bug, never the author's.
    KitBug(Vec<Finding>),
}

/// Lowers `entry` and everything it calls. Every refusal found is reported, not only the first.
///
/// A list capture is a uniform until the table would pass R008: then the largest list capture moves
/// into a data texture, and the next, until the table fits. A program that fits is lowered once, as
/// it always was; R008 is what is left when nothing more can move.
pub fn lower(prog: &bench_ir::Program, entry: Entry) -> Result<Module, Failure> {
    lower_role(prog, entry, Role::Pixel)
}

/// [`lower`] for an entry of another shape: an accumulating surface's pass shader takes the point and the pass index, and
/// its display function the mean ([`Role`]).
pub fn lower_role(prog: &bench_ir::Program, entry: Entry, role: Role) -> Result<Module, Failure> {
    let mut spill: Vec<usize> = Vec::new();
    // the first attempt is the author's program: a table still over after every list has moved is reported in its rows
    let mut authors: Option<(Result<Module, Failure>, u64)> = None;
    loop {
        let (result, lists, rows) = lower_once(prog, entry, role, &spill, authors.as_ref().map(|a| a.1));
        let over = matches!(&result, Err(Failure::Refused(r)) if r.iter().any(|n| n.code == Code::R008));
        // the largest list capture still a uniform, the first of equals
        let next =
            lists
                .iter()
                .filter(|(c, _)| !spill.contains(c))
                .fold(None, |best: Option<(usize, u64)>, (c, rows)| match best {
                    Some((_, r)) if r >= *rows => best,
                    _ => Some((*c, *rows)),
                });
        match (over, next) {
            (true, Some((capture, _))) => {
                if spill.is_empty() {
                    authors = Some((result, rows));
                }
                spill.push(capture);
            }
            _ => {
                return match authors {
                    Some((first, _)) => after_spill(first, result),
                    None => result,
                };
            }
        }
    }
}

/// What to report once lists have moved: the last attempt's result, except that a table still over the uniform limit is
/// the author's program's refusals, with the last attempt's account of the rows (its largest uniform is one that cannot
/// move), and whatever else only the moved lists brought out.
fn after_spill(first: Result<Module, Failure>, last: Result<Module, Failure>) -> Result<Module, Failure> {
    let is_rows = |n: &NotLowered| n.code == Code::R008 && n.message.starts_with(ROWS_MESSAGE);
    match (first, last) {
        (Err(Failure::Refused(mut r)), Err(Failure::Refused(later))) if later.iter().any(is_rows) => {
            for n in later {
                if is_rows(&n) {
                    r.iter_mut()
                        .filter(|m| is_rows(m))
                        .for_each(|m| m.message.clone_from(&n.message));
                } else if !r.contains(&n) {
                    r.push(n);
                }
            }
            Err(Failure::Refused(r))
        }
        (_, last) => last,
    }
}

/// How the refusal of a table over the uniform limit begins, which tells it from the R008 of a list too large for a texture.
const ROWS_MESSAGE: &str = "its captures and params fill ";

/// One lowering with the list captures `spill` held in data textures. The second value is every
/// list capture that was made a uniform, with its rows: what the next attempt may move; the third
/// is the table's rows. `authors` is the rows of the attempt with no list moved, for the message.
fn lower_once(
    prog: &bench_ir::Program,
    entry: Entry,
    role: Role,
    spill: &[usize],
    authors: Option<u64>,
) -> (Result<Module, Failure>, Vec<(usize, u64)>, u64) {
    let mut lw = Lowering {
        role,
        spill,
        lists: Vec::new(),
        prog,
        refused: Vec::new(),
        stack: Vec::new(),
        done: HashMap::new(),
        list_spills: HashMap::new(),
        funcs: Vec::new(),
        uniforms: Vec::new(),
        param_uniforms: HashMap::new(),
        offset: 0,
        types: Module {
            uniforms: Vec::new(),
            structs: Vec::new(),
            arrays: Vec::new(),
            funcs: Vec::new(),
        },
        tymap: HashMap::new(),
        building: Vec::new(),
        cur: Fcx::default(),
    };
    let ok = lw.entry(entry);
    let table = Module {
        uniforms: lw.uniforms.clone(),
        ..lw.types.clone()
    };
    let textures = table
        .uniforms
        .iter()
        .filter(|u| matches!(u.ty, GType::Texture(_)))
        .count();
    if textures > MAX_TEXTURE_UNITS {
        let span = lw.funcs.last().map_or(SrcSpan::new(0, 0, 0), |f| f.span);
        lw.refused.push(NotLowered {
            code: Code::R012,
            span,
            message: format!(
                "its {textures} textures are more than the {MAX_TEXTURE_UNITS} texture units a fragment shader is promised; read fewer pictures"
            ),
            via: Vec::new(),
        });
    }
    let rows = table.uniform_rows() + HOST_UNIFORM_ROWS;
    if rows > MAX_UNIFORMS as u64 {
        let span = lw.funcs.last().map_or(SrcSpan::new(0, 0, 0), |f| f.span);
        let biggest = lw
            .uniforms
            .iter()
            .max_by_key(|u| lw.types.rows_of(u.ty))
            .map(|u| format!(" (the largest is `{}`, {} of them)", u.leaf, lw.types.rows_of(u.ty)))
            .unwrap_or_default();
        let (shown, moved) = match authors {
            Some(all) => (
                all,
                ", and moving its list captures into data textures does not bring them under",
            ),
            None => (rows, ""),
        };
        let biggest = if authors.is_some() {
            biggest.replace("the largest is", "the largest that cannot move is")
        } else {
            biggest
        };
        lw.refused.push(NotLowered {
            code: Code::R008,
            span,
            message: format!(
                "{ROWS_MESSAGE}{shown} uniform rows, packed as GLSL ES lays them out with {HOST_UNIFORM_ROWS} rows kept for the page's own, and a fragment shader is promised {MAX_UNIFORMS}{moved}{biggest}; hold fewer, or a smaller `max`"
            ),
            via: Vec::new(),
        });
    }
    let lists = std::mem::take(&mut lw.lists);
    // a table over the limit does not stop the look for lists the textures cannot serve: it is reported beside them
    if ok.is_some() && lw.refused.iter().all(|n| n.message.starts_with(ROWS_MESSAGE)) {
        lw.refused.extend(escape::whole_lists(&lw.uniforms, &lw.funcs));
    }
    if !lw.refused.is_empty() || ok.is_none() {
        lw.refused.dedup();
        return (Err(Failure::Refused(lw.refused)), lists, rows);
    }
    let mut module = Module {
        uniforms: lw.uniforms,
        structs: lw.types.structs,
        arrays: lw.types.arrays,
        funcs: lw.funcs,
    };
    assign_names(&mut module);
    let found = verify(&module);
    let result = if found.is_empty() {
        Ok(module)
    } else {
        Err(Failure::KitBug(found))
    };
    (result, lists, rows)
}

/// A captured parameter as the LIR holds it: a uniform, or a `Picture` capture's three (its
/// texture and the two `int`s of its size).
#[derive(Clone, Copy)]
enum CaptureRef {
    Plain(UniformId),
    Picture {
        tex: UniformId,
        width: UniformId,
        height: UniformId,
    },
    /// A list in a data texture; its count is the uniform after `tex`. The list is read only by its
    /// count, by `<xs>[<i>]` and by a loop over it (see `agg.rs`).
    Data {
        tex: UniformId,
        list: GType,
    },
}

/// One function's state while its body lowers.
#[derive(Default)]
struct Fcx<'p> {
    f: Option<&'p Function>,
    vars: Vec<Var>,
    map: HashMap<LocalId, VarId>,
    captures: HashMap<LocalId, CaptureRef>,
    /// The function's `Picture` parameters, each as its three: the local, then the texture's and
    /// the two `int`s' variables (a helper like `shade.sample` takes a picture as its parameter).
    pictures: Vec<(LocalId, VarId, VarId, VarId)>,
    /// The function's spilled-list parameters, each as its pair: the local, the texture's variable
    /// (an `RGBA32UI`, the marker `.count`, an index and a loop read through), the count's variable
    /// and the list's type. A list in a data texture goes to a helper as these two parameters.
    spills: Vec<(LocalId, VarId, VarId, GType)>,
    loops: Vec<bench_ir::Label>,
    /// The trapping operations of this function the proof pass shows cannot trap.
    proven: bench_ir::Proven,
}

struct Lowering<'p> {
    /// The shape the entry must have.
    role: Role,
    /// The list captures (by parameter index) this attempt holds in data textures.
    spill: &'p [usize],
    /// Each list capture made a uniform, with the rows it takes.
    lists: Vec<(usize, u64)>,
    prog: &'p bench_ir::Program,
    refused: Vec<NotLowered>,
    /// The call chain being lowered, entry first.
    stack: Vec<FuncId>,
    done: HashMap<FuncId, usize>,
    /// Each helper's list parameters that go as data textures (texture and count), fixed by its
    /// first call: a helper's parameter has one form, so a call with the other form is refused.
    list_spills: HashMap<FuncId, Vec<usize>>,
    funcs: Vec<Func>,
    uniforms: Vec<Uniform>,
    param_uniforms: HashMap<bench_ir::ConstId, UniformId>,
    offset: u32,
    /// The structs and arrays made so far (a module with no uniforms or functions yet).
    types: Module,
    /// An IR aggregate type's GPU type, once made.
    tymap: HashMap<TypeId, GType>,
    /// The aggregate types being made: one met again holds itself.
    building: Vec<TypeId>,
    cur: Fcx<'p>,
}

/// How the author writes an integer type: the IR's `i32` is Bench's `int`.
pub(crate) fn source_int(t: IntTy) -> &'static str {
    match t {
        IntTy::I32 => "int",
        other => other.name(),
    }
}

impl<'p> Lowering<'p> {
    fn refuse(&mut self, code: Code, span: SrcSpan, message: impl Into<String>) {
        let via = self.stack.iter().skip(1).copied().collect();
        self.refused.push(NotLowered {
            code,
            span,
            message: message.into(),
            via,
        });
    }

    fn no_form(&mut self, span: SrcSpan, what: &str) {
        self.refuse(Code::R002, span, format!("{what} has no form on the GPU"));
    }

    /// The GPU type of an IR type, or the refusal at `span`.
    fn gty(&mut self, ty: TypeId, span: SrcSpan) -> Option<GType> {
        match self.prog.types.get(ty) {
            Some(Ty::Float(FloatTy::F32)) => Some(GType::F32),
            Some(Ty::Float(FloatTy::F64)) => {
                self.refuse(
                    Code::R001,
                    span,
                    "it holds an f64, so its meaning depends on f64 precision and a GPU has none; compute in f32",
                );
                None
            }
            Some(Ty::Int(IntTy::I32)) => Some(GType::I32),
            Some(Ty::Int(IntTy::U32)) => Some(GType::U32),
            Some(Ty::Int(t)) => {
                self.refuse(
                    Code::R002,
                    span,
                    format!(
                        "it holds a {}, and the GPU holds only int and u32 (widen it first)",
                        source_int(*t)
                    ),
                );
                None
            }
            Some(Ty::Bool) => Some(GType::Bool),
            Some(Ty::Vec(v)) if v.of == FloatTy::F32 => Some(GType::Vec(v.n)),
            Some(Ty::Vec(_)) => {
                self.refuse(Code::R001, span, "it holds a vector of f64; use vec2f, vec3f or vec4f");
                None
            }
            Some(Ty::Enum { .. }) => Some(GType::I32),
            Some(
                Ty::Record { .. }
                | Ty::Tuple(_)
                | Ty::Opt(_)
                | Ty::List { .. }
                | Ty::Union { .. }
                | Ty::Closures { .. },
            ) => self.agg_ty(ty, span),
            _ => {
                let shown = self.prog.types.show(ty);
                self.no_form(span, &format!("a value of type {shown}"));
                None
            }
        }
    }

    /// The entry function and, as they are reached, its callees.
    fn entry(&mut self, entry: Entry) -> Option<usize> {
        let f = self.prog.funcs.get(entry.func.index())?;
        if entry.captures > f.params.len() {
            self.refuse(
                Code::R002,
                func_span(f),
                format!(
                    "it takes {} parameters and {} captures were named",
                    f.params.len(),
                    entry.captures
                ),
            );
            return None;
        }
        let idx = self.function(entry.func, Some(entry.captures), &[])?;
        // The pixel's input is one vec2f and the color a vec4f or vec3f.
        let lowered = &self.funcs[idx];
        let span = lowered.span;
        let params_ok = self.role.input_ok(lowered.params, |i| lowered.vars[i].ty);
        let ret_ok = matches!(lowered.ret, GType::Vec(3) | GType::Vec(4));
        if !params_ok {
            self.refuse(Code::R002, span, self.role.input_message());
            return None;
        }
        if !ret_ok {
            self.refuse(Code::R002, span, "a shader's result must be a vec4f or a vec3f color");
            return None;
        }
        Some(idx)
    }

    /// Lowers `fid` (once) and gives its index in `funcs`. `entry_captures` is `Some` for the entry:
    /// its leading parameters are uniforms. `spill_params` names the function's list parameters that
    /// arrive as data textures (their texture and count), fixed by the first call.
    fn function(&mut self, fid: FuncId, entry_captures: Option<usize>, spill_params: &[usize]) -> Option<usize> {
        if let Some(i) = self.done.get(&fid) {
            return Some(*i);
        }
        if entry_captures.is_none() {
            self.list_spills.entry(fid).or_insert_with(|| spill_params.to_vec());
        }
        let f: &'p Function = self.prog.funcs.get(fid.index())?;
        self.stack.push(fid);
        let outer = std::mem::replace(
            &mut self.cur,
            Fcx {
                f: Some(f),
                proven: bench_ir::prove(self.prog, f),
                ..Fcx::default()
            },
        );
        let span = func_span(f);
        let mut ok = true;
        let mut params = 0;
        for (i, p) in f.params.iter().enumerate() {
            let Some(local) = f.local(p.local) else {
                ok = false;
                continue;
            };
            if p.mode == ParamMode::Inout {
                self.refuse(
                    Code::R002,
                    local.span,
                    "an `inout` parameter has no form on the GPU: take it by value and return the new value",
                );
                ok = false;
                continue;
            }
            if bench_ir::is_picture(self.prog, local.ty) {
                // A `Picture` is a texture and its size: a capture becomes one texture uniform and
                // two `int` uniforms; a function's parameter becomes three parameters (the call
                // site passes the texture and the two ints). The bytes are the page's to upload.
                if entry_captures.is_some_and(|c| i < c) {
                    let tex = self.capture_uniform(&local.name, GType::Texture(TexFormat::Rgba8), i);
                    let width = self.capture_uniform(&format!("{}_width", local.name), GType::I32, i);
                    let height = self.capture_uniform(&format!("{}_height", local.name), GType::I32, i);
                    self.cur
                        .captures
                        .insert(p.local, CaptureRef::Picture { tex, width, height });
                } else {
                    let tex = self.new_var(&local.name, GType::Texture(TexFormat::Rgba8));
                    let width = self.new_var(&format!("{}_width", local.name), GType::I32);
                    let height = self.new_var(&format!("{}_height", local.name), GType::I32);
                    params += 3;
                    self.cur.pictures.push((p.local, tex, width, height));
                }
                continue;
            }
            let Some(ty) = self.gty(local.ty, local.span) else {
                ok = false;
                continue;
            };
            if entry_captures.is_some_and(|c| i < c) {
                if let Some(sid) = self.list_struct(ty) {
                    if self.spill.contains(&i) {
                        match self.data_capture(&local.name, i, sid, local.span) {
                            Some(c) => {
                                self.cur.captures.insert(p.local, c);
                            }
                            None => ok = false,
                        }
                        continue;
                    }
                    let rows = self.types.rows_of(ty);
                    self.lists.push((i, rows));
                }
                let id = self.capture_uniform(&local.name, ty, i);
                self.cur.captures.insert(p.local, CaptureRef::Plain(id));
            } else if spill_params.contains(&i) && self.list_struct(ty).is_some() {
                // A spilled-list parameter: the texture and the count arrive as two parameters
                // (the call site passes a data texture's pair or its own parameter's pair). The
                // local reads as the texture's marker; only `.count`, an index and a loop take it
                // apart, and `escape::stray_texture` refuses any other read of it.
                let tex = self.new_var(&local.name, GType::Texture(TexFormat::Rgba32UI));
                let count = self.new_var(&format!("{}_count", local.name), GType::I32);
                params += 2;
                self.cur.spills.push((p.local, tex, count, ty));
            } else {
                let v = VarId(self.cur.vars.len() as u32);
                self.cur.vars.push(Var {
                    name: local.name.clone(),
                    ty,
                });
                self.cur.map.insert(p.local, v);
                params += 1;
            }
        }
        let ret = self.gty(f.result, span);
        let body = self.block(f.body);
        let mut stray = None;
        for (_, tex, _, _) in &self.cur.spills {
            if let Some(span) = escape::stray_texture(&body, *tex) {
                stray = Some((span, self.cur.vars[tex.0 as usize].name.clone()));
            }
        }
        let cur = std::mem::replace(&mut self.cur, outer);
        self.stack.pop();
        if let Some((span, name)) = stray {
            self.refuse(
                Code::R002,
                span,
                format!(
                    "the list `{name}` is held in a data texture, and a helper may only count it, index it or loop it: it cannot be returned, bound, stored or passed on"
                ),
            );
            ok = false;
        }
        let (ret, body) = (ret?, body);
        if !ok {
            return None;
        }
        let idx = self.funcs.len();
        self.funcs.push(Func {
            name: f.name.clone(),
            source: f.name.clone(),
            span,
            vars: cur.vars,
            params,
            ret,
            body,
        });
        self.done.insert(fid, idx);
        Some(idx)
    }

    /// The struct of `ty` when it is a bounded list.
    fn list_struct(&self, ty: GType) -> Option<StructId> {
        match ty {
            GType::Struct(s)
                if self
                    .types
                    .structs
                    .get(s.0 as usize)
                    .is_some_and(|d| d.kind == StructKind::List) =>
            {
                Some(s)
            }
            _ => None,
        }
    }

    /// A list capture held in a data texture: the texture uniform and the `int` count beside it. The items'
    /// words are the host's to upload as texels, in the word layout a list uniform has.
    fn data_capture(&mut self, leaf: &str, index: usize, list: StructId, span: SrcSpan) -> Option<CaptureRef> {
        let GType::Array(a) = self.types.structs.get(list.0 as usize)?.fields.get(1)?.ty else {
            return None;
        };
        let arr = *self.types.arrays.get(a.0 as usize)?;
        let shape = DataCapture {
            capture: index,
            tex: UniformId(0),
            count: UniformId(0),
            list,
            items: arr.len,
            words_per_item: self.types.words_of(arr.elem),
        };
        if shape.texture_size().is_none() {
            self.refuse(
                Code::R008,
                span,
                format!(
                    "`{leaf}` is {} items of {} words, more than a {DATA_TEXTURE_SIDE} by {DATA_TEXTURE_SIDE} data texture holds; a smaller `max`",
                    arr.len, shape.words_per_item
                ),
            );
            return None;
        }
        let tex = self.capture_uniform(leaf, GType::Texture(TexFormat::Rgba32UI), index);
        self.uniforms[tex.0 as usize].list = Some(list);
        self.capture_uniform(&format!("{leaf}_count"), GType::I32, index);
        Some(CaptureRef::Data {
            tex,
            list: GType::Struct(list),
        })
    }

    fn capture_uniform(&mut self, leaf: &str, ty: GType, index: usize) -> UniformId {
        self.add_uniform(leaf, ty, UniformSource::Capture(index))
    }

    fn new_var(&mut self, name: &str, ty: GType) -> VarId {
        let v = VarId(self.cur.vars.len() as u32);
        self.cur.vars.push(Var {
            name: name.to_string(),
            ty,
        });
        v
    }

    fn add_uniform(&mut self, leaf: &str, ty: GType, source: UniformSource) -> UniformId {
        let id = UniformId(self.uniforms.len() as u32);
        self.uniforms.push(Uniform {
            name: leaf.to_string(),
            leaf: leaf.to_string(),
            ty,
            count: 1,
            list: None,
            offset: self.offset,
            source,
        });
        self.offset += self.types.words_of(ty);
        id
    }

    /// The uniform for a top-level param's `value`, made on first read.
    fn param_uniform(&mut self, konst: bench_ir::ConstId, ty: GType) -> UniformId {
        if let Some(id) = self.param_uniforms.get(&konst) {
            return *id;
        }
        let leaf = self
            .prog
            .consts
            .get(konst.index())
            .map_or("param", |c| c.name.as_str())
            .to_string();
        let id = self.add_uniform(&leaf, ty, UniformSource::Param(konst));
        self.param_uniforms.insert(konst, id);
        id
    }

    fn var_of(&mut self, local: LocalId, span: SrcSpan) -> Option<VarId> {
        if let Some(v) = self.cur.map.get(&local) {
            return Some(*v);
        }
        let l = self.cur.f?.local(local)?;
        let (name, lty) = (l.name.clone(), l.ty);
        let ty = self.gty(lty, span)?;
        let v = VarId(self.cur.vars.len() as u32);
        self.cur.vars.push(Var { name, ty });
        self.cur.map.insert(local, v);
        Some(v)
    }
}

/// A function's place: its first parameter's, else its first statement's.
fn func_span(f: &Function) -> SrcSpan {
    f.params
        .first()
        .and_then(|p| f.local(p.local))
        .map(|l| l.span)
        .or_else(|| {
            f.block(f.body)
                .and_then(|b| b.first())
                .and_then(|s| f.stmt(*s))
                .map(|s| s.span)
        })
        .unwrap_or(SrcSpan::new(0, 0, 0))
}

/// Gives every uniform, function and variable its legal, unique name. Uniforms are `u_<leaf>`;
/// functions and variables avoid GLSL's words, each other and the emitter's prefixes.
fn assign_names(m: &mut Module) {
    let mut taken: HashSet<String> = HashSet::new();
    for u in &mut m.uniforms {
        let mut local = HashSet::new();
        let base = safe_name(&u.leaf, &mut local);
        let mut name = format!("u_{base}");
        while taken.contains(&name) {
            name.push('_');
        }
        taken.insert(name.clone());
        u.name = name;
    }
    for s in &mut m.structs {
        s.name = safe_name(&s.name, &mut taken);
        let mut fields = HashSet::new();
        for f in &mut s.fields {
            f.name = safe_name(&f.name, &mut fields);
        }
    }
    for f in &mut m.funcs {
        f.name = safe_name(&f.source, &mut taken);
    }
    for f in &mut m.funcs {
        let mut scope = taken.clone();
        for v in &mut f.vars {
            v.name = safe_name(&v.name, &mut scope);
        }
    }
}
