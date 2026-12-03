// The thread a run happens on, so wb.js can end one that never returns and what a package prints stays off wb's own
// output. It reads the files, hands them to kit/wb and posts back what to print.

import { statSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { parentPort, workerData } from "node:worker_threads";
import { open, play, check, show, packagesOf, format, envelope, exitOf, formatCheck, checkEnvelope, checkExit, formatShow, showEnvelope, preview, formatPreview, previewEnvelope, previewExit, failure, errorRows, BadRequest } from "../../kit/wb/index.js";
import { MANIFEST_PATH } from "../../kit/package/index.js";
import { readPackageDir } from "../pkg/dir.js";
import { glueOf } from "../../kit/core/sources.js";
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

/** A target that cannot be read. */
class Unreadable extends Error {}

/**
 * The glue and the package folders beside it that it imports, each read as the page fetches it; a folder that is not
 * there is left for `open` to name.
 * @param {string} target
 * @returns {Promise<{ source: import("../../kit/wb/open.js").Source }>}
 */
async function readGlue(target) {
  const { glue } = glueOf(target, new Uint8Array(readFileSync(target)));
  if (!glue) throw new Unreadable(`${target} is not UTF-8 text`);
  const found = packagesOf(glue.text).map((name) => /** @type {const} */ ([name, join(dirname(target), name)])).filter(([, dir]) => statOf(dir)?.isDirectory());
  const root = servedRoot(dirname(target));
  const fetched = await Promise.all(found.map(async ([name, dir]) => /** @type {const} */ ([name, await readListed(dir, root)])));
  return { source: { glue, packages: Object.fromEntries(fetched.map(([name, p]) => [name, p.files])), roots: Object.fromEntries(found), problems: fetched.flatMap(([, p]) => p.diagnostics) } };
}

/** The package folder a file is in, or null. @param {string} file */
function packageOf(file) {
  for (let dir = dirname(file); ; dir = dirname(dir)) {
    if (statOf(join(dir, MANIFEST_PATH))?.isFile()) return dir;
    if (dirname(dir) === dir) return null;
  }
}

/**
 * What the target names: a package folder, a file in one (an example, which kit/wb judges), or a glue file. A package
 * is read whole, so what its manifest does not list is checked too.
 * @param {string} target @param {import("./args.js").Request["verb"]} verb
 */
async function read(target, verb) {
  const stat = statOf(target);
  if (!stat) throw new Unreadable(`${target} does not exist`);
  if (verb === "run") {
    if (stat.isDirectory()) throw new Unreadable(`${target} is a folder, and a target is a glue file`);
    return readGlue(target);
  }
  const folder = stat.isDirectory() ? target.replace(/\/+$/, "") : packageOf(target);
  if (folder === null) return readGlue(target);
  const example = stat.isDirectory() ? undefined : relative(folder, target).split(sep).join("/");
  return { source: { package: { root: folder, files: readPackageDir(folder) }, ...(example === undefined ? {} : { example }) } };
}

/** @param {import("./args.js").Request} request @returns {Promise<import("./answer.js").Answer>} */
async function answer({ verb, target, view, size, png, seconds, seed, wallGuard, json, state, taps, at, inputs }) {
  const deadline = Date.now() + wallGuard * 1000;
  /** @type {Awaited<ReturnType<typeof read>>} */
  let got;
  try { got = await read(target, verb); } catch (e) { return failed(failure("source_unreadable", messageOf(e), verb === "run" ? "give the path of a glue file, with its package folders beside it" : "give the path of a glue file with its package folders beside it, or of a package folder or one of its examples"), json); }
  const { source } = got;
  const options = { seconds, seed, expired: () => Date.now() >= deadline, uncaught: () => heard };
  /** @param {string} rows @param {import("../../kit/wb/format.js").Envelope} result @param {number} status */
  const said = (rows, result, status) => ({ stdout: json ? `${JSON.stringify(result)}\n` : rows, stderr: result.ok ? "" : errorRows(result), status });
  try {
    if (verb === "show") {
      const shown = await show(source, ENV);
      const result = showEnvelope(shown);
      return said(formatShow(shown), result, result.ok ? 0 : result.error.exit);
    }
    if (verb === "preview") {
      const previewed = await preview(source, { view: /** @type {string} */ (view), state: /** @type {string | undefined} */ (state), size, png }, ENV);
      for (const file of previewed.files) {
        try { writeFileSync(file.path, file.png); } catch (e) { return failed(failure("bad_request", `could not write ${file.path}: ${messageOf(e)}`, "give --png a file in a folder that is there and can be written"), json); }
      }
      const result = previewEnvelope(previewed);
      return said(formatPreview(previewed), result, previewExit(previewed));
    }
    if (verb === "check") {
      const report = await check(source, options, ENV);
      return said(formatCheck(report), checkEnvelope(report), checkExit(report));
    }
    const report = await play(await open(/** @type {import("../../kit/wb/open.js").Source} */ (source), ENV), { ...options, state, taps, at, inputs }, ENV);
    return said(format(report), envelope(report), exitOf(report));
  } catch (e) {
    if (e instanceof BadRequest) return failed(failure("bad_request", e.message, e.remedy), json);
    throw e;
  }
}

process.on("uncaughtException", (e) => heard.push(messageOf(e)));
process.on("unhandledRejection", (e) => heard.push(`unhandled: ${messageOf(e)}`));
// an await that never settles then waits for wb.js's wall guard, where an idle thread would just end
setInterval(() => {}, 1000);
// caught here, since the handler above would otherwise hold wb's own failure as a package's
parentPort?.postMessage(await answer(workerData).catch((e) => failed(failure("internal", messageOf(e), "this is a fault in the kit or in wb: report it with this message"), workerData.json)));
