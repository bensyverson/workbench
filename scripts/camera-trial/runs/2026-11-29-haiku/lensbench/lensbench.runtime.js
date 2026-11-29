import { defineRuntime } from "kit/define";
import { lensbench } from "./lensbench.grammar.js";
import { surfacesOf, paraxial, sag, fan } from "./trace.js";

const W = 1000, AXIS = 290, HALF = 235;

function build(record, params) {
  const surfaces = surfacesOf(record);
  const last = surfaces[surfaces.length - 1];
  const stop = surfaces.find((s) => s.stop);
  const { focus, efl, bfl, stopY } = paraxial(surfaces);
  const field = params.field;
  const wanted = focus && efl > 0 ? Math.abs(efl / (2 * params.fnumber) * stopY) : stop.semi;
  const stopRadius = Math.min(wanted, stop.semi);
  const fnumber = focus && efl > 0 ? Math.abs(efl * stopY) / (2 * stopRadius) : 0;
  const [width, height] = record.image;
  const halfDiagonal = Math.hypot(width, height) / 2;

  // The view: sized from the lens's length and heights, so a drag does not rescale it much.
  const track = Math.max(last.x, 10);
  const lead = 0.3 * track;
  const step = track / 2;
  const back = Math.max(1.2 * track, Math.ceil(Math.min(Math.max(bfl, 0), 6 * track) * 1.1 / step) * step);
  const tall = Math.max(halfDiagonal, ...surfaces.map((s) => s.semi)) * 1.15;
  const scale = Math.min((W - 30) / (lead + track + back), HALF / tall);
  const left = (W - scale * (lead + track + back)) / 2 + scale * lead;
  const at = (x, y) => [left + scale * x, AXIS - scale * y];
  const reach = (s) => (s.radius === 0 ? s.semi : Math.min(s.semi, Math.abs(s.radius) * 0.999));
  const arc = (s, from, to, n) => {
    const out = [];
    for (let i = 0; i < n; i++) {
      const y = from + (to - from) * i / (n - 1);
      out.push(at(s.x + sag(s.radius, y), y));
    }
    return out;
  };

  const glass = [];
  for (let i = 0; i < surfaces.length - 1; i++) {
    const a = surfaces[i], b = surfaces[i + 1];
    if (a.glass === undefined) continue;
    glass.push({ points: [...arc(a, -reach(a), reach(a), 25), ...arc(b, reach(b), -reach(b), 25)] });
  }

  const lines = [];
  const add = (points, color, w) => lines.push({ points, color, width: w });
  add([at(-lead, 0), at(track + back, 0)], "#5b667a", 0.8);

  // Rays: on axis, then from the field angle. One that is blocked is drawn faint to where it stops.
  const imageX = last.x + bfl;
  const real = focus && bfl > 0;
  let blocked = 0, total = 0;
  for (const [angle, color] of [[0, "#ffd166"], [field, "#ef6f8f"]]) {
    for (const ray of fan(surfaces, angle, stopRadius, -lead, 7)) {
      total += 1;
      const points = ray.points.map((p) => at(p[0], p[1]));
      if (ray.ok && real && ray.d[0] > 0) {
        const t = (imageX - ray.p[0]) / ray.d[0];
        points.push(at(imageX, ray.p[1] + t * ray.d[1]));
        add(points, color, 1.2);
      } else {
        blocked += 1;
        if (points.length > 1) add(points, color + "50", 0.8);
      }
    }
  }

  // The stop: two blades from the opening to the stop's full size.
  for (const side of [1, -1]) {
    add([at(stop.x, side * stopRadius), at(stop.x, side * (stop.semi * 1.12))], "#ffffff", 4);
    for (const s of surfaces) {
      if (s.stop && s.radius !== 0) add(arc(s, side * stopRadius, side * s.semi, 8), "#ffffff", 2);
    }
  }
  if (real) {
    add([at(imageX, halfDiagonal), at(imageX, -halfDiagonal)], "#7ee081", 3);
    for (const side of [1, -1]) add([at(imageX - 2, side * height / 2), at(imageX + 2, side * height / 2)], "#7ee081", 2);
  }

  // One grip per curved surface, near its rim, alternating above and below the axis.
  const grips = [];
  surfaces.forEach((s, i) => {
    if (s.radius === 0) return;
    const R = Math.abs(s.radius);
    const h = Math.min(s.semi, 0.9 * R) * 0.92;
    const y = i % 2 === 0 ? h : -h;
    const [gx, gy] = at(s.x + sag(s.radius, y), y);
    const slope = Math.min(1 - R / Math.sqrt(R * R - h * h), -0.04);   // d(sag)/d(radius)
    grips.push({ x: gx, y: gy, ax: scale * slope, to: "arg." + record.name + ".surface#" + i + ":0" });
  });

  const imageHeight = focus ? Math.abs(efl * Math.tan(field * Math.PI / 180)) : 0;
  const formatHalfAngle = focus ? Math.atan(halfDiagonal / Math.abs(efl)) * 180 / Math.PI : 0;
  return {
    efl, bfl, fnumber, field, imageHeight, formatHalfAngle,
    label: focus
      ? `EFL ${efl.toFixed(2)} mm  BFL ${bfl.toFixed(2)} mm  f/${fnumber.toFixed(2)}  field ${field.toFixed(1)} deg`
      : "no focus: the lens is afocal",
    status: `${record.name}: image ${width} x ${height} mm, ${total - blocked} of ${total} rays reach it` +
      (real ? "" : " (no real focus behind the lens)") + (wanted > stop.semi ? ", stop wide open" : ""),
    glass, lines, grips,
    surfaces: surfaces.map((s) => ({ radius: s.radius, thickness: s.thickness, glass: s.glass ?? "air", semi: s.semi })),
    prescription: surfaces.map((s) => ({ radius: s.radius, thickness: s.thickness, index: s.n2, abbe: s.v2, semi: s.stop ? stopRadius : s.semi, stop: s.stop })),
  };
}

export const lensbenchRuntime = defineRuntime(lensbench, {
  clock: () => ({ demand: true }),
  init: (record, ctx) => build(record, ctx.params),
  step: (state, { record, params }) => build(record, params),
  events: {},
});
