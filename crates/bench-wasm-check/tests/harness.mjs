// Shared by the check cdylib's node tests: loads the wasm (failing, not skipping, when it is
// missing or older than the Rust sources), gives it the web layer's generic imports and relays
// requests. JavaScript only instantiates and relays; the comparing is Rust's.
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../../web/compiled.js";

export const root = fileURLToPath(new URL("../../../", import.meta.url));
const WASM = `${root}target/wasm32-unknown-unknown/wasm-dev/bench_wasm_check.wasm`;
const BUILD = "cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev && touch target/wasm32-unknown-unknown/wasm-dev/bench_wasm_check.wasm";

/**
 * The crates a crate is built from: itself and, transitively, every path dependency outside its
 * `[dev-dependencies]` (a dev-dependency links into tests, not into the wasm).
 * @param {string} base the repository root
 * @param {string} start the crate's folder name under `crates/`
 */
function buildClosure(base, start) {
  const seen = new Set();
  const todo = [start];
  while (todo.length) {
    const name = /** @type {string} */ (todo.pop());
    if (seen.has(name)) continue;
    seen.add(name);
    let section = "";
    for (const line of readFileSync(`${base}/crates/${name}/Cargo.toml`, "utf8").split("\n")) {
      const head = line.match(/^\s*\[([^\]]+)\]/);
      if (head) section = head[1];
      const dep = line.match(/path\s*=\s*"\.\.\/([^"/]+)"/);
      if (dep && /dependencies$/.test(section) && !/dev-dependencies$/.test(section)) todo.push(dep[1]);
    }
  }
  return [...seen];
}

/**
 * The newest mtime among what the wasm builds from: the sources and manifests of the crates in its
 * build closure (but not a crate's own `tests/` or `target/`: an integration test is not linked
 * into the wasm, while a `tests` folder inside `src/` is a module of it) and the workspace files
 * that change the build. A crate outside the closure never makes it stale, since cargo would not
 * rebuild it for that crate's edit.
 * @param {string} base the repository root
 * @param {string} crate the wasm's crate, under `crates/`
 */
export function newestSource(base = root, crate = "bench-wasm-check") {
  let newest = 0;
  const walk = (dir) => {
    const isCrateRoot = existsSync(`${dir}/Cargo.toml`);
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = `${dir}/${e.name}`;
      if (e.isDirectory()) {
        if ((e.name === "tests" && isCrateRoot) || e.name === "target" || e.name === "node_modules") continue;
        walk(p);
      } else if (e.name.endsWith(".rs") || e.name === "Cargo.toml") newest = Math.max(newest, statSync(p).mtimeMs);
    }
  };
  for (const c of buildClosure(base, crate)) walk(`${base}/crates/${c}`);
  for (const f of ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml"]) newest = Math.max(newest, statSync(`${base}/${f}`).mtimeMs);
  return newest;
}

export function load() {
  let built;
  try { built = statSync(WASM).mtimeMs; } catch { assert.fail(`${WASM} is missing: run ${BUILD}`); }
  assert.ok(built >= newestSource(), `${WASM} is older than the Rust sources: run ${BUILD}`);
  const counters = { instantiate: 0, release: 0, failNext: false, codes: [] };
  const box = { x: null };
  const imports = coreImports(() => box.x);
  const real = imports.env;
  imports.env = {
    instantiate(...a) {
      counters.instantiate++;
      if (counters.failNext) return -1;
      return real.instantiate(...a);
    },
    call: (...a) => real.call(...a),
    release(first, n) { counters.release++; counters.codes.push(first); return real.release(first, n); },
    beat: () => real.beat(),
  };
  const inst = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(WASM)), imports);
  box.x = inst.exports;
  return { x: inst.exports, counters };
}

export function ask(core, req) {
  const x = core.x;
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_case(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}
export const stats = (core) => {
  const n = core.x.check_stats();
  const [hits, misses, evicted, cached] = new TextDecoder().decode(new Uint8Array(core.x.memory.buffer, core.x.check_out(), n).slice()).split(" ").map(Number);
  return { hits, misses, evicted, cached };
};

