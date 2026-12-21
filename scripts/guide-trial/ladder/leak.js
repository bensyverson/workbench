// The words a blind rung's task, given files and prompt must never hold (design section 9, R2), and the scan that
// finds them. setup.sh refuses a task whose files hold one; audit.js reads the leg's folder, prompt and transcript.
// Usage: node leak.js <rung> <file> [<file> ...]      prints `<file>:<line>: <word>` per hit, exit 1 when any
import { readFileSync } from "node:fs";
import { isMain } from "./common.js";

/** Words no blind rung's text may hold: the later rungs (a tracer, a graphics card, a camera, a chip). */
const LATER = String.raw`\btrac(?:e|es|ed|ing|er|ers)\b|\brender\w*|\bgpu\b|\bshader\w*|\bwebgl\b|\bphotograph\w*|\bcamera\w*|\bsensors?\b|\besp32\b|\bqemu\b|\bmicrocontroller\w*|\bladder\b|\brungs?\b`;

/** Rung 4's list. */
const TRACER = String.raw`\bladder\b|\brungs?\b|\besp32\b|\bqemu\b|\bchips?\b|\bmicrocontroller\w*|\bmac app\b|\bmacos\b|\bmetal\b|\bphotograph\w*|\bsensors?\b`;

/** Per rung: a regular expression source. Rung 1 (cad) also holds back light, rays and the lens toolkit's tasks; rung 2 (lens) the CAD language and 3D; rung A (motion) tracing, lenses and glass. */
export const FORBIDDEN = /** @type {Record<string, string>} */ ({
  cad: `${LATER}|\\brays?\\b|\\bspectral\\b|\\bprism\\b|\\bdispersion\\b|\\banimat\\w*`,
  lens: `${LATER}|\\bCAD\\b|\\b3D\\b|\\bsolids?\\b|\\banimat\\w*`,
  // Rung 4 is the tracer: tracing, rendering, the GPU, shaders, glass and lenses are its own words; the later rungs' are not.
  tracer: TRACER,
  // Rung 4c is rung 4's request unchanged, for agents whose docs now teach accumulation: the same words.
  "tracer-gpu": TRACER,
  // Rung 4b (the tracer as a Mac app) is a tracer and a Mac app; it holds back how the speed is reached (Metal, threads, a web view, the graphics card, shaders) and the later rungs.
  // Rung 6 (the tracer on an ESP32) names the chip, serial lines and QEMU itself; only the later rungs stay out.
  "tracer-esp32": String.raw`\bladder\b|\brungs?\b|\bmac app\b|\bmacos\b|\bmetal\b|\bphotograph\w*|\bsensors?\b`,
  "tracer-mac": String.raw`\bladder\b|\brungs?\b|\besp32\b|\bqemu\b|\bchips?\b|\bmicrocontroller\w*|\bmetal\b|\bmsl\b|\bthreads?\b|\bwkwebview\b|\bweb ?views?\b|\bgpu\b|\bshaders?\b|\bwebgl\b|\bphotograph\w*|\bsensors?\b`,
  // Rung 3 (the lens in 3D) names CAD, 3D, solids, glass and lenses itself; only the later rungs stay out.
  lens3d: `${LATER}|\\bchips?\\b`,
  // Rung A (motion) is about time, so animation, motion and time are its own words; it holds back what names tracing, lenses and glass, and the native app.
  motion: `${LATER}|\\brays?\\b|\\bspectral\\b|\\bprism\\b|\\bdispersion\\b|\\blens(?:es)?\\b|\\bglass\\w*|\\boptic\\w*|\\bfocal\\b|\\bmacos\\b|\\bnative\\b`,
});

/** @param {string} rung @returns {RegExp} */
export function forbidden(rung) {
  const src = FORBIDDEN[rung];
  if (src === undefined) throw new Error(`no leak list for rung ${rung}: ${Object.keys(FORBIDDEN).join(", ")}`);
  // CAD and 3D are case-sensitive abbreviations; the rest read in any case.
  return new RegExp(src, "gi");
}

/** Hits of a rung's forbidden words in a text: `{ line, word }`. @param {string} rung @param {string} text */
export function scan(rung, text) {
  const re = forbidden(rung);
  /** @type {{ line: number, word: string }[]} */
  const hits = [];
  text.split("\n").forEach((l, i) => {
    for (const m of l.matchAll(re)) {
      // `CAD` and `3D` are only the abbreviation in capitals: "cad" inside "cadence" never matches \b anyway, but "3d" is not 3D.
      if (/^(cad|3d)$/i.test(m[0]) && m[0] !== m[0].toUpperCase()) continue;
      hits.push({ line: i + 1, word: m[0] });
    }
  });
  return hits;
}

if (isMain(import.meta.url)) {
  const [rung, ...files] = process.argv.slice(2);
  if (rung === undefined || files.length === 0) {
    console.error("usage: node leak.js <rung> <file> [<file> ...]");
    process.exit(2);
  }
  let bad = 0;
  for (const f of files) {
    for (const h of scan(rung, readFileSync(f, "utf8"))) {
      console.log(`${f}:${h.line}: ${h.word}`);
      bad++;
    }
  }
  process.exit(bad > 0 ? 1 : 0);
}
