#version 300 es
precision highp float;
precision highp int;

uniform float u_cx;
uniform float u_cy;
uniform float u_angle;
uniform vec2 wb_resolution;
out vec4 wb_color;

float pmod(float x, float n) {
  return x - (n * floor(x / n));
}

vec4 grid(vec2 q) {
  float gx = pmod(q.x, 10.0);
  float gy = pmod(q.y, 10.0);
  bool c = pmod(floor(q.x / 10.0), 5.0) == 0.0;
  bool c_ = c ? (gx < 1.2) : false;
  bool r;
  if (c_) {
    r = true;
  } else {
    bool c_1 = pmod(floor(q.y / 10.0), 5.0) == 0.0;
    r = c_1 ? (gy < 1.2) : false;
  }
  bool major = r;
  if (major) {
    return vec4(0.886, 0.0, 0.102, 1.0);
  }
  bool c_2 = gx < 1.0;
  if (c_2 ? true : (gy < 1.0)) {
    return vec4(0.45, 0.45, 0.45, 1.0);
  }
  if (length(q - vec2(75.0, 75.0)) < 20.0) {
    return vec4(0.84, 0.84, 0.84, 1.0);
  }
  return vec4(1.0, 1.0, 1.0, 1.0);
}

vec4 lambda_0_shade_0(vec2 uv) {
  float r = 63.0;
  vec2 c = vec2(u_cx, u_cy);
  vec2 d = (uv * 150.0) - c;
  float dist = length(d);
  if (dist < r) {
    float pc = (r - dist) / r;
    float th = (pc * pc) * u_angle;
    float s = sin(th);
    float co = cos(th);
    d = vec2((d.x * co) - (d.y * s), (d.x * s) + (d.y * co));
  }
  return grid(d + c);
}

void main() {
  vec2 wb_uv = gl_FragCoord.xy / wb_resolution;
  wb_color = lambda_0_shade_0(wb_uv);
}
