// Prints, as JSON, what the JS reference of Lens Bench (examples/gallery/lens-bench) gives for the plots of the double
// Gauss (f/2) and the triplet (f/3.5), full frame, infinity: spot RMS and geometric radius, MTF samples, ray fans,
// longitudinal spherical aberration and field curvature. crates/wb-core/tests/it/lens_bench_plots_golden.json is its
// output (node scripts/lens-bench-golden/plots.mjs); lens_bench_plots.rs compares the Bench plots with it.
import fs from "node:fs";
const R = new URL("../../examples/gallery/lens-bench/lensbench/", import.meta.url).pathname;
const { buildSystem, parseCatalog } = await import(R + "optics/geometry.js");
const { setup, pupilGrid, FIELDS } = await import(R + "optics/setup.js");
const { spotField, spotStats, mtfCurve, diffractionMtf, MTF_STEPS } = await import(R + "optics/spots.js");
const { fan, lsa, curvature } = await import(R + "optics/fans.js");
const catalog = parseCatalog(fs.readFileSync(R + "glasses.csv", "utf8"));
const byName = Object.fromEntries(Object.entries(catalog).map(([c, g]) => [g.name, c]));
const g = (n) => (n === undefined ? "air" : (catalog[n] ? n : byName[n]));
const S = (radius, t, size, glass, stop) => ({ radius, t, size, glass: g(glass), stop: stop === true });
const dg = [S(83.6,10.75,44.5,"642480"),S(321,1.65,41),S(44.8,15.55,40.5,"623569"),S(-1150,5.05,31,"576412"),S(28.3,9.45,20.5),S(0,9.45,20.5,undefined,true),S(-38.5,5.05,20.5,"673322"),S(50.5,21.22,26,"642480"),S(-53.2,0.97,33),S(106,13.9,33.5,"642480"),S(-120,undefined,33)];
const tri = [S(22.01,3.259,9.5,"620603"),S(-435.76,6.008,9.5),S(-22.213,0.9742,7,"620364"),S(20.292,2.4,7),S(0,2.352,6.5,undefined,true),S(79.684,2.952,8,"620603"),S(-18.395,undefined,8)];
const out = {};
for (const [name, surf, fn] of [["dg", dg, 2], ["tri", tri, 3.5]]) {
  const sys = buildSystem(surf, catalog);
  const s = setup(sys, { sensor: 43.27, fnumber: fn, objdist: 1e6 }, 0);
  const o = {};
  for (const [tag, waves] of [["d", [1]], ["fdc", [0, 1, 2]]]) {
    // the Bench plots trace 3 rings of the pupil (37 rays), the reference's own grid being 4 (61): a solve runs on every drag
    const fields = FIELDS.map((f) => spotField(s, f, waves, pupilGrid(3)));
    const stats = fields.map((x) => spotStats(x.pts));
    const curves = (nuMax) => fields.flatMap((x) => [mtfCurve(x.pts.map((p) => p.y), nuMax, s.fEff), mtfCurve(x.pts.map((p) => p.x), nuMax, s.fEff)]);
    o[tag] = { rms: stats.map((x) => x.rms), geo: stats.map((x) => x.geo), n: fields.map((f) => f.pts.length), vign: fields.map((f) => f.vign) };
    o[tag].mtf = curves(100).map((v) => [0, 4, 8, 20, 40].map((k) => v[k]));
    o[tag].diff = [0, 4, 8, 20, 40].map((k) => diffractionMtf((100 * k) / (MTF_STEPS - 1), s.fEff));
    o[tag].mtf200 = curves(200).map((v) => [4, 20, 40].map((k) => v[k]));
  }
  o.fEff = s.fEff; o.airy = 1.22 * 0.5876 * s.fEff;
  o.fanT = {}; o.fanS = {};
  for (const [fi, f] of [[0, 0], [1, 0.7], [2, 1]]) {
    for (const w of [0, 1, 2]) {
      // the Bench fans trace every second ray of the reference's 41: pupil index k even
      const even = (l) => l.filter((p) => Math.round(((p[0] / s.sys.rs) + 1) * 20) % 2 === 0);
      const t = even(fan(s, f, w, false)); const sg = even(fan(s, f, w, true));
      o.fanT[`${fi}_${w}`] = { n: t.length, pts: [0, 10, 20, 30, 40].map((k) => t[Math.min(k, t.length - 1)]) };
      o.fanS[`${fi}_${w}`] = { n: sg.length, pts: [0, 10, 20, 30, 40].map((k) => sg[Math.min(k, sg.length - 1)]) };
    }
  }
  o.lsa = [0, 1, 2].map((w) => { const l = lsa(s, w).filter((p) => Math.round((p[1] / s.sys.rs) * 20) % 2 === 0); return { n: l.length, pts: [0, 3, 6, 9, 12].map((k) => l[Math.min(k, l.length - 1)]) }; });
  o.curv = curvature(s).filter((c, i) => i % 2 === 0);
  out[name] = o;
}
console.log(JSON.stringify(out));
