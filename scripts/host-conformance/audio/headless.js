// The headless side: the `audio` row `wb run` gives for a fixture, and the wasm the page boots.

import { execFile } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { promisify } from "node:util";
import { join } from "node:path";
import { VERSION } from "../../../web/abi.js";
import { ROOT } from "../page.js";
import { findWb } from "../text/bound.js";
import { coreImports } from "../../../web/compiled.js";
import { parseAudioRow } from "./analysis.js";

const run = promisify(execFile);

export { findWb };

/**
 * `wb run` on a fixture with its script, and the audio row it ends with.
 * @param {string} wb
 * @param {import("./fixtures.js").Fixture} fixture
 * @returns {Promise<import("./analysis.js").AudioReading>}
 */
export async function headlessRow(wb, fixture) {
  const args = ["run", join(ROOT, fixture.file), "--json", ...(fixture.package ? ["--package", join(ROOT, fixture.package)] : [])];
  const child = run(wb, args, { cwd: ROOT, maxBuffer: 64 << 20 });
  child.child.stdin?.end(fixture.script);
  const { stdout } = await child;
  return parseAudioRow(stdout);
}

/**
 * The frame version of a wasm core, or null when it has none (a build older than the page's modules).
 * @param {Uint8Array} bytes
 * @returns {number | null}
 */
function frameVersion(bytes) {
  /** @type {{ x: any }} */
  const box = { x: null };
  const instance = new WebAssembly.Instance(new WebAssembly.Module(/** @type {BufferSource} */ (bytes)), coreImports(() => box.x));
  box.x = instance.exports;
  const f = /** @type {any} */ (instance.exports).frame_version;
  return typeof f === "function" ? f() : null;
}

/** The root of the repository this worktree belongs to (where the shared `.git` is), or null in a main checkout. @returns {string | null} */
function mainRoot() {
  const git = join(ROOT, ".git");
  try {
    if (statSync(git).isDirectory()) return null;
    return /^gitdir: (.*)\/\.git\/worktrees\//m.exec(readFileSync(git, "utf8"))?.[1] ?? null;
  } catch {
    return null;
  }
}

/** The commands that build the wasm the page boots. */
export const BUILD = "cargo build -p wb-wasm --target wasm32-unknown-unknown --profile wasm-dev";

/**
 * The wasm core the page boots: `WB_WASM`, else the `wasm-dev` build (`npm test` needs it too) in this checkout or the main one.
 * Its frame version must be the one `abi.js` describes; a staler build is reported with the build command.
 * @returns {{ bytes: Buffer, path: string } | { missing: string }}
 */
export function findWasm() {
  const rel = "target/wasm32-unknown-unknown/wasm-dev/wb_wasm.wasm";
  const found = process.env.WB_WASM ? [process.env.WB_WASM] : [join(ROOT, rel), ...[mainRoot()].filter((r) => r !== null).map((r) => join(/** @type {string} */ (r), rel))];
  const path = found.find((p) => existsSync(p));
  if (!path) return { missing: `no wasm core (${found.join(", ")}): run ${BUILD}, or set WB_WASM` };
  const bytes = readFileSync(path);
  const had = frameVersion(bytes);
  if (had !== VERSION) return { missing: `${path} has frame version ${had}, abi.js expects ${VERSION}: rebuild it with ${BUILD}` };
  return { bytes, path };
}
