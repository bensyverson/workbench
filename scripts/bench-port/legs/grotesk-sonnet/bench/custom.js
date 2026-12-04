// A glyph the Program itself draws (original/custom.js).
import { noContours, flatten } from "./prims.js";
import { vs, hbMid, oval, shoulder } from "./parts.js";

export function heightOf(F, name) {
  if (name === "descender") return F.D;
  if (name === "baseline") return 0;
  if (name === "xMid") return F.x / 2;
  if (name === "xHeight") return F.x;
  if (name === "capMid") return F.C / 2;
  if (name === "capHeight") return F.C;
  return F.A;
}

/** String.fromCodePoint for one code point. */
export function charOf(code) {
  if (code < 65536) return fromUtf16Codes([code], 0);
  const v = code - 65536;
  return fromUtf16Codes([55296 + Math.floor(v / 1024), 56320 + (v % 1024)], 0);
}

export function customGlyph(F, g) {
  const c = noContours();
  let ch = "";
  for (const call of g.calls) {
    const a = call.args[0];
    if (a == null) continue;
    if (call.slot === "metrics") ch = charOf(a.code ?? 0);
    else if (call.slot === "stem") {
      for (const k of vs(F, (a.x ?? NaN) * F.w, heightOf(F, a.from ?? "baseline"), heightOf(F, a.to ?? "baseline"), false, false)) c.push(k);
    } else if (call.slot === "bar") {
      for (const k of hbMid(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w, heightOf(F, a.at ?? "baseline"))) c.push(k);
    } else if (call.slot === "ring") {
      for (const k of oval(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w, heightOf(F, a.from ?? "baseline"), heightOf(F, a.to ?? "baseline"))) c.push(k);
    } else if (call.slot === "arch") {
      for (const k of shoulder(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w)) c.push(k);
    }
  }
  return { ch, c, l: 1, r: 1 };
}

export function customFlat(F, g) {
  const rec = customGlyph(F, g);
  const f = flatten(rec.c);
  return { ch: rec.ch, nodes: f.nodes, ends: f.ends, l: rec.l, r: rec.r };
}
