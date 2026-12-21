//! A verified [`Module`] as the text of a GLSL ES 3.00 fragment shader, a line map (every line says
//! where it came from) and the uniform table. The generated `main` fills the pixel input with
//! `gl_FragCoord.xy / wb_resolution` (the unit square, y up, sampled at the pixel center), or, for
//! [`emit_framed`], with that point mapped into a frame the host gives (`wb_frame`), and writes the
//! color to `wb_color`.

mod prelude;
mod structs;
mod text;

use crate::lir::*;
use crate::role::{ACC, PASS, PASSES, Role};
use bench_ir::SrcSpan;
use prelude::Preludes;
use text::{Printer, declare, type_name};

/// The emitter's own names: the shader's resolution, the frame of a framed shader and its output.
pub const RESOLUTION: &str = "wb_resolution";
/// `vec4(x0, y0, dx, dy)`: the pixel at `p` of `wb_resolution` shows the point `(x0, y0) + p / wb_resolution * (dx, dy)`.
pub const FRAME: &str = "wb_frame";
pub const OUTPUT: &str = "wb_color";

/// Where one line of the shader came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineOrigin {
    /// A function's statement or header: the Bench function it came from and the span.
    Source { func: String, span: SrcSpan },
    /// A guarded spelling the emitter wrote (`wb_pow`).
    Prelude(&'static str),
    /// The shader's own scaffolding: version, precision, declarations, `main`.
    Scaffold,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Glsl {
    pub source: String,
    /// One per line of `source`.
    pub lines: Vec<LineOrigin>,
    /// The uniform table, which the host fills (see [`Uniform`]).
    pub uniforms: Vec<Uniform>,
}

impl Glsl {
    /// The line map as text, one shader line per row, for goldens and for people:
    /// `<n> | <line>  <- <function> <file>:<start>..<end>`, `prelude <name>` or `-`.
    pub fn show_line_map(&self) -> String {
        let text: Vec<&str> = self.source.trim_end_matches('\n').split('\n').collect();
        let width = text.len().to_string().len();
        let mut out = String::new();
        for (i, (line, origin)) in text.iter().zip(&self.lines).enumerate() {
            let from = match origin {
                LineOrigin::Source { func, span } => {
                    format!("{func} {}:{}..{}", span.file.0, span.range.start, span.range.end)
                }
                LineOrigin::Prelude(name) => format!("prelude {name}"),
                LineOrigin::Scaffold => "-".to_string(),
            };
            out.push_str(format!("{:>width$} | {line}  <- {from}\n", i + 1).trim_end());
            out.push('\n');
        }
        out
    }

    /// The origin of 1-based line `n`, as a driver's error log names it.
    pub fn origin(&self, line: usize) -> Option<&LineOrigin> {
        line.checked_sub(1).and_then(|i| self.lines.get(i))
    }
}

/// Emits `m`, which must have passed [`crate::verify`]: the pixel's input is the unit square, y up.
pub fn emit(m: &Module) -> Glsl {
    emit_with(m, false, Role::Pixel)
}

/// Emits `m` with the pixel's input in a frame the host sets (`wb_frame`, a `vec4` beside `wb_resolution`, neither in the
/// uniform table): a surface's own units (VIEWS.md `[gpu.pixel]`). The same functions as [`emit`], another `main`.
pub fn emit_framed(m: &Module) -> Glsl {
    emit_with(m, true, Role::Pixel)
}

/// Emits `m` as one of an accumulating surface's two programs ([`Role`]): the pass program adds the shader's color at the
/// frame's point and the pass index (`wb_pass`) to the sum so far (`wb_acc`, the pixel's texel), and the show program draws
/// `show(sum / wb_passes)`. A [`Role::Pixel`] module is [`emit_framed`]'s.
pub fn emit_role(m: &Module, role: Role) -> Glsl {
    emit_with(m, true, role)
}

fn emit_with(m: &Module, framed: bool, role: Role) -> Glsl {
    let mut body = Lines::default();
    let mut preludes = Preludes::default();
    for f in &m.funcs {
        body.blank();
        function(m, f, &mut preludes, &mut body);
    }
    let mut out = Lines::default();
    out.scaffold("#version 300 es");
    out.scaffold("precision highp float;");
    out.scaffold("precision highp int;");
    // a fragment shader's `sampler2D` defaults to `lowp`: say it, but only where there is one, so a
    // program without a texture keeps the text it always had
    if role != Role::Pixel
        || m.uniforms
            .iter()
            .any(|u| u.ty.is_texture() && u.ty != GType::Texture(TexFormat::Rgba32UI))
    {
        out.scaffold("precision highp sampler2D;");
    }
    if m.uniforms.iter().any(|u| u.ty == GType::Texture(TexFormat::Rgba32UI)) {
        out.scaffold("precision highp usampler2D;");
    }
    out.scaffold("");
    for (s, _) in m.structs.iter().zip(structs::named(m)).filter(|(_, named)| *named) {
        out.scaffold(&format!("struct {} {{", s.name));
        for f in &s.fields {
            out.scaffold(&format!("  {};", declare(m, f.ty, &f.name)));
        }
        out.scaffold("};");
    }
    for u in &m.uniforms {
        out.scaffold(&format!("uniform {} {};", type_name(m, u.ty), u.name));
    }
    if role != Role::Show {
        out.scaffold(&format!("uniform vec2 {RESOLUTION};"));
    }
    if framed && role != Role::Show {
        out.scaffold(&format!("uniform vec4 {FRAME};"));
    }
    match role {
        Role::Pixel => {}
        Role::Pass => {
            out.scaffold(&format!("uniform sampler2D {ACC};"));
            out.scaffold(&format!("uniform int {PASS};"));
        }
        Role::Show => {
            out.scaffold(&format!("uniform sampler2D {ACC};"));
            out.scaffold(&format!("uniform float {PASSES};"));
        }
    }
    out.scaffold(&format!("out vec4 {OUTPUT};"));
    for (name, block) in preludes.blocks() {
        out.blank();
        for line in block.trim_end_matches('\n').split('\n') {
            out.push(line.to_string(), LineOrigin::Prelude(name));
        }
    }
    out.append(body);
    out.blank();
    out.scaffold("void main() {");
    if role != Role::Show {
        out.scaffold(&if framed {
            format!("  vec2 wb_uv = {FRAME}.xy + gl_FragCoord.xy / {RESOLUTION} * {FRAME}.zw;")
        } else {
            format!("  vec2 wb_uv = gl_FragCoord.xy / {RESOLUTION};")
        });
    }
    if let Some(e) = m.entry() {
        let call = match role {
            Role::Pixel => format!("{}(wb_uv)", e.name),
            Role::Pass => format!("{}(wb_uv, {PASS})", e.name),
            Role::Show => format!("{}(texelFetch({ACC}, ivec2(gl_FragCoord.xy), 0) / {PASSES})", e.name),
        };
        let color = if e.ret == GType::Vec(3) {
            format!("vec4({call}, 1.0)")
        } else {
            call
        };
        let value = match role {
            Role::Pass => format!("texelFetch({ACC}, ivec2(gl_FragCoord.xy), 0) + {color}"),
            _ => color,
        };
        out.scaffold(&format!("  {OUTPUT} = {value};"));
    }
    out.scaffold("}");
    let (source, lines) = out.finish();
    Glsl {
        source,
        lines,
        uniforms: m.uniforms.clone(),
    }
}

#[derive(Default)]
struct Lines {
    text: Vec<String>,
    map: Vec<LineOrigin>,
}

impl Lines {
    fn push(&mut self, line: String, origin: LineOrigin) {
        self.text.push(line);
        self.map.push(origin);
    }
    fn scaffold(&mut self, line: &str) {
        self.push(line.to_string(), LineOrigin::Scaffold);
    }
    fn blank(&mut self) {
        self.scaffold("");
    }
    fn append(&mut self, other: Lines) {
        self.text.extend(other.text);
        self.map.extend(other.map);
    }
    fn finish(self) -> (String, Vec<LineOrigin>) {
        (format!("{}\n", self.text.join("\n")), self.map)
    }
}

struct Fn<'a> {
    m: &'a Module,
    f: &'a Func,
    preludes: &'a mut Preludes,
    out: &'a mut Lines,
    /// Loop bounds hoisted so far, which names the next `wb_end<n>`.
    ends: u32,
}

