// The CAD adapter's probe: what a fresh Sonnet is asked to print (points inside or outside, first-hit rays), the
// seeded stream both sides draw from, and the comparison against the brute-force oracle in cad-oracle.js.
import { readFileSync } from "node:fs";
import { firstHit, parts, surfaceDistance } from "./cad-oracle.js";
import { isMain } from "./common.js";

export const POINTS = 20000;
export const RAYS = 1000;
export const POINT_SEED = 12345;
export const RAY_SEED = 4242;
/** Points within this of any surface are not compared (the leg's edge rule may differ at the surface), mm. */
export const SKIN = 0.01;
/** A part passes when this share of compared points differs. */
export const MISMATCH_BAR = 0.0005;
/** Ray hits agree within this, mm. */
export const RAY_TOL = 1e-6;
const M = 2147483647;

/** Park-Miller (a = 16807, m = 2^31 - 1) as exact f64 arithmetic: x' = x - m floor(a x / m); u = x / m in (0, 1). @param {number} seed */
export function stream(seed) {
  let x = seed;
  return () => {
    const ax = 16807 * x;
    x = ax - M * Math.floor(ax / M);
    return x / M;
  };
}

/** A part's padded bounding box, rounded to 6 decimals so the spec and the checker hold the same numbers. @param {import("./cad-oracle.js").Part} part */
export function bbox(part) {
  const r = (/** @type {number[]} */ v) => v.map((x) => Number(x.toFixed(6)));
  return [r(part.bbox[0]), r(part.bbox[1])];
}

/** @param {import("./cad-oracle.js").Part} part @returns {number[][]} */
export function pointsFor(part) {
  const [lo, hi] = bbox(part);
  const u = stream(POINT_SEED);
  return Array.from({ length: POINTS }, () => [0, 1, 2].map((i) => lo[i] + u() * (hi[i] - lo[i])));
}

/** @param {import("./cad-oracle.js").Part} part @returns {{ o: number[], d: number[] }[]} */
export function raysFor(part) {
  const [lo, hi] = bbox(part);
  const u = stream(RAY_SEED);
  return Array.from({ length: RAYS }, () => {
    const o = [0, 1, 2].map((i) => lo[i] + u() * (hi[i] - lo[i]));
    const raw = [0, 1, 2].map(() => 2 * u() - 1);
    const len = Math.hypot(...raw);
    return { o, d: raw.map((x) => x / len) };
  });
}

/** The probe's output format, in one text the adapter reads. @param {import("./cad-oracle.js").Part[]} all */
export function specText(all) {
  const rows = all.map((p) => {
    const [lo, hi] = bbox(p);
    return `| ${p.key} | ${lo.join(" ")} | ${hi.join(" ")} |`;
  });
  return `# The probe

Write \`probe.bench\` here: a Bench file that uses the package in \`packages/\` and prints, for each of the eight parts below, the answers this page asks for. Do not edit anything in \`packages/\`. If a part can not be built with what the package exports, say so in \`PROBE-REPORT.md\` and print \`missing <part>\` for it.

## The parts

Each part is the one described in \`parts.md\` under the same name (a lowercase name with spaces turned to hyphens is its key). Build it in millimeters with its axes as follows: the origin is the middle of the ball, the block, the two balls (their centers are on the x axis, at -5 and +5), the overlap and the three rods (rod axes along x, y and z); a lens has its axis along z, its front surface vertex at z = 0 and its back toward +z (a doublet's second glass starts where the first ends). Each box below is the part's bounding box, padded by 10 percent. A rod is at least 12 long.

| key | box minimum x y z | box maximum x y z |
|---|---|---|
${rows.join("\n")}

## The points

For each part, ${POINTS} points, drawn like this. \`x\` starts at ${POINT_SEED} for each part. For each number you need, do \`x = x - 2147483647 * floor(16807 * x / 2147483647)\` in 64-bit floats (it is exact), then use \`u = x / 2147483647\`. A point takes three numbers in a row, for x, then y, then z: coordinate = minimum + u * (maximum - minimum).

Print one line per part: \`points <key> <bits>\`, where \`<bits>\` is ${POINTS} characters, \`1\` for a point inside the part (in any of its glasses) and \`0\` for a point outside.

## The rays (only if the package can answer them)

For each part, ${RAYS} rays from the same kind of stream, starting at \`x = ${RAY_SEED}\` for each part. A ray takes six numbers in a row: the origin as for a point (x, y, z in the box), then \`a, b, c = 2u - 1\` for three more numbers, the direction being (a, b, c) divided by its length. The answer for a ray is the distance t > 0 along it to the first place where it goes from outside to inside the part or from inside to outside, or \`-\` if it never does.

Print one line per part: \`rays <key> <t> <t> ...\`, ${RAYS} answers, each a number in millimeters or \`-\`. If the package has no way to ask this, print \`rays <key> none\` and say so in \`PROBE-REPORT.md\`.

## Report

\`PROBE-REPORT.md\`: how many lines \`probe.bench\` has, how many minutes you took, what you had to guess, and any edit you wished you could make to the package.
`;
}

