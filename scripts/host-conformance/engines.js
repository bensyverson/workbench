// The one call over both browsers, and the probe that says which of them can run here.

import { spawnSync } from "node:child_process";
import { pageHtml } from "./page.js";
import { findChromium, runChromium } from "./chromium.js";
import { findSleepy, runSleepy } from "./sleepy.js";

/** @typedef {import("./types.js").EngineName} EngineName */
/** @typedef {import("./types.js").PageSource} PageSource */
/** @typedef {import("./types.js").PageRun} PageRun */
/** @typedef {import("./types.js").RunOptions} RunOptions */
/** @typedef {import("./types.js").Probe} Probe */
/** @typedef {(engine: EngineName, page: PageSource, options?: RunOptions) => Promise<PageRun>} Runner */

/** Every engine, in the order a suite runs them. @type {readonly EngineName[]} */
export const ENGINES = ["sleepy", "chromium"];

/**
 * Loads `page` in `engine` and returns the text of `options.selector` (default `#result`) once the page marked it done, plus the
 * console errors and warnings. Throws when the browser cannot start, the page never finishes within `timeoutMs`, or the
 * selector is missing. A page whose own script threw comes back with `failed: true`.
 * @type {Runner}
 */
export function runPage(engine, page, options = {}) {
  return engine === "sleepy" ? runSleepy(page, options) : runChromium(page, options);
}

/** The page the probe loads: it answers `ok` and logs one error, which is all a conformance test needs of the driver. */
const PROBE_PAGE = { html: pageHtml({ script: 'console.error("probe"); done("ok");' }) };

/**
 * Whether `engine` can run here: the binary is there and it loads a trivial page. A `why` names what is missing.
 * @param {EngineName} engine
 * @param {RunOptions} [options]
 * @param {Runner} [run] a fake in a test
 * @returns {Promise<Probe>}
 */
export async function probeEngine(engine, options = {}, run = runPage) {
  const binary = engine === "sleepy" ? findSleepy(options.binary) : findChromium(options.binary);
  if (!binary) {
    return {
      ok: false,
      why:
        engine === "sleepy"
          ? "`sleepy` is not installed (brew install bensyverson/tap/sleepy), so the WebKit half cannot run"
          : "no Chromium-family browser (Brave, Chrome or Chromium in /Applications; WB_CHROME names another), so the Chrome half cannot run",
    };
  }
  try {
    const got = await run(engine, PROBE_PAGE, { ...options, timeoutMs: options.timeoutMs ?? 20000 });
    if (got.text !== "ok" || got.failed) return { ok: false, why: `${engine} loaded the probe page but read back ${JSON.stringify(got.text)}` };
    return { ok: true, label: `${engine} (${versionOf(binary)})` };
  } catch (e) {
    return { ok: false, why: `${engine} could not run the probe page: ${/** @type {Error} */ (e).message}` };
  }
}

/** @param {string} binary */
function versionOf(binary) {
  const r = spawnSync(binary, ["--version"], { encoding: "utf8", timeout: 5000 });
  return r.status === 0 ? r.stdout.trim().split("\n")[0] : "version unknown";
}
