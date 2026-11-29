// Everything the views draw, computed from a built lens and the two settings.
import { layout, paraxial, firstOrder, sag, traceRay, aim } from "./optics.js";

const FRACTIONS = [-0.98, -0.66, -0.33, 0, 0.33, 0.66, 0.98];
const ARC = 24;

// The frame has h pointing down, so a point is [z, -h].
const pt = (z, h) => [z, -h];

export function boundsOf(record) {
  const lens = layout(record.surface);
  const length = lens[lens.length - 1].z;
  const rim = Math.max(...lens.map((s) => s.size), Math.hypot(record.film.width, record.film.height) / 2);
  return { length, zMin: -0.3 * length - 10, zMax: length + Math.max(1.2 * length, 80), half: rim * 1.35 };
}

const reachOf = (s) => (s.radius === 0 ? s.size : Math.min(s.size, Math.abs(s.radius) * 0.999));
const faceZ = (s, h) => s.z + sag(s.radius, Math.min(Math.abs(h), reachOf(s)));

// An element's rim: the larger of its faces', cut where the two faces would meet.
function rimOf(front, back) {
  const half = Math.max(reachOf(front), reachOf(back));
  for (let i = 1; i <= 100; i++) {
    const h = (half * i) / 100;
    if (faceZ(back, h) - faceZ(front, h) < 0.3) return (half * (i - 1)) / 100;
  }
  return half;
}

// One face from -half to half; past its own clear radius it runs flat.
function profile(s, half) {
  const out = [];
  const reach = Math.min(reachOf(s), half);
  if (half > reach) out.push(pt(faceZ(s, reach), -half));
  for (let i = 0; i <= ARC; i++) {
    const h = -reach + (2 * reach * i) / ARC;
    out.push(pt(faceZ(s, h), h));
  }
  if (half > reach) out.push(pt(faceZ(s, reach), half));
  return out;
}

export function bench(record, field, fnumber) {
  const lens = layout(record.surface);
  const name = record.name;
  const { length, zMin, zMax } = boundsOf(record);
  const { afocal, efl, bfl } = firstOrder(lens);
  const stopIndex = lens.findIndex((s) => s.stop);
  const stop = lens[stopIndex];

  // Paraxial heights at the stop of a unit-height ray and a unit-slope ray.
  const perHeight = paraxial(lens, 1, 0).heights[stopIndex];
  const perSlope = paraxial(lens, 0, 1).heights[stopIndex];
  const wanted = afocal ? stop.size : Math.abs((efl / (2 * fnumber)) * perHeight);
  const stopRadius = Math.min(wanted, stop.size);
  const stopLimited = wanted > stop.size * 1.001;
  const effective = afocal || stopRadius === 0 ? 0 : Math.abs((efl * perHeight) / (2 * stopRadius));

  const imageZ = length + bfl;
  const hasImage = !afocal && bfl > 0 && imageZ < zMax * 4;
  const z0 = zMin;
  const rays = [];
  const fans = [{ kind: "axis", angle: 0 }, { kind: "field", angle: (field * Math.PI) / 180 }];
  for (const fan of fans) {
    for (const f of FRACTIONS) {
      const target = f * stopRadius;
      const slope = -Math.tan(fan.angle);
      const A = Math.abs(perHeight) < 1e-6 ? 1e-6 : perHeight;
      const guess = (target - perSlope * slope) / A;
      const start = aim(lens, stopIndex, fan.angle, z0, target, guess, 0.5);
      const r = traceRay(lens, start, stopRadius, true);
      const points = r.points.map(([z, h]) => pt(z, h));
      if (r.ok) {
        const p = r.ray;
        const toImage = hasImage && p.dz > 0 && imageZ >= p.z;
        const z = toImage ? imageZ : zMax;
        if (p.dz > 0 && z > p.z) points.push(pt(z, p.h + ((z - p.z) * p.dh) / p.dz));
      }
      rays.push({ kind: fan.kind, reaches: r.ok, points });
    }
  }

  const rimMax = Math.max(...lens.map((s) => s.size));
  const elements = [];
  const handles = [];
  const surfaces = [];
  lens.forEach((s, i) => {
    const raw = record.surface[i];
    const address = `arg.${name}.surface#${i}:0`;
    if (s.glass !== undefined) {
      const back = lens[i + 1];
      const half = rimOf(s, back);
      const outline = [...profile(s, half), ...profile(back, half).reverse()];
      // Labels sit clear of every rim, alternately above and below.
      const below = elements.length % 2 === 1;
      elements.push({ glass: s.glass, outline, label: pt((s.z + back.z) / 2, (below ? -1 : 1) * (rimMax + 4)), below });
    }
    if (raw.radius !== undefined) {
      const reach = s.radius === 0 ? s.size : Math.min(s.size, Math.abs(s.radius) * 0.999);
      const h = (i % 2 === 0 ? 0.8 : -0.8) * reach;
      handles.push({ surface: i + 1, radius: s.radius, at: pt(s.z + sag(s.radius, h), h), target: `${address}.radius` });
    }
    surfaces.push({
      number: i + 1, stop: s.stop, curved: raw.radius !== undefined, radius: s.radius,
      hasThickness: raw.thickness !== undefined, thickness: raw.thickness ?? 0,
      glass: raw.glass ?? "", size: s.size, address,
    });
  });

  const filmHalf = Math.hypot(record.film.width, record.film.height) / 2;
  const coverage = afocal ? 0 : (2 * Math.atan(filmHalf / Math.abs(efl)) * 180) / Math.PI;

  return {
    title: name,
    address: `arg.${name}`,
    efl, bfl, afocal,
    field, fnumber, effective, stopLimited,
    film: { width: record.film.width, height: record.film.height, diagonal: 2 * filmHalf, coverage, address: `arg.${name}.film:0` },
    stop: { z: stop.z, opening: stopRadius, rim: stop.size },
    image: { shown: hasImage, z: hasImage ? imageZ : 0, half: filmHalf },
    axis: [pt(zMin, 0), pt(zMax, 0)],
    elements, rays, handles, surfaces,
  };
}
