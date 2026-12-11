// Checks that every engine gives the same answer before anything is timed: runs each function on
// every engine and compares the sha-256 of stdout, and checks that `ui:` entries ignore
// `--engine` (they always run on the tree walker, which is the finding this measures around).
//
//   node scripts/view-timing/equivalence.mjs
// @ts-nocheck
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const WB = ROOT + "target/release/wb";
const RX = "scripts/view-timing/reaction/measure.bench";
const DD = "scripts/view-timing/datadesk/measure.bench";
const ENGINES = ["tree", "ir", "lir", "wasm", "c"];

const run = (args) => {
  const r = spawnSync("timeout", ["600", WB, ...args], { cwd: ROOT, encoding: "buffer", maxBuffer: 1 << 28 });
  if (r.status !== 0) throw new Error(`exit ${r.status}: ${r.stderr.toString().slice(0, 300)}`);
  return { sha: createHash("sha256").update(r.stdout).digest("hex").slice(0, 16), note: r.stderr.toString().trim() };
};

let bad = 0;
/** One function on every engine: one sha across all of them, or a disagreement. */
function same(label, file, fn, extra = []) {
  const out = ENGINES.map((e) => ({ e, ...run(["bench", "run", file, fn, "--engine", e, ...extra]) }));
  const shas = new Set(out.map((o) => o.sha));
  if (shas.size !== 1) bad++;
  console.log(`${shas.size === 1 ? "same " : "DIFF "} ${label.padEnd(24)} ${out.map((o) => `${o.e}=${o.sha}`).join(" ")}`);
  for (const o of out.filter((o) => o.note)) console.log(`      note ${o.e}: ${o.note}`);
}

// The per-pixel coloring, the view body, and the data desk's pipeline and node tree.
same("colorWork", RX, "colorWork");
same("colorSum(65536)", RX, "colorSum", ["[65536]"]);
same("colorN(16384)", RX, "colorN", ["[16384]"]);
same("colorN(262144)", RX, "colorN", ["[262144]"]);
same("cultureWorkCall", RX, "cultureWorkCall");
same("deskCompute", DD, "deskCompute");
same("deskComputeN(400)", DD, "deskComputeN", ["[400]"]);
same("deskNodes", DD, "deskNodes"); // wasm falls back at the default depth: noted, not a DIFF
same("deskNodes --depth 100", DD, "deskNodes", ["--depth", "100"]);

// The real views, called as the page calls them, with and without --engine c.
for (const [label, file, entry] of [["ui:culture", RX, "ui:culture"], ["ui:charts", DD, "ui:charts"]]) {
  const args = ["bench", "run", file, entry, "fixtureState", ...(label === "ui:culture" ? ["dish"] : ["roastery"]), "fixtureView"];
  const a = run(args);
  const b = run([...args, "--engine", "c"]);
  const ok = a.sha === b.sha;
  if (!ok) bad++;
  console.log(`${ok ? "same " : "DIFF "} ${label.padEnd(24)} tree=${a.sha} --engine c=${b.sha} (a ui: entry ignores --engine)`);
}

console.log(bad === 0 ? "\nall engines agree" : `\n${bad} disagreements`);
process.exit(bad === 0 ? 0 : 1);