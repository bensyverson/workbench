// What a solve is worked out against: the stop's opening, the image plane and the field points. Bench port of setup.js.
import { firstOrder } from "./paraxial.js";

const INFINITY_MM = 1000000;

export function setup(sys, params, focus) {
  const objDist = params.objdist >= INFINITY_MM ? 0 : params.objdist;
  const fo = firstOrder(sys, objDist);
  const ok = fo.ok && sys.stopI >= 0;
  const half = params.sensor / 2;
  if (!ok) {
    return { ok: false, objDist: objDist, focus: focus, half: half, fnumber: params.fnumber, sensor: params.sensor, widest: false, fMax: 0, fEff: params.fnumber, zImg: 0, epd: 0, rs: sys.rs, fo: fo };
  }
  const surf = sys.surf;
  let semi = 0;
  for (let i = 0; i < surf.length; i++) {
    if (i === sys.stopI) semi = surf[i].semi;
  }
  const rep = fo.efl / (2 * params.fnumber);
  const rsNeed = Math.abs(rep * fo.ys);
  const widest = rsNeed > semi;
  const rs = Math.min(rsNeed, semi);
  const epd = (2 * rs) / Math.abs(fo.ys);
  const fMax = fo.efl / epd;
  const fEff = fMax * (1 + Math.abs(fo.mag));
  const zImg = fo.imgZ[1] + focus;
  return { ok: true, objDist: objDist, focus: focus, half: half, fnumber: params.fnumber, sensor: params.sensor, widest: widest, fMax: fMax, fEff: fEff, zImg: zImg, epd: epd, rs: rs, fo: fo };
}

// The system a trace is aimed through once setup has set the stop opening.
export function systemOf(sys, S) {
  return { surf: sys.surf, stopI: sys.stopI, rs: S.rs };
}

export function fieldConfig(sys, params, focus, f) {
  const S = setup(sys, params, focus);
  if (!S.ok) return { dist: 0, theta: 0, height: 0 };
  if (S.objDist === 0) return { dist: 0, theta: Math.atan((f * S.half) / S.fo.efl), height: 0 };
  return { dist: S.objDist, theta: 0, height: (f * S.half) / Math.abs(S.fo.mag) };
}

export function sensorSides(diag) {
  const k = diag / Math.sqrt(13);
  return { w: 3 * k, h: 2 * k };
}

export function pupilGrid(K) {
  const out = [[0, 0]];
  for (let k = 1; k <= K; k++) {
    for (let j = 0; j < 6 * k; j++) {
      const a = (2 * Math.PI * j) / (6 * k);
      out.push([(k / K) * Math.cos(a), (k / K) * Math.sin(a)]);
    }
  }
  return out;
}
