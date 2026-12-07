//! Identifiers the LIR may hold: legal in GLSL ES 3.00 and never colliding with what a backend or
//! the emitter owns. A Bench name (`lambda λ@0:382`, `f.0`, `float`) is made one by [`safe_name`].

use std::collections::HashSet;

/// GLSL ES 3.00 keywords and the words it reserves for later.
const KEYWORDS: &str = "attribute const uniform varying break continue do for while switch case default if else in out inout float int void bool true false \
invariant discard return mat2 mat3 mat4 mat2x2 mat2x3 mat2x4 mat3x2 mat3x3 mat3x4 mat4x2 mat4x3 mat4x4 vec2 vec3 vec4 ivec2 ivec3 ivec4 bvec2 bvec3 bvec4 \
uint uvec2 uvec3 uvec4 lowp mediump highp precision sampler2D sampler3D samplerCube sampler2DShadow samplerCubeShadow sampler2DArray sampler2DArrayShadow \
isampler2D isampler3D isamplerCube isampler2DArray usampler2D usampler3D usamplerCube usampler2DArray struct centroid flat smooth layout patch sample \
subroutine common partition active asm class union enum typedef template this resource goto inline noinline public static extern external interface long \
short double half fixed unsigned superp input output hvec2 hvec3 hvec4 fvec2 fvec3 fvec4 dvec2 dvec3 dvec4 sampler1D sampler3DRect sampler2DRect \
sampler1DShadow sampler2DRectShadow sizeof cast namespace using filter \
coherent volatile restrict readonly writeonly atomic_uint noperspective packed shared buffer row_major column_major \
image1D image1DArray image2D image2DArray image3D imageBuffer imageCube iimage1D iimage1DArray iimage2D iimage2DArray iimage3D iimageBuffer iimageCube \
uimage1D uimage1DArray uimage2D uimage2DArray uimage3D uimageBuffer uimageCube \
sampler1DArray sampler1DArrayShadow isampler1D isampler1DArray isampler2DRect isamplerBuffer usampler1D usampler1DArray usampler2DRect usamplerBuffer \
samplerBuffer sampler2DMS sampler2DMSArray isampler2DMS isampler2DMSArray usampler2DMS usampler2DMSArray";

/// The built-in functions: a variable or function of the same name would hide or redefine one.
const BUILTINS: &str = "radians degrees sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh pow exp log exp2 log2 sqrt inversesqrt abs sign floor trunc round \
roundEven ceil fract mod modf min max clamp mix step smoothstep isnan isinf floatBitsToInt floatBitsToUint intBitsToFloat uintBitsToFloat length distance dot \
cross normalize faceforward reflect refract matrixCompMult outerProduct transpose determinant inverse lessThan lessThanEqual greaterThan greaterThanEqual \
equal notEqual any all not texture textureProj textureLod textureSize texelFetch dFdx dFdy fwidth main packSnorm2x16 unpackSnorm2x16 packUnorm2x16 \
unpackUnorm2x16 packHalf2x16 unpackHalf2x16 textureGrad textureOffset textureProjLod textureProjGrad textureProjOffset textureLodOffset textureGradOffset \
textureProjLodOffset textureProjGradOffset texelFetchOffset";

/// What the emitter and the uniforms own, and what GLSL reserves (`GL_` for the preprocessor's
/// macros such as `GL_ES`): a name beginning with one is never a local's or a function's.
pub const OWNED_PREFIXES: [&str; 4] = ["u_", "wb_", "gl_", "GL_"];

fn is_reserved(name: &str) -> bool {
    KEYWORDS
        .split_whitespace()
        .chain(BUILTINS.split_whitespace())
        .any(|w| w == name)
}

/// Why `name` cannot be an identifier here, or `None` when it can.
pub fn identifier_problem(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if !first_ok || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some("is not made of letters, digits and underscores, or begins with a digit".into());
    }
    if name.contains("__") {
        return Some("has a double underscore, which GLSL reserves".into());
    }
    if is_reserved(name) {
        return Some("is a GLSL keyword or built-in function".into());
    }
    OWNED_PREFIXES
        .iter()
        .find(|p| name.starts_with(**p))
        .map(|p| format!("begins with {p}, which the emitter and the uniforms own"))
}

/// A legal identifier for `raw` that is not in `taken` (which it joins).
pub fn safe_name(raw: &str, taken: &mut HashSet<String>) -> String {
    let mut name = String::new();
    let mut last_underscore = false;
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c);
            last_underscore = false;
        } else if !last_underscore {
            name.push('_');
            last_underscore = true;
        }
    }
    let mut name = name.trim_end_matches('_').to_string();
    if name.is_empty() {
        name = "v".into();
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    if OWNED_PREFIXES.iter().any(|p| name.starts_with(p)) {
        name.insert_str(0, "x_");
    }
    if is_reserved(&name) || taken.contains(&name) || name.contains("__") {
        let base = name.replace("__", "_");
        let base = base.trim_end_matches('_');
        let base = if base.is_empty() { "v" } else { base };
        let mut n = 0u32;
        loop {
            let candidate = if n == 0 {
                format!("{base}_")
            } else {
                format!("{base}_{n}")
            };
            if !is_reserved(&candidate) && !taken.contains(&candidate) && !candidate.contains("__") {
                name = candidate;
                break;
            }
            n += 1;
        }
    }
    taken.insert(name.clone());
    name
}
