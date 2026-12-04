// A leg's proposals, judged in a thread of their own: proposals.js and its adapters are the leg's JavaScript, so
// nothing they patch reaches the checker's own globals, and a `process.exit` in them ends only the thread.
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

/** @import { Task } from "./spec.js" */
/** @import { Judged } from "./leg.js" */
/** @import { Effort } from "./timing.js" */

/** @typedef {Judged & { why: string, calls: string }} Proposed */
/** @typedef {{ task: Task, dir: string, names: string[], scale?: number, timing?: boolean | Effort }} Asked  `names`: the entries that want a proposal */
/** @typedef {{ problems: Array<import("./source.js").Problem>, proposed: Record<string, Proposed> }} Answer */

/** @param {Asked} asked @returns {Promise<Answer>} */
export function judgeProposals(asked) {
  return new Promise((resolve) => {
    const worker = new Worker(new URL(import.meta.url), { workerData: asked });
    let why = "";
    const ended = (/** @type {string} */ message) => resolve({ problems: [{ code: "BP120", file: "proposals.js", message }], proposed: {} });
    worker.on("message", (/** @type {Answer} */ answer) => { resolve(answer); void worker.terminate(); });
    worker.on("error", (e) => { why = /** @type {Error} */ (e).message; });
    worker.on("exit", (code) => ended(`it ended the thread that reads it (${why || `exit ${code}`}): no proposal is judged`));
  });
}

/** The thread's work. @param {Asked} asked */
async function answer({ task, dir, names, scale, timing }) {
  // leg.js imports this file, so it is loaded here, after this module has run: awaited at the top it never would
  const { judgeProposal, TASK } = await import("./leg.js");
  const { readBench } = await import("./source.js");
  const { readProposals } = await import("./proposals.js");
  const { units } = readBench(dir);
  const read = await readProposals(dir, Object.keys(TASK[task].entries));
  const proposed = Object.fromEntries(names.flatMap((name) => (read.proposals[name] ? [[name, judgeProposal(task, name, read.proposals[name], units, { scale, timing })]] : [])));
  parentPort?.postMessage({ problems: read.problems, proposed });
}

if (!isMainThread && workerData?.names) void answer(/** @type {Asked} */ (workerData));
