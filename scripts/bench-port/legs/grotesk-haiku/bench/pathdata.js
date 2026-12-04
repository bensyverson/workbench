// SVG path data (y up, the glyph's own units) for a list of contours, numbers rounded to a tenth as the original does.
import { NONE } from "./prims.js";

function digitStr(d) {
  return d === 0 ? "0" : d === 1 ? "1" : d === 2 ? "2" : d === 3 ? "3" : d === 4 ? "4"
    : d === 5 ? "5" : d === 6 ? "6" : d === 7 ? "7" : d === 8 ? "8" : "9";
}

// The decimal digits of a whole number k >= 0 (no leading zeros; 0 is "0").
function intStr(k) {
  let s = "";
  let started = false;
  for (let j = 0; j < 16; j++) {
    const p = 15 - j;
    const d = Math.floor(k / 10 ** p) % 10;
    if (!started && d === 0 && p > 0) continue;
    started = true;
    s = s + digitStr(d);
  }
  return s;
}

// A number rounded to a tenth, written the way JavaScript writes it: "12", "-0.3", never "-0".
function fmt1(v) {
  const k = Math.round(v * 10);
  const neg = k < 0;
  const a = neg ? -k : k;
  const ip = Math.floor(a / 10);
  const fp = a - ip * 10;
  return (neg ? "-" : "") + intStr(ip) + (fp === 0 ? "" : "." + digitStr(fp));
}

export function pathData(contours) {
  let d = "";
  for (const c of contours) {
    const first = c[0] ?? NONE;
    d = d + "M" + fmt1(first.x) + " " + fmt1(first.y);
    let oc = 0;
    let ax = NaN, ay = NaN, bx = NaN, by = NaN;
    for (let i = 1; i < c.length; i++) {
      const p = c[i];
      if (p.type === "OFFCURVE") {
        if (oc === 0) { ax = p.x; ay = p.y; }
        else if (oc === 1) { bx = p.x; by = p.y; }
        oc++;
      } else if (p.type === "CURVE") {
        d = d + "C" + fmt1(ax) + " " + fmt1(ay) + " " + fmt1(bx) + " " + fmt1(by) + " " + fmt1(p.x) + " " + fmt1(p.y);
        oc = 0;
      } else {
        d = d + "L" + fmt1(p.x) + " " + fmt1(p.y);
      }
    }
    if (first.type === "CURVE") {
      d = d + "C" + fmt1(ax) + " " + fmt1(ay) + " " + fmt1(bx) + " " + fmt1(by) + " " + fmt1(first.x) + " " + fmt1(first.y);
    }
    d = d + "Z";
  }
  return d;
}
