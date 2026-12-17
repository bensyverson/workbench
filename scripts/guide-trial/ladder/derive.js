// Re-derives every number the design's section 3 gives for rungs 1 and 2, from the formulas, and prints them beside the
// design's own so a difference shows. Usage: node scripts/guide-trial/ladder/derive.js
import { parts, volumesAndMasses } from "./cad-oracle.js";
import { catalogCode, loadGlasses } from "./glass.js";
import { LENSES, chromaticShift, paraxial, rmsSpot } from "./lens-oracle.js";
import { prismDeviations } from "./tracer-oracle.js";

/** @param {number} x @param {number} d */
const f = (x, d) => x.toFixed(d);

console.log("Rung 1: volume mm3 and mass g (design value in brackets; closed forms: sphere 4/3 pi r^3, two-sphere lens pi(4r+d)(2r-d)^2/12, tricylinder 8(2-sqrt2)r^3, lenses by Simpson integration of thickness x 2 pi h)");
/** @type {Record<string, string>} */
const design = {
  ball: "4188.790 / 32.882",
  "drilled block": "6994.690 / 18.886",
  "two balls": "7068.583 / 55.488",
  overlap: "1308.997 / 10.276",
  "tri-rod": "585.786 / 4.598",
  "biconvex lens": "2170.070 / 5.447",
  "meniscus lens": "1121.288 / 2.814",
  "cemented doublet": "2077.385 + 1882.936 / 5.214 + 6.797",
};
for (const p of parts()) {
  const v = volumesAndMasses(p);
  console.log(`  ${p.name.padEnd(17)} ${v.map((x) => f(x.volume, 3)).join(" + ")} / ${v.map((x) => f(x.mass, 3)).join(" + ")}   [${design[p.name]}]`);
}

console.log("\nGlass: nd, Vd and the six-digit code the Sellmeier set gives (d 587.5618, F 486.1327, C 656.2725 nm)");
for (const g of loadGlasses().values()) {
  const c = catalogCode(g);
  console.log(`  ${g.name.padEnd(8)} nd ${f(c.nd, 5)}  Vd ${f(c.vd, 2)}  code ${c.code} (catalog ${g.code})`);
}

console.log("\nRung 2: paraxial y-nu trace, EFL and BFL in mm (design: 48.6936 47.0228 / 49.2130 47.5362 / 49.4474 47.7679 singlet; 99.4288 93.1526 / 99.4416 93.1819 / 99.5151 93.2601 doublet)");
for (const [name, s] of Object.entries(LENSES)) {
  for (const nm of [486.1327, 587.5618, 656.2725]) {
    const p = paraxial(s, nm);
    console.log(`  ${name.padEnd(17)} ${String(nm).padEnd(9)} EFL ${f(p.efl, 4)}  BFL ${f(p.bfl, 4)}`);
  }
  const c = chromaticShift(s);
  console.log(`  ${name.padEnd(17)} F minus C: EFL ${f(c.efl, 4)}  BFL ${f(c.bfl, 4)}`);
}
console.log(`  thin lens 1/((n-1)(2/R)) = ${f(1 / ((1.5168 - 1) * (2 / 50)), 4)}  [48.3746]`);
console.log("\nRMS spot radius of the thick singlet at f/4, 587.6 nm, in the paraxial focal plane, um");
console.log(`  uniform pupil ${f(rmsSpot(LENSES["thick singlet"], 587.6, 4), 2)}, 19 hexapolar rings (1,141 rays) ${f(rmsSpot(LENSES["thick singlet"], 587.6, 4, 19), 2)}, 10 rings ${f(rmsSpot(LENSES["thick singlet"], 587.6, 4, 10), 2)}, 6 rings ${f(rmsSpot(LENSES["thick singlet"], 587.6, 4, 6), 2)}  (the design gives none)`);
console.log(`  cemented doublet: uniform pupil ${f(rmsSpot(LENSES["cemented doublet"], 587.6, 4), 2)}, 19 rings ${f(rmsSpot(LENSES["cemented doublet"], 587.6, 4, 19), 2)}`);

const prism = prismDeviations(/** @type {import("./glass.js").Glass} */ (loadGlasses().get("F2")), 60);
console.log("\nRung 4: a 60 degree F2 prism at minimum deviation, delta = 2 asin(n sin(A/2)) - A, degrees (design: F 49.38, C 47.70, spread 1.68)");
console.log(`  F (486.1327 nm) ${f(prism.F, 3)}  C (656.2725 nm) ${f(prism.C, 3)}  spread ${f(prism.spread, 3)}`);
