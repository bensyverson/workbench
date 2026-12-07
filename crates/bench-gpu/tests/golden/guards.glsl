#version 300 es
precision highp float;
precision highp int;

uniform vec2 wb_resolution;
out vec4 wb_color;

float wb_pow(float x, float y) {
  if (y == 0.0) { return 1.0; }
  if (x == 0.0) { return y > 0.0 ? 0.0 : (y < 0.0 ? uintBitsToFloat(0x7f800000u) : y); }
  if (x < 0.0) {
    if (y != floor(y)) { return uintBitsToFloat(0x7fc00000u); }
    float m = pow(-x, y);
    return mod(y, 2.0) == 1.0 ? -m : m;
  }
  return pow(x, y);
}

float wb_sqrt(float x) {
  return x < 0.0 ? uintBitsToFloat(0x7fc00000u) : sqrt(x);
}

float wb_log(float x) {
  if (x < 0.0) { return uintBitsToFloat(0x7fc00000u); }
  if (x == 0.0) { return -uintBitsToFloat(0x7f800000u); }
  return log(x);
}

float wb_atan2(float y, float x) {
  return (x == 0.0 && y == 0.0) ? 0.0 : atan(y, x);
}

float wb_round_half_up(float x) {
  float r = floor(x);
  return x - r >= 0.5 ? r + 1.0 : r;
}

float wb_round_half_away(float x) {
  float a = abs(x);
  float r = floor(a);
  float m = a - r >= 0.5 ? r + 1.0 : r;
  return x < 0.0 ? -m : m;
}

vec3 wb_normalize(vec3 v) {
  return v / length(v);
}

vec3 wb_mix(vec3 a, vec3 b, float t) {
  return a + (b - a) * t;
}

int u32_to_int() {
  return 31;
}

float guards(float x, float y, int i, uint u, vec3 v) {
  float a = ((wb_pow(x, y) + wb_sqrt(x)) + wb_log(y)) + wb_atan2(x, y);
  float b = (((wb_round_half_up(x) + wb_round_half_away(y)) + roundEven(x)) + length(vec2(x, y))) + length(vec3(x, y, 1.0));
  float c = (((length(wb_normalize(v)) + dot(wb_mix(v, v, 0.5), v)) + 3.1415927) + (uintBitsToFloat(0x7f800000u) * 0.0)) + uintBitsToFloat(0x7fc00000u);
  float d = (float((i << (u32_to_int() & 31)) + (i >> (3 & 31))) + float(u << (i & 31))) + float((-2147483647 - 1));
  return (((((((a + b) + c) + d) + 0.1) + 1e-7) + 123456790.0) + (-0.0)) + 1e20;
}

vec4 p(vec2 uv) {
  return vec4(guards(1.0, 2.0, 3, 4u, vec3(1.0, 2.0, 3.0)), 0.0, 0.0, 1.0);
}

void main() {
  vec2 wb_uv = gl_FragCoord.xy / wb_resolution;
  wb_color = p(wb_uv);
}
