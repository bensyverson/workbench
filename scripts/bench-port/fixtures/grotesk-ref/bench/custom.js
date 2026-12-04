// @ts-nocheck: Bench, read by the kit from this text
// The reference's custom glyphs. Never given to a leg.
import { flatten } from "./prims.js";
import { vs, hbMid, oval, shoulder } from "./parts.js";

function heightOf(F, name) {
  if (name === "descender") return F.D;
  if (name === "baseline") return 0;
  if (name === "xMid") return F.x / 2;
  if (name === "xHeight") return F.x;
  if (name === "capMid") return F.C / 2;
  if (name === "capHeight") return F.C;
  return F.A;
}

// String.fromCodePoint: a character above U+FFFF is two UTF-16 units.
function character(code) {
  if (code < 65536) return fromUtf16Codes([code], 0);
  const v = code - 65536;
  return fromUtf16Codes([55296 + Math.floor(v / 1024), 56320 + (v % 1024)], 0);
}

function add(c, more) {
  for (const k of more) c.push(k);
}

export function customGlyph(F, g) {
  const c = [];
  let ch = "";
  for (const call of g.calls) {
    const a = call.args[0];
    if (a == null) continue;
    const x = a.x ?? 0;
    const x0 = a.x0 ?? 0;
    const x1 = a.x1 ?? 0;
    const from = a.from ?? "baseline";
    const to = a.to ?? "baseline";
    if (call.slot === "metrics") ch = character(a.code ?? 0);
    else if (call.slot === "stem") add(c, vs(F, x * F.w, heightOf(F, from), heightOf(F, to), ""));
    else if (call.slot === "bar") add(c, hbMid(F, x0 * F.w, x1 * F.w, heightOf(F, a.at ?? "baseline")));
    else if (call.slot === "ring") add(c, oval(F, x0 * F.w, x1 * F.w, heightOf(F, from), heightOf(F, to)));
    else if (call.slot === "arch") add(c, shoulder(F, x0 * F.w, x1 * F.w, F.x * 0.55));
  }
  return { ch, c, l: 1, r: 1 };
}

export function customFlat(F, g) {
  const k = customGlyph(F, g);
  const f = flatten(k.c);
  return { ch: k.ch, nodes: f.nodes, ends: f.ends, l: k.l, r: k.r };
}
