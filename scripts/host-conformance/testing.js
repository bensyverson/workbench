// The skip convention: one node:test per engine, skipped with a stated reason where the engine is missing, never failed.
// A test file uses top-level await:
//
//   await forEachEngine("measures the ruler", async (t, engine) => {
//     const got = await engine.run({ html: pageHtml({ script: "done(1 + 1);" }) });
//     assert.equal(got.text, "2");
//   });

import { test } from "node:test";
import { ENGINES, probeEngine, runPage } from "./engines.js";

/** @typedef {import("./types.js").Engine} Engine */
/** @typedef {import("./types.js").EngineName} EngineName */
/** @typedef {import("./types.js").RunOptions} RunOptions */
/** @typedef {import("./types.js").Probe} Probe */

/** The probes of this process, so a file with many tests starts each browser once to ask. @type {Map<string, Promise<Probe>>} */
const probed = new Map();
/** Skip messages already printed, so each shows once. @type {Set<string>} */
const logged = new Set();

/** @param {EngineName} engine @param {RunOptions} options @returns {Promise<Probe>} */
function probeOnce(engine, options) {
  const key = `${engine} ${JSON.stringify(options)}`;
  let p = probed.get(key);
  if (!p) probed.set(key, (p = probeEngine(engine, options)));
  return p;
}

/** @param {EngineName} engine @param {Probe} p @returns {string | false} the skip message, or false to run */
export function skipFor(engine, p) {
  return p.ok ? false : `host conformance on ${engine} skipped: ${p.why}`;
}

/**
 * Registers `fn` once per engine named in `options.engines` (default: both). `options.run` is baked into `engine.run` (the
 * binary, the launch flags, a size) and used for the probe too; a per-call option still overrides it.
 * @param {string} name
 * @param {(t: import("node:test").TestContext, engine: Engine) => Promise<void>} fn
 * @param {{ engines?: readonly EngineName[], run?: RunOptions, probe?: (engine: EngineName, options: RunOptions) => Promise<Probe> }} [options]
 * @returns {Promise<void>}
 */
export async function forEachEngine(name, fn, options = {}) {
  const probe = options.probe ?? probeOnce;
  for (const engineName of options.engines ?? ENGINES) {
    const p = await probe(engineName, options.run ?? {});
    const skip = skipFor(engineName, p);
    if (skip && !logged.has(skip)) console.log(skip);
    if (skip) logged.add(skip);
    /** @type {Engine} */
    const engine = {
      name: engineName,
      label: p.ok ? p.label : engineName,
      run: (page, o = {}) => runPage(engineName, page, { ...options.run, ...o }),
    };
    test(`${name} [${engineName}]`, { skip }, (t) => fn(t, engine));
  }
}
