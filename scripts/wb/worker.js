// The thread a run happens on, so wb.js can end one that never returns and what a package prints stays off wb's own
// output. It reads the files, hands them to kit/wb and posts back what to print.

import { statSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parentPort, workerData } from "node:worker_threads";
import { open, play, packagesOf, format, envelope, exitOf, failure, errorRows } from "../../kit/wb/index.js";
import { glueOf } from "../../kit/page/host/sources.js";
import { readListed, servedRoot } from "./package-files.js";
import { failed } from "./answer.js";
import { ENV } from "./env.js";

/**
 * What a package threw outside any call, which the page lists and goes on from.
 * @type {string[]}
 */
const heard = [];
/** @param {unknown} e */
const messageOf = (e) => (e instanceof Error ? e.message : String(e));

/** @param {string} path */
const statOf = (path) => { try { return statSync(path); } catch { return null; } };

/**
 * The glue and the package folders beside it that it imports, each read as the page fetches it; a folder that is not
 * there is left for `open` to name.
 * @param {string} target
 * @returns {Promise<{ source: import("../../kit/wb/open.js").Source } | { unreadable: string }>}
 */
async function read(target) {
  const stat = statOf(target);
  if (!stat) return { unreadable: `${target} does not exist` };
  if (stat.isDirectory()) return { unreadable: `${target} is a folder, and a target is a glue file` };
  const { glue } = glueOf(target, new Uint8Array(readFileSync(target)));
  if (!glue) return { unreadable: `${target} is not UTF-8 text` };
  const found = packagesOf(glue.text).map((name) => /** @type {const} */ ([name, join(dirname(target), name)])).filter(([, dir]) => statOf(dir)?.isDirectory());
  const root = servedRoot(dirname(target));
  const fetched = await Promise.all(found.map(async ([name, dir]) => /** @type {const} */ ([name, await readListed(dir, root)])));
  return { source: { glue, packages: Object.fromEntries(fetched.map(([name, p]) => [name, p.files])), roots: Object.fromEntries(found), problems: fetched.flatMap(([, p]) => p.diagnostics) } };
}

/** @param {import("./args.js").RunRequest} request @returns {Promise<import("./answer.js").Answer>} */
async function run({ target, seconds, seed, wallGuard, json }) {
  const deadline = Date.now() + wallGuard * 1000;
  /** @type {Awaited<ReturnType<typeof read>>} */
  let got;
  try { got = await read(target); } catch (e) { got = { unreadable: e instanceof Error ? e.message : String(e) }; }
  if ("unreadable" in got) return failed(failure("source_unreadable", got.unreadable, "give the path of a glue file, with its package folders beside it"), json);
  const report = await play(await open(got.source, ENV), { seconds, seed, expired: () => Date.now() >= deadline, uncaught: () => heard }, ENV);
  const result = envelope(report);
  return { stdout: json ? `${JSON.stringify(result)}\n` : format(report), stderr: result.ok ? "" : errorRows(result), status: exitOf(report) };
}

process.on("uncaughtException", (e) => heard.push(messageOf(e)));
process.on("unhandledRejection", (e) => heard.push(`unhandled: ${messageOf(e)}`));
// an await that never settles then waits for wb.js's wall guard, where an idle thread would just end
setInterval(() => {}, 1000);
// caught here, since the handler above would otherwise hold wb's own failure as a package's
parentPort?.postMessage(await run(workerData).catch((e) => failed(failure("internal", messageOf(e), "this is a fault in the kit or in wb: report it with this message"), workerData.json)));
