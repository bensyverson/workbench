#version 300 es
precision highp float;
precision highp int;

struct Disc {
  vec2 c;
  float r;
  bool on;
};
struct List_of_Disc_max_4 {
  int count;
  Disc items[4];
};
struct Optional_f32 {
  bool some;
  float value;
};
struct Mark {
  int tag;
  float ring_w;
};
uniform List_of_Disc_max_4 u_ds;
uniform Optional_f32 u_gain;
uniform vec2 wb_resolution;
out vec4 wb_color;

Mark mark(Disc d, int m) {
  if (m == 1) {
    return Mark(1, 0.0);
  }
  if (d.r > 0.2) {
    return Mark(0, d.r * 0.5);
  }
  return Mark(2, 0.0);
}

float weight(Mark k) {
  float r;
  Mark m = k;
  if (m.tag == 0) {
    float w = m.ring_w;
    r = w;
  } else {
    if (m.tag == 1) {
      r = 1.0;
    } else {
      r = 0.0;
    }
  }
  return r;
}

vec4 view(vec2 uv) {
  float acc = 0.0;
  for (int i = 0, wb_end1 = u_ds.count; i < wb_end1; i++) {
    Disc d = u_ds.items[i];
    if (!d.on) {
      continue;
    }
    if (length(uv - d.c) < d.r) {
      float v = weight(mark(d, 0));
      acc = acc + v;
    }
  }
  for (int i_ = 0, wb_end2 = u_ds.count; i_ < wb_end2; i_++) {
    acc = acc + (u_ds.items[i_].r * 0.0625);
  }
  float t = acc;
  Optional_f32 t_ = u_gain;
  return vec4(t * ((!t_.some) ? 1.0 : t_.value), float(u_ds.count), 0.0, 1.0);
}

void main() {
  vec2 wb_uv = gl_FragCoord.xy / wb_resolution;
  wb_color = view(wb_uv);
}
