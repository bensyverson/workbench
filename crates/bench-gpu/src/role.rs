//! What an entry function is for. A surface's shader takes the pixel's point. An accumulating surface
//! (`accumulate`, VIEWS.md `[gpu.accumulate]`) is two programs the page runs: the **pass** program adds
//! `shader(point, pass)` to the sum so far, and the **show** program draws `show(sum / passes)`.

use crate::lir::GType;

/// The sampler the sum so far is read through: an `RGBA32F` texture the page owns and ping-pongs.
pub const ACC: &str = "wb_acc";
/// The pass index, an `int` the page sets before each pass (never in the table's words).
pub const PASS: &str = "wb_pass";
/// How many passes the sum holds, a `float` (`n` is exact in `f32` below 2^24), set before the display.
pub const PASSES: &str = "wb_passes";

/// The shape an entry function must have after its captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// `(vec2f) -> vec4f`: a surface's shader.
    Pixel,
    /// `(vec2f, int) -> vec4f`: an accumulating surface's shader, the point and the pass index.
    Pass,
    /// `(vec4f) -> vec4f`: an accumulating surface's `show`, run on the mean.
    Show,
}

impl Role {
    /// Whether a function of `params` parameters after its captures, the `i`th of type `ty(i)`, has this role's input.
    pub(crate) fn input_ok(self, params: usize, ty: impl Fn(usize) -> GType) -> bool {
        match self {
            Role::Pixel => params == 1 && ty(0) == GType::Vec(2),
            Role::Pass => params == 2 && ty(0) == GType::Vec(2) && ty(1) == GType::I32,
            Role::Show => params == 1 && ty(0) == GType::Vec(4),
        }
    }

    pub(crate) fn input_message(self) -> &'static str {
        match self {
            Role::Pixel => "the pixel input must be exactly one vec2f after the captures (the position)",
            Role::Pass => {
                "an accumulating surface's shader takes exactly a vec2f and an int after the captures (the position and the pass index)"
            }
            Role::Show => "an accumulating surface's `show` takes exactly one vec4f after the captures (the mean)",
        }
    }
}

/// The display program of an accumulating surface with no `show`: the sum over the passes, divided once, drawn as it is.
pub fn emit_mean() -> crate::Glsl {
    use crate::glsl::LineOrigin;
    let source = format!(
        "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n\nuniform sampler2D {ACC};\nuniform float {PASSES};\nout vec4 {out};\n\nvoid main() {{\n  {out} = texelFetch({ACC}, ivec2(gl_FragCoord.xy), 0) / {PASSES};\n}}\n",
        out = crate::OUTPUT
    );
    let lines = vec![LineOrigin::Scaffold; source.trim_end_matches('\n').split('\n').count()];
    crate::Glsl {
        source,
        lines,
        uniforms: Vec::new(),
    }
}
