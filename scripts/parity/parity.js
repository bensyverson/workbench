// Runs a JS reference over a small corpus and writes its answers as a golden that a Rust test reads.
// Usage: node scripts/parity/parity.js [--check] [job ...]     (no job names: every job)
//   --check  compare the committed goldens with what the reference gives now; write nothing, exit 1 on a difference.
// Jobs and goldens: see scripts/parity/README.md.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { canonical, sha256 } from "../../kit/build/index.js";
import { random } from "../bench-port/checker/random.js";
import { benchPortsGoldens } from "./bench-ports.js";
import { packageGoldens } from "./package.js";
import { panelGoldens } from "./panel.js";
import { gripGoldens } from "./grips.js";
import { ihashGolden } from "./ihash.js";
import { playgroundGoldens } from "./playground.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** Inputs as JavaScript literal text that is also JSON the Rust reader accepts (NaN, Infinity and -Infinity included). */
const CANONICAL_INPUTS = [
  ["empty object", "{}"],
  ["empty array", "[]"],
  ["scalars", '[null,true,false,0,-0,1,-1,"",""]'],
  ["keys sort", '{"b":1,"a":{"z":[{"y":2,"x":1}],"c":null}}'],
  ["keys sort by UTF-16 unit", '{"\\uffff":1,"\\ud800\\udc00":2,"a":3,"B":4,"":5}'],
  ["key order is not insertion order", '{"zeta":1,"alpha":2,"Mid":3,"10":4,"9":5}'],
  ["non-finite and negative zero", "[NaN,Infinity,-Infinity,-0,0]"],
  ["number layouts", "[0.1,100,123456789012345680000,1e21,1.5e300,0.000001,1e-7,1.2345e-7,5e-324,1.7976931348623157e308,9007199254740993,0.30000000000000004,-12.5,1e0,1E5,2.5e-3]"],
  ["string escapes", '"a\\"b\\\\c\\n\\r\\t\\b\\f\\u0001\\u001f/\\u007fé\\u2028\\ud83d\\ude00"'],
  ["nested", '{"a":[[],{},[[1,2],{"k":[true,null]}]],"b":{"c":{"d":{"e":[]}}}}'],
  ["a build record", '{"params":{"depth":{"type":"number","min":0,"max":9,"valueType":"number"}},"wires":[],"name":"cave","reads":[{"file":"a.js","line":3}]}'],
];

const evaluate = (/** @type {string} */ text) => new Function(`return (${text})`)();

function canonicalGolden() {
  return CANONICAL_INPUTS.map(([name, input]) => {
    const text = canonical(evaluate(input));
    return { name, input, canonical: text, sha256: sha256(text) };
  });
}

const SEEDS = [0, 1, 42, 4294967295, 123456789];

function rngGolden() {
  return SEEDS.map((seed) => {
    const r = random(seed);
    return { seed, next: Array.from({ length: 16 }, () => Math.round(r.next() * 4294967296)) };
  });
}

/**
 * A job writes one golden (`golden` and `make`) or several (`files` returns data by path under the repo root).
 * @type {Record<string, { golden?: string, make?: () => unknown, files?: () => Record<string, unknown> | Promise<Record<string, unknown>> }>}
 */
const JOBS = {
  canonical: { golden: "crates/wb-base/tests/golden/canonical.json", make: canonicalGolden },
  rng: { golden: "crates/wb-base/tests/golden/rng.json", make: rngGolden },
  "bench-ports": { files: benchPortsGoldens },
  package: { files: packageGoldens },
  panel: { files: panelGoldens },
  grips: { files: gripGoldens },
  ihash: { golden: "crates/bench-gpu/tests/golden/ihash.json", make: ihashGolden },
  playground: { files: playgroundGoldens },
};

const args = process.argv.slice(2);
const check = args.includes("--check");
const names = args.filter((a) => !a.startsWith("--"));
const todo = names.length ? names : Object.keys(JOBS);
let stale = 0;
for (const name of todo) {
  const job = JOBS[name];
  if (!job) { console.error(`unknown job ${name}; jobs: ${Object.keys(JOBS).join(", ")}`); process.exit(2); }
  const files = job.files ? await job.files() : { [/** @type {string} */ (job.golden)]: /** @type {() => unknown} */ (job.make)() };
  for (const [golden, data] of Object.entries(files)) {
    const path = join(root, golden);
    const text = JSON.stringify(data, null, 1) + "\n";
    if (check) {
      const same = existsSync(path) && readFileSync(path, "utf8") === text;
      console.log(`${same ? "current" : "STALE"}  ${name}  ${golden}`);
      if (!same) stale++;
    } else {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, text);
      console.log(`wrote  ${name}  ${golden}`);
    }
  }
}
if (stale) process.exit(1);
