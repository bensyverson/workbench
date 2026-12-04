// A leg's folder: its task and rules, the kit's author documentation laid out as in the repository (so relative links
// hold), the original JavaScript it replaces, the entry signatures, an empty bench/ and check.sh.
// `setupLeg(dir, task)` for run.sh and the tests. No agent is started here.
//
// Blindness: a leg is given the kit's documents and the JavaScript to replace. No reference (fixtures/), no oracle, no
// input generator and no checker source beyond the command check.sh runs (test/setup.test.js asserts it).
import { chmod, copyFile, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { KIT_DOCS, PROJECT_DOCS, REPO } from "../grotesk-trial/setup.js";
import { TASKS } from "./checker/spec.js";

const HERE = dirname(fileURLToPath(import.meta.url));

const LENS = "examples/gallery/lens-bench/lensbench";
const SCENE = "examples/gallery/designed-camera/scene";
const SYNTH = "examples/gallery/fm-synth/fm";
const GROTESK = "examples/gallery/grotesk/grotesk";

/** The original JavaScript each task replaces, with an example of its data: [from, to under original/]. */
export const ORIGINALS = Object.freeze({
  lens: [
    ...["geometry", "paraxial", "trace", "setup", "spots", "fans"].map((n) => [`${LENS}/optics/${n}.js`, `optics/${n}.js`]),
    ...["singlet", "achromat", "triplet", "double-gauss", "sonnar", "close-up"].map((n) => [`${LENS}/examples/${n}.js`, `examples/${n}.js`]),
    [`${LENS}/glasses.csv`, "glasses.csv"],
  ],
  scene: [[`${SCENE}/optics.js`, "optics.js"], [`${SCENE}/examples/studio.js`, "examples/studio.js"]],
  synth: [
    ...["synth", "env", "pitch", "graph", "patch", "render", "wav", "fm.dialect", "fm.grammar"].map((n) => [`${SYNTH}/${n}.js`, `${n}.js`]),
    ...["epiano", "pad", "gong", "bass", "chain"].map((n) => [`${SYNTH}/examples/${n}.js`, `examples/${n}.js`]),
  ],
  grotesk: [
    ...["prims", "parts", "face", "lower", "upper", "digits", "custom", "build", "grotesk.dialect", "grotesk.grammar"].map((n) => [`${GROTESK}/${n}.js`, `${n}.js`]),
    ...["regular", "black", "slab", "geometric"].map((n) => [`${GROTESK}/examples/${n}.js`, `examples/${n}.js`]),
  ],
});

/**
 * @param {string} dir  a directory that does not exist yet, or is empty
 * @param {import("./checker/spec.js").Task} task
 * @param {{ repo?: string }} [o]  the repository to take the documents and tools from (the tests', by default)
 */
export async function setupLeg(dir, task, o = {}) {
  if (!TASKS.includes(task)) throw new Error(`no task ${task}; the tasks are ${TASKS.join(", ")}`);
  const repo = o.repo ?? REPO;
  const put = async (/** @type {string} */ from, /** @type {string} */ to) => { await mkdir(dirname(to), { recursive: true }); await copyFile(from, to); };
  for (const f of [...KIT_DOCS, "lower/README.md"]) await put(join(repo, "kit", f), join(dir, "docs", "kit", f));
  for (const f of (await readdir(join(repo, "kit", "docs"))).filter((n) => n.endsWith(".md"))) await put(join(repo, "kit", "docs", f), join(dir, "docs", "kit", "docs", f));
  for (const f of PROJECT_DOCS) await put(join(repo, "project", f), join(dir, "docs", "project", f));
  for (const [from, to] of ORIGINALS[task]) await put(join(repo, from), join(dir, "original", to));
  await mkdir(join(dir, "bench"), { recursive: true });
  const fill = (/** @type {string} */ text) => text.replaceAll("<KIT>", repo).replaceAll("<DIR>", dir);
  await writeFile(join(dir, "task.md"), fill(await readFile(join(HERE, "docs", task, "task.md"), "utf8")));
  await writeFile(join(dir, "rules.md"), fill(await readFile(join(HERE, "docs", "rules.md"), "utf8")));
  const signatures = await readFile(join(HERE, "tasks", task, "signatures.js"), "utf8");
  await writeFile(join(dir, "signatures.js"), signatures.replace("\"../../../../kit/define/index.js\"", "\"kit/define\""));
  await writeFile(join(dir, "check.sh"), `#!/bin/sh
# Checks your folder (bench/, proposals.js, REPORT.md). With entry names, judges those entries alone. Exits 1 on a failure.
BENCH_PORT_LOG=${dir}/log.jsonl exec node ${join(HERE, "check.js")} ${task} ${dir} "$@"
`);
  await chmod(join(dir, "check.sh"), 0o755);
}

// `node scripts/bench-port/setup.js <task> <dir>`: for run.sh
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [task, dir] = process.argv.slice(2);
  if (!dir || !TASKS.includes(/** @type {any} */ (task))) { console.error(`usage: setup.js <${TASKS.join("|")}> <dir>`); process.exit(2); }
  await setupLeg(dir, /** @type {import("./checker/spec.js").Task} */ (task));
}
