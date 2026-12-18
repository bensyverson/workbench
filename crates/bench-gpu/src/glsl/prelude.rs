//! The guarded spellings: GLSL functions the emitter writes where GLSL leaves undefined what
//! Bench defines (`pow` with a negative base, `sqrt` of a negative number, `atan2(0, 0)`, `asin` past 1, `cbrt` of a negative number, ...), or
//! has no function of Bench's meaning (`roundHalfUp`, Bench's `mix` and `normalize`). NaN is best
//! effort: GLSL ES 3.00 does not promise `isnan` or NaN propagation, so a guard builds one from
//! its bits and a program that depends on a NaN's identity can differ.

use super::text::glsl_type;
use crate::lir::{Builtin, GType};

const NAN: &str = "uintBitsToFloat(0x7fc00000u)";
const INF: &str = "uintBitsToFloat(0x7f800000u)";

#[derive(Default)]
pub struct Preludes {
    /// (function name, argument type) in first-use order.
    items: Vec<(&'static str, Option<GType>)>,
}

impl Preludes {
    pub fn need(&mut self, name: &'static str, _b: Builtin, ty: Option<GType>) {
        // Only the overloaded ones depend on the type.
        let ty = matches!(name, "wb_mix" | "wb_normalize").then_some(ty).flatten();
        if !self.items.contains(&(name, ty)) {
            self.items.push((name, ty));
        }
    }

    /// `wb_word`, the read of one word of a data texture.
    pub fn need_word(&mut self) {
        if !self.items.contains(&("wb_word", None)) {
            self.items.push(("wb_word", None));
        }
    }

    /// The prelude blocks in first-use order, each with its name.
    pub fn blocks(&self) -> Vec<(&'static str, String)> {
        self.items.iter().map(|(name, ty)| (*name, text(name, *ty))).collect()
    }
}

fn text(name: &str, ty: Option<GType>) -> String {
    let g = |t: Option<GType>| glsl_type(t.unwrap_or(GType::F32));
    match name {
        "wb_pow" => format!(
            "float wb_pow(float x, float y) {{
  if (y == 0.0) {{ return 1.0; }}
  if (x == 0.0) {{ return y > 0.0 ? 0.0 : (y < 0.0 ? {INF} : y); }}
  if (x < 0.0) {{
    if (y != floor(y)) {{ return {NAN}; }}
    float m = pow(-x, y);
    return mod(y, 2.0) == 1.0 ? -m : m;
  }}
  return pow(x, y);
}}
"
        ),
        "wb_sqrt" => format!("float wb_sqrt(float x) {{\n  return x < 0.0 ? {NAN} : sqrt(x);\n}}\n"),
        "wb_log" => format!(
            "float wb_log(float x) {{\n  if (x < 0.0) {{ return {NAN}; }}\n  if (x == 0.0) {{ return -{INF}; }}\n  return log(x);\n}}\n"
        ),
        "wb_atan2" => "float wb_atan2(float y, float x) {\n  return (x == 0.0 && y == 0.0) ? 0.0 : atan(y, x);\n}\n".to_string(),
        "wb_asin" => format!("float wb_asin(float x) {{\n  return abs(x) > 1.0 ? {NAN} : asin(x);\n}}\n"),
        "wb_acos" => format!("float wb_acos(float x) {{\n  return abs(x) > 1.0 ? {NAN} : acos(x);\n}}\n"),
        "wb_cbrt" => "float wb_cbrt(float x) {\n  return x == 0.0 ? x : sign(x) * pow(abs(x), 1.0 / 3.0);\n}\n".to_string(),
        "wb_round_half_up" => {
            "float wb_round_half_up(float x) {\n  float r = floor(x);\n  return x - r >= 0.5 ? r + 1.0 : r;\n}\n".to_string()
        }
        "wb_round_half_away" => "float wb_round_half_away(float x) {\n  float a = abs(x);\n  float r = floor(a);\n  float m = a - r >= 0.5 ? r + 1.0 : r;\n  return x < 0.0 ? -m : m;\n}\n".to_string(),
        "wb_mix" => {
            let t = g(ty);
            format!("{t} wb_mix({t} a, {t} b, float t) {{\n  return a + (b - a) * t;\n}}\n")
        }
        "wb_normalize" => {
            let t = g(ty);
            format!("{t} wb_normalize({t} v) {{\n  return v / length(v);\n}}\n")
        }
        // four words to a texel, 2048 texels to a row; a word past the texture is zero, as the zero-filled
        // items of a list are
        "wb_word" => "uint wb_word(highp usampler2D t, int w) {\n  ivec2 s = textureSize(t, 0);\n  if (w < 0 || w >= s.x * s.y * 4) { return 0u; }\n  int k = w >> 2;\n  return texelFetch(t, ivec2(k & 2047, k >> 11), 0)[w & 3];\n}\n".to_string(),
        _ => String::new(),
    }
}
