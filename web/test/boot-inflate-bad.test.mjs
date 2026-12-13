// A page whose gzipped core inflates but is not usable wasm says so in the page, not a blank screen,
// and does not restart workers in a loop: the worker's boot trap used to resolve the boot call as an
// ordinary answer, so startCore returned as if the core were up (leaf ykJ6F5). The shape is
// boot-gzip-bad.test.mjs's, whose core cannot even inflate and so never reaches a worker.
import { test } from "node:test";
import assert from "node:assert/strict";
import { gzipSync } from "node:zlib";
import { readWasm } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const COULD_NOT_START = "The page could not start:";

const wasm = readWasm();
/** The two damages of corrupt.js that inflate but are not wasm (the third, not-gzip, is refused before any worker). */
const DAMAGES = {
  "bad-magic": Buffer.concat([Buffer.from("notw"), Buffer.from(wasm.subarray(4))]),
  truncated: Buffer.from(wasm.subarray(0, wasm.length >> 1)),
};

/**
 * A fake Worker that does what the page's own worker source does to a core the engine refuses: it
 * instantiates the bytes it is given for real, and answers the boot call with a trap when they are not
 * wasm. Records every Worker the page constructs and every trap it posts.
 */
function installFakeWorker() {
  const made = [];
  const posted = [];
  globalThis.Worker = class {
    constructor() {
      made.push(this);
      this.dead = false;
      this.exports = null;
    }
    postMessage(m) {
      setTimeout(() => {
        if (this.dead || !this.onmessage) return;
        if (m.op === "boot") {
          WebAssembly.instantiate(m.bytes).then(
            (r) => { this.exports = r.instance.exports; this.onmessage({ data: { id: m.id, ready: true } }); },
            (err) => {
              const trap = String((err && err.message) || err);
              posted.push(trap);
              this.onmessage({ data: { id: m.id, trap, kind: err && err.name, panic: "" } });
            },
          );
        } else if (this.exports === null) {
          // the real worker's `core.run` with no core from a boot that trapped: a null dereference, posted as a trap
          posted.push("a call to a worker that never booted");
          this.onmessage({ data: { id: m.id, trap: "Cannot read properties of null (reading 'run')", kind: "TypeError", panic: "" } });
        }
      }, 0);
    }
    terminate() { this.dead = true; }
  };
  globalThis.URL.createObjectURL = () => "blob:fake";
  return { made, posted };
}

/** Boots the page over a damaged core; resolves with the root and what the fake workers saw. */
async function bootDamaged(damage, tag) {
  const root = new El("div");
  const wasmEl = new El("script");
  wasmEl.textContent = gzipSync(DAMAGES[damage]).toString("base64");
  wasmEl.setAttribute("data-encoding", "gzip");
  const docs = new El("script");
  docs.textContent = "[]";
  installDocument({ "wb-root": root, "wb-wasm": wasmEl, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  const seen = installFakeWorker();
  // a fresh import: the page module keeps its restart state, and each test gets its own page
  await import(`../boot.js?boot=${tag}`);
  return { root, seen };
}

for (const damage of Object.keys(DAMAGES)) {
  test(`a core damaged as ${damage} shows the page's error and does not restart workers`, async () => {
    const { root, seen } = await bootDamaged(damage, damage);
    const t = Date.now();
    while (Date.now() - t < 5000 && !String(root.textContent).startsWith(COULD_NOT_START)) await sleep(20);
    const text = String(root.textContent);
    assert.ok(
      text.startsWith(COULD_NOT_START),
      `the page said nothing: root is ${JSON.stringify(text)}; the workers trapped ${seen.posted.length} time(s) ` +
        `(first: ${JSON.stringify((seen.posted[0] || "").slice(0, 120))}); ${seen.made.length} Workers were constructed`,
    );
    assert.ok(text.length > COULD_NOT_START.length + 2, `the page gives no reason after "${COULD_NOT_START}": ${JSON.stringify(text)}`);
    assert.ok(seen.made.length <= 2, `the page restarted workers in a loop: ${seen.made.length} Workers were constructed`);
  });
}
