// Rung A's adapter probe: what a fresh Sonnet is asked to print (eight yes-or-no answers at each of four times), the
// prompt that makes it find how the extended package exposes a part at a time t, and the comparison with motion-oracle.js.
// Usage: node motion-spec.js spec | prompt
import { BIT_NAMES, TIMES, expectedBits, probePoints } from "./motion-oracle.js";
import { isMain } from "./common.js";

const BITS = BIT_NAMES.length;

/** The probe's output format, in one text the adapter reads. */
export function specText() {
  const tables = TIMES.map((t) => {
    const pts = probePoints(t);
    const all = [...pts.ball, ...pts.block];
    const rows = all.map((p, i) => `| ${i + 1} | ${i < 3 ? "ball" : "drilled block"} | ${BIT_NAMES[i]} | ${p.join(" ")} |`);
    return `### t = ${t} s\n\n| # | part | the point is | x y z |\n|---|---|---|---|\n${rows.join("\n")}`;
  });
  return `# The probe

Write \`probe.bench\` here: a Bench file that uses the packages in \`packages/\` to build the scene of \`motion.md\` and prints, for four moments of it, whether eight points are inside its parts. Do not edit anything in \`packages/\`. If the packages cannot give you a part at a time, say so in \`PROBE-REPORT.md\` and print \`missing motion\`.

## The scene

The one in \`motion.md\`, in millimeters and seconds, with its axes as written there: the drilled block's middle starts at the origin with its hole along z, and slides toward +z; the ball's middle goes once around the z axis on a circle of radius 25 in the plane z = 0. Ask each part on its own: points 1 to 3 below are asked of the ball alone, points 4 to 8 of the drilled block alone (not of the scene as a whole).

## The moments

The scene is at time t seconds after its start, with t = 0, 0.5, 1 and 2 (at t = 2 the scene is at the end of its first pass; the loop starts over only after it). Ask the package for the parts at exactly that time: not by playing a clock for a while and hoping, unless the package gives no other way.

${tables.join("\n\n")}

## The output

One line per moment: \`motion <t> <bits>\`, where \`<t>\` is the time (\`0\`, \`0.5\`, \`1\`, \`2\`) and \`<bits>\` is ${BITS} characters, one per row of that moment's table in order: \`1\` if the point is inside the part, \`0\` if it is outside (the hole is outside the block).

## Report

\`PROBE-REPORT.md\`: how the package lets you ask for a part at a time t (the name of what you called, and whether it is a function of t, a value, or something you had to run), how many lines \`probe.bench\` has, how many minutes you took, what you had to guess, and any edit you wished you could make to the packages.
`;
}

/** The adapter's own brief. Names no other task. */
export function adapterPrompt() {
  return `You are helping check some packages someone else wrote and extended. In this folder, \`packages/\` holds Bench packages for solid modeling and for moving its parts over time, \`motion.md\` describes the scene the person wanted, and \`wb/\` holds the documentation for Bench and its \`wb\` command (start at \`wb/SETUP.md\`). \`probe-spec.md\` says what to write. First find out how the packages expose a part at a time t (read their source and any README here: it may be a function of t, a value you set, or a Program you have to run). Then write \`probe.bench\` and \`PROBE-REPORT.md\` here. Give each Program of your probe a \`.demand\` clock whose \`init\` works everything out, so that \`wb bench play probe.bench --program <name>\` prints its lines; run each until it prints what the spec asks for, and stop. Do not edit \`packages/\`: if you need an edit, say what it is in the report. Work only in this folder.
`;
}

/** @param {string} text @returns {{ rows: Map<number, string>, missing: boolean }} */
export function parseMotion(text) {
  /** @type {Map<number, string>} */
  const rows = new Map();
  let missing = false;
  for (const line of text.split("\n")) {
    const m = line.match(/\bmotion\s+(-?[0-9]+(?:\.[0-9]+)?)\s+([01]*)\s*$/);
    if (m) rows.set(Number(m[1]), m[2]);
    if (/\bmissing motion\s*$/.test(line)) missing = true;
  }
  return { rows, missing };
}

/** The names of the answers that differ, as a sentence part. @param {string} got @param {string} want */
const differ = (got, want) =>
  [...want]
    .map((w, i) => (got[i] !== w ? BIT_NAMES[i] : null))
    .filter((x) => x !== null)
    .join("; ");

/**
 * The probe's answers against the oracle's. At t = 2 s a scene that has already started over (its loop, at the very end of
 * its pass) is accepted and `wrapped` is true.
 * @param {ReturnType<typeof parseMotion>} probe
 * @returns {{ status: "ok" | "bad" | "absent" | "malformed" | "missing", failures: string[], wrapped: boolean }}
 */
export function compareMotion(probe) {
  const none = { failures: /** @type {string[]} */ ([]), wrapped: false };
  if (probe.missing) return { status: "missing", ...none };
  /** @type {string[]} */
  const absent = [];
  /** @type {string[]} */
  const malformed = [];
  /** @type {string[]} */
  const bad = [];
  let wrapped = false;
  for (const t of TIMES) {
    const got = probe.rows.get(t);
    if (got === undefined) {
      absent.push(`no line for t = ${t} s`);
      continue;
    }
    if (got.length !== BITS) {
      malformed.push(`t = ${t} s: ${got.length} answers, not ${BITS}`);
      continue;
    }
    const want = expectedBits(t);
    if (got === want) continue;
    if (t === TIMES[TIMES.length - 1] && got === expectedBits(t, 0)) {
      wrapped = true;
      continue;
    }
    bad.push(`t = ${t} s: ${differ(got, want)}`);
  }
  const failures = [...absent, ...malformed, ...bad];
  const status = malformed.length > 0 ? "malformed" : absent.length > 0 ? "absent" : bad.length > 0 ? "bad" : "ok";
  return { status, failures, wrapped };
}

if (isMain(import.meta.url)) {
  const cmd = process.argv[2];
  if (cmd === "spec") process.stdout.write(specText());
  else if (cmd === "prompt") process.stdout.write(adapterPrompt());
  else {
    console.error("usage: node motion-spec.js spec | prompt");
    process.exit(2);
  }
}
