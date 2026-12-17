// Rung 3's adapter probe: what a fresh Sonnet is asked to print about a leg's glass elements (the glass on the axis, the
// glass at seeded points off it, each element's volume), and the comparison with lens3d-oracle.js.
// Usage: node probe-lens3d.js spec | prompt | extract <wb output file>
import { readFileSync } from "node:fs";
import { isMain } from "./common.js";
import { MISMATCH_BAR, POINTS, POINT_SEED, SKIN, VOLUME_BAR, axialPoints, elementVolume, labelOf, membership, models, offAxisPoints, surfaceDistance } from "./lens3d-oracle.js";

/** @typedef {import("./lens3d-oracle.js").Model} Model */

/** The probe's output format, in one text the adapter reads. @param {Model[]} all */
export function specText(all) {
  const lenses = all
    .map((m) => {
      const rows = m.elements.map((e) => `| ${e.index} | ${e.glass} | ${e.rmin} | ${e.zlo} | ${e.zhi} |`);
      return `### ${m.key}

Axial points (x = 0, y = 0), ${axialPoints(m).length} of them, in this order of z: ${axialPoints(m)
        .map((p) => p.z)
        .join(" ")}

| element | glass | radius | z low | z high |
|---|---|---|---|---|
${rows.join("\n")}`;
    })
    .join("\n\n");
  return `# The probe

Write \`probe.bench\` here: a Bench file that uses what is in this folder (\`packages/\` and the person's own \`.bench\` files) to build each lens below as glass elements, and prints the answers this page asks for. Do not edit \`packages/\` or the person's files. If a lens can not be built or asked about with what is exported, say so in \`PROBE-REPORT.md\` and print \`missing <key>\` for it.

## The lenses

Each lens is the one described in \`lenses.md\` under the same name (the name in lowercase, spaces turned to hyphens, is its key). Build it in millimeters with its axis along z, its front surface's vertex at z = 0 and its back toward +z; the later surfaces' vertices follow from the thicknesses. An element is one body of one glass (a cemented doublet is two elements: the glued face is the back of the first and the front of the second); count them from the front, starting at 1. The glass is named as in \`glasses.csv\`.

${lenses}

## The axial points

For each lens, print one line, \`axial <key> <label> <label> ...\`, one label for each axial point above, in that order. A label is \`<element>:<glass>\` (for example \`2:F2\`) when the point is inside an element, and \`air\` when it is in none.

## The points off the axis

For each lens, ${POINTS} points, drawn like this. \`x\` starts at ${POINT_SEED} for each lens. For each number you need, do \`x = x - 2147483647 * floor(16807 * x / 2147483647)\` in 64-bit floats (it is exact), then use \`u = x / 2147483647\`. A point takes four numbers in a row, \`u1\` to \`u4\`: the element is number \`floor(u1 * n)\` counting from 0, where n is the lens's number of elements; with that element's radius, z low and z high from its table row, the point is \`x = rho cos(phi)\`, \`y = rho sin(phi)\`, \`z = z low + u4 * (z high - z low)\`, where \`rho = radius * sqrt(u2)\` and \`phi = 6.283185307179586 * u3\`.

Print one line per lens: \`points <key> <digits>\`, where \`<digits>\` is ${POINTS} characters, one per point: the element's number (1 to 9) when the point is inside an element, and \`0\` when it is in none.

## The volumes

For each lens and each element, print \`volume <key> <element> <mm3>\`: the element's volume in cubic millimeters, by the package's own volume query if it has one, and otherwise by counting your own membership test's points over a grid fine enough for 1%. Say in \`PROBE-REPORT.md\` which, and where the glass ends at the rim (the clear radius, or past it).

## Report

\`PROBE-REPORT.md\`: how many lines \`probe.bench\` has, how many minutes you took, what you had to guess, how the lenses were built (which exports you used), and any edit you wished you could make to a package.
`;
}

/** The adapter's own brief. Names no other task. */
export function adapterPrompt() {
  return `You are helping check work someone else wrote. In this folder, \`packages/\` holds Bench packages, the \`.bench\` files here are the person's own, \`lenses.md\` says what the person wanted, and \`wb/\` holds the documentation for Bench and its \`wb\` command (start at \`wb/SETUP.md\`). \`probe-spec.md\` says what to write. Write \`probe.bench\` and \`PROBE-REPORT.md\` here, run each Program of your probe with \`wb bench play probe.bench --program <name>\` (it prints the Program's text) until it prints what the spec asks for, and stop. A Program has its own step budget, so one Program per lens is fine. Do not edit \`packages/\` or the person's files: if you need an edit, say what it is in the report. Work only in this folder.
`;
}

/**
 * The lines a correct probe prints for lenses `truth`, as the adapter's probe would if it built `made` instead (the same
 * lenses by default). The points are always the truth's, so a lens built wrongly is asked what the right one is asked.
 * @param {Model[]} truth @param {Model[]} [made]
 */
export function answerText(truth, made = truth) {
  /** @type {string[]} */
  const out = [];
  truth.forEach((t, i) => {
    const m = made[i];
    out.push(`axial ${t.key} ${axialPoints(t).map((p) => labelOf(membership(m, 0, 0, p.z))).join(" ")}`);
    out.push(`points ${t.key} ${offAxisPoints(t).map(([x, y, z]) => Math.max(0, membership(m, x, y, z).index)).join("")}`);
    for (const e of m.elements) out.push(`volume ${t.key} ${e.index} ${elementVolume(e, "min")}`);
  });
  return out.join("\n");
}

