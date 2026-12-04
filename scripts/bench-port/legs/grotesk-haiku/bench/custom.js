// A glyph the Program itself draws: stems, bars, rings and arches placed by name against the face's heights.
import { vs, hbMid, oval, shoulder } from "./parts.js";

// heightOf(F, name): the face's height a name stands for.
function heightOf(F, name) {
  return name === "descender" ? F.D : name === "baseline" ? 0 : name === "xMid" ? F.x / 2
    : name === "xHeight" ? F.x : name === "capMid" ? F.C / 2 : name === "capHeight" ? F.C : F.A;
}

// The string of one code point (String.fromCodePoint): one unit, or a surrogate pair above U+FFFF.
function codePointStr(cp) {
  if (cp > 65535) {
    const u = cp - 65536;
    return fromUtf16Codes([55296 + (u >> 10), 56320 + (u & 1023)], 0, 2);
  }
  return fromUtf16Codes([cp], 0, 1);
}

// Adds every contour of xs to c.
function addAll(c, xs) {
  for (const x of xs) c.push(x);
}

// The call's drawing as { ch, c, l, r }: `ch` is the character it draws, "" if the Program gave none.
export function customGlyph(F, g) {
  const c = [];
  let ch = "";
  for (const call of g.calls) {
    const a = call.args[0] ?? {};
    if (call.slot === "metrics") ch = codePointStr(a.code ?? NaN);
    else if (call.slot === "stem") addAll(c, vs(F, (a.x ?? NaN) * F.w, heightOf(F, a.from ?? "baseline"), heightOf(F, a.to ?? "baseline"), false, false));
    else if (call.slot === "bar") addAll(c, hbMid(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w, heightOf(F, a.at ?? "baseline")));
    else if (call.slot === "ring") addAll(c, oval(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w, heightOf(F, a.from ?? "baseline"), heightOf(F, a.to ?? "baseline")));
    else if (call.slot === "arch") addAll(c, shoulder(F, (a.x0 ?? NaN) * F.w, (a.x1 ?? NaN) * F.w));
  }
  return { ch: ch, c: c, l: 1, r: 1 };
}