/** The adapter's own brief. Names no other task. */
export function adapterPrompt() {
  return `You are helping check a package someone else wrote. In this folder, \`packages/\` holds a Bench package for solid modeling, and \`wb/\` holds the documentation for Bench and its \`wb\` command (start at \`wb/SETUP.md\`). \`probe-spec.md\` says what to write. Write \`probe.bench\` and \`PROBE-REPORT.md\` here, run each Program of your probe with \`wb bench play probe.bench --program <name>\` (it prints the Program's text) until it prints what the spec asks for, and stop. A Program has its own step budget, so one Program per part is fine. Do not edit \`packages/\`: if you need an edit, say what it is in the report. Work only in this folder.
`;
}

/** @param {string} text */
export function parseProbe(text) {
  /** @type {Map<string, string>} */
  const points = new Map();
  /** @type {Map<string, string[] | "none">} */
  const rays = new Map();
  /** @type {string[]} */
  const missing = [];
  for (const line of text.split("\n")) {
    let m = line.match(/\bpoints ([a-z-]+) ([01]+)\s*$/);
    if (m) points.set(m[1], m[2]);
    m = line.match(/\brays ([a-z-]+) (none|[-0-9.eE+ ]+)\s*$/);
    if (m) rays.set(m[1], m[2] === "none" ? "none" : m[2].trim().split(/\s+/));
    m = line.match(/\bmissing ([a-z-]+)\s*$/);
    if (m) missing.push(m[1]);
  }
  return { points, rays, missing };
}

/**
 * Compares one part's printed answers with the oracle.
 * @param {import("./cad-oracle.js").Part} part @param {ReturnType<typeof parseProbe>} probe
 * @returns {{ points: { status: "ok" | "bad" | "absent" | "malformed", mismatches: number, compared: number, skipped: number, rate: number }, rays: { status: "ok" | "bad" | "none" | "absent" | "malformed", worst: number, compared: number } }}
 */
export function compareProbe(part, probe) {
  const bits = probe.points.get(part.key);
  /** @type {ReturnType<typeof compareProbe>["points"]} */
  let pts = { status: "absent", mismatches: 0, compared: 0, skipped: 0, rate: 1 };
  if (bits !== undefined) {
    if (bits.length !== POINTS) pts = { status: "malformed", mismatches: 0, compared: 0, skipped: 0, rate: 1 };
    else {
      let mismatches = 0;
      let skipped = 0;
      const all = pointsFor(part);
      for (let i = 0; i < POINTS; i++) {
        if (surfaceDistance(part, all[i]) < SKIN) {
          skipped++;
          continue;
        }
        if ((bits[i] === "1") !== part.inside(all[i])) mismatches++;
      }
      const compared = POINTS - skipped;
      const rate = mismatches / compared;
      pts = { status: rate <= MISMATCH_BAR ? "ok" : "bad", mismatches, compared, skipped, rate };
    }
  }
  const r = probe.rays.get(part.key);
  /** @type {ReturnType<typeof compareProbe>["rays"]} */
  let rays = { status: "absent", worst: 0, compared: 0 };
  if (r === "none") rays = { status: "none", worst: 0, compared: 0 };
  else if (r !== undefined) {
    if (r.length !== RAYS) rays = { status: "malformed", worst: 0, compared: 0 };
    else {
      let worst = 0;
      const all = raysFor(part);
      for (let i = 0; i < RAYS; i++) {
        const want = firstHit(part, all[i].o, all[i].d);
        const got = r[i] === "-" ? null : Number(r[i]);
        if (want === null && got === null) continue;
        worst = want === null || got === null ? Infinity : Math.max(worst, Math.abs(want - got));
      }
      rays = { status: worst <= RAY_TOL ? "ok" : "bad", worst, compared: RAYS };
    }
  }
  return { points: pts, rays };
}

/** The probe's lines from a `wb run` print: the text rows' contents, the ones that start `points`, `rays`, `motion` or `missing`. @param {string} out */
export function extractProbe(out) {
  return out
    .split("\n")
    .map((l) => l.replace(/^\s*text\s+\S+\s{2,}/, "").trim())
    .filter((l) => /^(points|rays|motion|missing) /.test(l))
    .join("\n");
}

if (isMain(import.meta.url)) {
  const [cmd, file] = process.argv.slice(2);
  if (cmd === "spec") process.stdout.write(specText(parts()));
  else if (cmd === "prompt") process.stdout.write(adapterPrompt());
  else if (cmd === "extract") process.stdout.write(`${extractProbe(readFileSync(file, "utf8"))}\n`);
  else {
    console.error("usage: node probe-spec.js spec | prompt | extract <wb run output>");
    process.exit(2);
  }
}