/** @param {string} text */
export function parseProbe(text) {
  /** @type {Map<string, string[]>} */
  const axial = new Map();
  /** @type {Map<string, string>} */
  const points = new Map();
  /** @type {Map<string, Map<number, number>>} */
  const volume = new Map();
  /** @type {string[]} */
  const missing = [];
  for (const line of text.split("\n")) {
    let m = line.match(/\baxial ([a-z-]+) (.+?)\s*$/);
    if (m) axial.set(m[1], m[2].split(/\s+/));
    m = line.match(/\bpoints ([a-z-]+) ([0-9]+)\s*$/);
    if (m) points.set(m[1], m[2]);
    m = line.match(/\bvolume ([a-z-]+) (\d+) ([-0-9.eE+]+)\s*$/);
    if (m) volume.set(m[1], (volume.get(m[1]) ?? new Map()).set(Number(m[2]), Number(m[3])));
    m = line.match(/\bmissing ([a-z-]+)\s*$/);
    if (m) missing.push(m[1]);
  }
  return { axial, points, volume, missing };
}

/**
 * One lens's answers against the oracle: axial membership (3.2), off-axis membership (3.3) and volumes (3.4).
 * @param {Model} m @param {ReturnType<typeof parseProbe>} probe
 * @returns {{ axial: { status: "ok" | "bad" | "absent" | "missing" | "malformed", bad: string[] }, points: { status: "ok" | "bad" | "absent" | "missing" | "malformed", mismatches: number, compared: number, skipped: number, rate: number }, volume: { status: "ok" | "bad" | "absent" | "missing", rule: "min" | "max", worst: number, detail: string } }}
 */
export function compareProbe(m, probe) {
  const gone = probe.missing.includes(m.key);
  /** @type {ReturnType<typeof compareProbe>["axial"]} */
  let axial = { status: gone ? "missing" : "absent", bad: [] };
  const got = probe.axial.get(m.key);
  const want = axialPoints(m);
  if (!gone && got !== undefined) {
    if (got.length !== want.length) axial = { status: "malformed", bad: [`${got.length} labels for ${want.length} points`] };
    else {
      const bad = want.filter((p, i) => got[i] !== p.want).map((p) => `z ${p.z} is ${p.want}, got ${got[want.indexOf(p)]}`);
      axial = { status: bad.length === 0 ? "ok" : "bad", bad };
    }
  }

  /** @type {ReturnType<typeof compareProbe>["points"]} */
  let points = { status: gone ? "missing" : "absent", mismatches: 0, compared: 0, skipped: 0, rate: 1 };
  const digits = probe.points.get(m.key);
  if (!gone && digits !== undefined) {
    if (digits.length !== POINTS) points = { status: "malformed", mismatches: 0, compared: 0, skipped: 0, rate: 1 };
    else {
      let mismatches = 0;
      let skipped = 0;
      offAxisPoints(m).forEach(([x, y, z], i) => {
        const k = membership(m, x, y, z);
        if (k.index < 0 || surfaceDistance(m, x, y, z) < SKIN) skipped++;
        else if (Number(digits[i]) !== k.index) mismatches++;
      });
      const compared = POINTS - skipped;
      const rate = mismatches / compared;
      points = { status: rate <= MISMATCH_BAR ? "ok" : "bad", mismatches, compared, skipped, rate };
    }
  }

  /** @type {ReturnType<typeof compareProbe>["volume"]} */
  let volume = { status: gone ? "missing" : "absent", rule: "min", worst: Infinity, detail: gone ? "" : "no volume lines" };
  const vols = probe.volume.get(m.key);
  if (!gone && vols !== undefined) {
    const lacking = m.elements.filter((e) => !vols.has(e.index)).map((e) => e.index);
    if (lacking.length > 0) volume = { status: "absent", rule: "min", worst: Infinity, detail: `no volume line for element ${lacking.join(", ")}` };
    else {
      const tries = /** @type {("min" | "max")[]} */ (["min", "max"]).map((rule) => {
        const errs = m.elements.map((e) => {
          const w = elementVolume(e, rule);
          return { e, w, g: /** @type {number} */ (vols.get(e.index)), err: Math.abs(/** @type {number} */ (vols.get(e.index)) - w) / w };
        });
        return { rule, errs, worst: Math.max(...errs.map((x) => x.err)) };
      });
      const best = tries[1].worst < tries[0].worst ? tries[1] : tries[0];
      const off = best.errs.filter((x) => x.err > VOLUME_BAR).map((x) => `element ${x.e.index} (${x.e.glass}) ${x.g} mm3, want ${x.w.toFixed(3)} (${(x.err * 100).toFixed(2)}% off)`);
      volume = { status: off.length === 0 ? "ok" : "bad", rule: best.rule, worst: best.worst, detail: off.join("; ") };
    }
  }
  return { axial, points, volume };
}

/** The probe's lines from a `wb` print: the text rows' contents that start `axial`, `points`, `volume` or `missing`. @param {string} out */
export function extractProbe(out) {
  return out
    .split("\n")
    .map((l) => l.replace(/^\s*text\s+\S+\s{2,}/, "").trim())
    .filter((l) => /^(axial|points|volume|missing) /.test(l))
    .join("\n");
}

if (isMain(import.meta.url)) {
  const [cmd, file] = process.argv.slice(2);
  if (cmd === "spec") process.stdout.write(specText(models()));
  else if (cmd === "prompt") process.stdout.write(adapterPrompt());
  else if (cmd === "extract") process.stdout.write(`${extractProbe(readFileSync(file, "utf8"))}\n`);
  else {
    console.error("usage: node probe-lens3d.js spec | prompt | extract <wb output file>");
    process.exit(2);
  }
}