fn function(m: &Module, f: &Func, preludes: &mut Preludes, out: &mut Lines) {
    let params: Vec<String> = f.vars[..f.params].iter().map(|p| declare(m, p.ty, &p.name)).collect();
    let mut cx = Fn {
        m,
        f,
        preludes,
        out,
        ends: 0,
    };
    cx.line(
        format!("{} {}({}) {{", type_name(m, f.ret), f.name, params.join(", ")),
        f.span,
    );
    cx.block(&f.body, 1);
    cx.line("}".to_string(), f.span);
}

impl Fn<'_> {
    fn line(&mut self, text: String, span: SrcSpan) {
        self.out.push(
            text,
            LineOrigin::Source {
                func: self.f.source.clone(),
                span,
            },
        );
    }

    fn top(&mut self, e: &Expr) -> String {
        Printer {
            m: self.m,
            f: self.f,
            preludes: self.preludes,
        }
        .top(e)
    }

    fn var(&self, v: VarId) -> &Var {
        &self.f.vars[v.0 as usize]
    }

    fn block(&mut self, stmts: &[Stmt], depth: usize) {
        let pad = "  ".repeat(depth);
        for s in stmts {
            let span = s.span;
            match &s.kind {
                StmtKind::Let(v, value) => {
                    let (ty, name) = (type_name(self.m, self.var(*v).ty), self.var(*v).name.clone());
                    let text = match value {
                        Some(e) => format!("{pad}{ty} {name} = {};", self.top(e)),
                        None => format!("{pad}{ty} {name};"),
                    };
                    self.line(text, span);
                }
                StmtKind::Set {
                    var,
                    index,
                    fields,
                    comp,
                    value,
                } => {
                    let mut name = self.var(*var).name.clone();
                    let mut ty = self.var(*var).ty;
                    if let Some(i) = index {
                        // A store into a list item: the list's items array, then the element.
                        if let GType::Struct(s) = ty
                            && let Some(f) = self
                                .m
                                .structs
                                .get(s.0 as usize)
                                .and_then(|d| d.fields.iter().find(|f| matches!(f.ty, GType::Array(_))))
                        {
                            name = format!("{name}.{}", f.name);
                            ty = f.ty;
                        }
                        if let GType::Array(a) = ty
                            && let Some(d) = self.m.arrays.get(a.0 as usize)
                        {
                            ty = d.elem;
                        }
                        name = format!("{name}[{}]", self.top(i));
                    }
                    for i in fields {
                        if let GType::Struct(s) = ty
                            && let Some(f) = self.m.structs.get(s.0 as usize).and_then(|d| d.fields.get(*i as usize))
                        {
                            name = format!("{name}.{}", f.name);
                            ty = f.ty;
                        }
                    }
                    let place = match comp {
                        Some(i) => format!("{name}.{}", ['x', 'y', 'z', 'w'][*i as usize % 4]),
                        None => name,
                    };
                    let text = format!("{pad}{place} = {};", self.top(value));
                    self.line(text, span);
                }
                StmtKind::If { cond, then, els } => {
                    let text = format!("{pad}if ({}) {{", self.top(cond));
                    self.line(text, span);
                    self.block(then, depth + 1);
                    if !els.is_empty() {
                        self.line(format!("{pad}}} else {{"), span);
                        self.block(els, depth + 1);
                    }
                    self.line(format!("{pad}}}"), span);
                }
                StmtKind::For { var, start, end, body } => {
                    let (ty, name) = (type_name(self.m, self.var(*var).ty), self.var(*var).name.clone());
                    let start_text = self.top(start);
                    let end_text = self.top(end);
                    // `end` is evaluated once: only a literal or a uniform may stand in the test.
                    let stable = matches!(end.kind, ExprKind::I32(_) | ExprKind::U32(_) | ExprKind::Uniform(_));
                    let text = if stable {
                        format!("{pad}for ({ty} {name} = {start_text}; {name} < {end_text}; {name}++) {{")
                    } else {
                        self.ends += 1;
                        let bound = format!("wb_end{}", self.ends);
                        format!(
                            "{pad}for ({ty} {name} = {start_text}, {bound} = {end_text}; {name} < {bound}; {name}++) {{"
                        )
                    };
                    self.line(text, span);
                    self.block(body, depth + 1);
                    self.line(format!("{pad}}}"), span);
                }
                StmtKind::Break => self.line(format!("{pad}break;"), span),
                StmtKind::Continue => self.line(format!("{pad}continue;"), span),
                StmtKind::Return(e) => {
                    let text = format!("{pad}return {};", self.top(e));
                    self.line(text, span);
                }
            }
        }
    }
}
