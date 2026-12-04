// SVG path data, written and read (original/prims.js).
import { grown, noContours, node, near, pathStart, flatten } from "./prims.js";

export function r1(v) {
  return Math.round(v * 10) / 10;
}
export function xy(x, y) {
  return "" + r1(x) + " " + r1(y);
}

export function writePath(contours) {
  let d = "";
  for (const c of contours) {
    const first = c[0];
    if (first == null) continue;
    d = d + "M" + xy(first.x, first.y);
    // The first two off-curve points since the last curve (the original keeps a list and reads its first two).
    let count = 0;
    let ax = 0, ay = 0, bx = 0, by = 0;
    for (let i = 1; i < c.length; i++) {
      const p = c[i] ?? first;
      if (p.type === "OFFCURVE") {
        if (count === 0) {
          ax = p.x;
          ay = p.y;
        } else if (count === 1) {
          bx = p.x;
          by = p.y;
        }
        count++;
      } else if (p.type === "CURVE") {
        d = d + "C" + xy(ax, ay) + " " + xy(bx, by) + " " + xy(p.x, p.y);
        count = 0;
      } else d = d + "L" + xy(p.x, p.y);
    }
    if (first.type === "CURVE") d = d + "C" + xy(ax, ay) + " " + xy(bx, by) + " " + xy(first.x, first.y);
    d = d + "Z";
  }
  return d;
}

export function pathData(contours) {
  return writePath(grown(contours));
}

export function isCommand(u) {
  return u === 77 || u === 76 || u === 67 || u === 90;
}
export function isSpace(u) {
  return u === 32 || (u >= 9 && u <= 13) || u === 160;
}
export function isDigit(u) {
  return u >= 48 && u <= 57;
}

/** Number(token) for the decimal forms a number prints as: [-]digits[.digits][e(+|-)digits], [-]Infinity, NaN. */
export function parseNumber(u, from, to) {
  let i = from;
  let sign = 1;
  const lead = u[i] ?? 0;
  if (lead === 45 || lead === 43) {
    sign = lead === 45 ? -1 : 1;
    i++;
  }
  if ((u[i] ?? 0) === 73) return sign * Infinity;
  let mantissa = 0;
  let scale = 0;
  let digits = 0;
  let dot = false;
  while (i < to) {
    const c = u[i] ?? 0;
    if (!isDigit(c) && (dot || c !== 46)) break;
    if (c === 46) dot = true;
    else {
      mantissa = mantissa * 10 + (c - 48);
      digits++;
      if (dot) scale--;
    }
    i++;
  }
  if (digits === 0) return NaN;
  if (i < to && ((u[i] ?? 0) === 101 || (u[i] ?? 0) === 69)) {
    i++;
    let es = 1;
    if ((u[i] ?? 0) === 45 || (u[i] ?? 0) === 43) {
      es = (u[i] ?? 0) === 45 ? -1 : 1;
      i++;
    }
    let e = 0;
    while (i < to) {
      const c = u[i] ?? 0;
      if (!isDigit(c)) break;
      e = e * 10 + (c - 48);
      i++;
    }
    scale += es * e;
  }
  if (i < to) return NaN;
  return scale < 0 ? sign * (mantissa / 10 ** -scale) : sign * (mantissa * 10 ** scale);
}

/** The whitespace-separated numbers of u[from..to). */
export function numbers(u, from, to) {
  const out = [NaN];
  out.pop();
  let i = from;
  while (i < to) {
    if (isSpace(u[i] ?? 0)) {
      i++;
      continue;
    }
    let j = i;
    while (j < to) {
      if (isSpace(u[j] ?? 0)) break;
      j++;
    }
    out.push(parseNumber(u, i, j));
    i = j;
  }
  return out;
}

export function fromPathFlat(d) {
  return flatten(fromPathData(d));
}

export function fromPathData(d) {
  const u = d.utf16Codes();
  const out = noContours();
  let cur = pathStart(0, 0);
  let i = 0;
  while (i < u.length) {
    if (isCommand(u[i] ?? 0)) break;
    i++;
  }
  while (i < u.length) {
    const cmd = u[i] ?? 0;
    let j = i + 1;
    while (j < u.length) {
      if (isCommand(u[j] ?? 0)) break;
      j++;
    }
    const v = numbers(u, i + 1, j);
    if (cmd === 77) cur = pathStart(v[0] ?? NaN, v[1] ?? NaN);
    else if (cmd === 76) cur.push(node(v[0] ?? NaN, v[1] ?? NaN, 0));
    else if (cmd === 67) {
      cur.push(node(v[0] ?? NaN, v[1] ?? NaN, 2));
      cur.push(node(v[2] ?? NaN, v[3] ?? NaN, 2));
      cur.push(node(v[4] ?? NaN, v[5] ?? NaN, 1));
    } else {
      const first = cur[0];
      const last = cur[cur.length - 1];
      if (first != null && last != null && last.type === "CURVE" && near(last, first)) {
        cur.pop();
        cur[0] = node(first.x, first.y, 1);
      }
      out.push(cur);
    }
    i = j;
  }
  return out;
}
