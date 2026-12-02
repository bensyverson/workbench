// What a solve is worked out against: the lens, its first-order facts, the stop's opening, the image plane and the field points.
import { firstOrder } from "./paraxial.js";

export const FIELDS = [0, 0.7, 1];             // fractions of the sensor's half-diagonal
export const WAVE_SETS = { d: [1], FdC: [0, 1, 2] };
export const LAMBDA_MM = 5.876e-4;             // the d line, for the diffraction limit
// Sensor diagonals in mm; the frame is taken as 3:2 whatever the format's own shape.
export const FORMATS = { "full-frame": 43.27, "aps-c": 28.35, "micro-4-3": 21.64, "1-inch": 15.86, medium: 55 };
export const INFINITY_MM = 1e6;                // the objdist param's top value stands for infinity

/**
 * @param sys the system from buildSystem (its rs is set here)
 * @param params { sensor, fnumber, objdist }
 * @param focus how far the image plane sits beyond the paraxial focus, mm
 */
export function setup(sys, params, focus) {
  const objDist = params.objdist >= INFINITY_MM ? 0 : params.objdist;
  const fo = firstOrder(sys, objDist);
  const S = { sys, fo, objDist, ok: fo.ok && sys.stopI >= 0, focus, half: params.sensor / 2, fnumber: params.fnumber, sensor: params.sensor, widest: false, fMax: 0, fEff: params.fnumber, zImg: 0, epd: 0, cfg: () => ({ dist: 0, theta: 0, height: 0 }) };
  if (!S.ok) return S;
  const stop = sys.surf[sys.stopI];
  const rep = fo.efl / (2 * params.fnumber);             // the entrance pupil's radius for the working f-number
  const rsNeed = Math.abs(rep * fo.ys);                  // the stop opening that gives it
  S.widest = rsNeed > stop.semi;
  sys.rs = Math.min(rsNeed, stop.semi);
  S.epd = 2 * sys.rs / Math.abs(fo.ys);
  S.fMax = fo.efl / S.epd;                               // the f-number the stop really gives
  S.fEff = S.fMax * (1 + Math.abs(fo.mag));
  S.zImg = fo.imgZ[1] + focus;
  S.cfg = (f) => (objDist === 0
    ? { dist: 0, theta: Math.atan(f * S.half / fo.efl), height: 0 }
    : { dist: objDist, theta: 0, height: f * S.half / Math.abs(fo.mag) });
  return S;
}

/** Sensor sides from its diagonal, for a 3:2 frame. */
export function sensorSides(diag) {
  const k = diag / Math.sqrt(13);
  return { w: 3 * k, h: 2 * k };
}

/** A hexagonal grid over the unit pupil: 1 + 3K(K + 1) points. */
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
