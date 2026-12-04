// Contours back from path data (the export reads what the state holds): M, L, C and Z, numbers separated by blanks.
import { near, kindOf, NONE } from "./prims.js";

// The number that starts at code unit i, and the index after it. A character that is no number gives NaN and moves on.
function readNumber(s, i) {
  let j = i;
  let neg = false;
  if ((s[j] ?? 0) === 45) { neg = true; j++; }
  let m = 0;
  let scale = 1;
  let frac = false;
  while (j < s.length) {
    const u = s[j] ?? 0;
    if (u >= 48 && u <= 57) {
      m = m * 10 + (u - 48);
      if (frac) scale = scale * 10;
      j++;
    } else if (u === 46 && !frac) {
      frac = true;
      j++;
    } else break;
  }
  if (j === i) return { v: NaN, next: i + 1 };
  const v = m / scale;
  return { v: neg ? -v : v, next: j };
}

// One command applied: M starts a contour, L and C extend it, Z closes it into out. Returns the contour under way.
function applyCmd(cur, out, cmd, nums) {
  if (cmd === 77) {
    const m = [];
    m.push({ x: nums[0] ?? NaN, y: nums[1] ?? NaN, type: kindOf(0) });
    return m;
  }
  if (cmd === 76) {
    cur.push({ x: nums[0] ?? NaN, y: nums[1] ?? NaN, type: kindOf(0) });
  } else if (cmd === 67) {
    cur.push({ x: nums[0] ?? NaN, y: nums[1] ?? NaN, type: kindOf(2) });
    cur.push({ x: nums[2] ?? NaN, y: nums[3] ?? NaN, type: kindOf(2) });
    cur.push({ x: nums[4] ?? NaN, y: nums[5] ?? NaN, type: kindOf(1) });
  } else if (cmd === 90) {
    const last = cur[cur.length - 1] ?? NONE;
    const first = cur[0] ?? NONE;
    if (last.type === "CURVE" && near(last, first)) {
      cur.pop();
      cur[0] = { x: first.x, y: first.y, type: kindOf(1) };
    }
    out.push(cur);
  }
  return cur;
}

export function fromPathData(d) {
  const s = d.utf16Codes();
  const out = [];
  let cur = [];
  cur.push(NONE);
  let cmd = 0;
  let nums = [];
  let i = 0;
  while (i < s.length) {
    const u = s[i] ?? 0;
    if (u === 77 || u === 76 || u === 67 || u === 90) {
      // a new command: the last one is applied to the numbers it was given
      cur = applyCmd(cur, out, cmd, nums);
      cmd = u;
      nums = [];
      i++;
    } else if (u === 32 || u === 9 || u === 10 || u === 13) {
      i++;
    } else {
      const r = readNumber(s, i);
      nums.push(r.v);
      i = r.next;
    }
  }
  cur = applyCmd(cur, out, cmd, nums);
  return out;
}
