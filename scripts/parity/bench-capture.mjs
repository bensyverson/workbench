// Child process of the `bench-parse` parity job: runs kit/bench's tests in this process with
// bench-capture-hooks.mjs installed, then writes every distinct source string the tests gave
// `parseBench` or `lex` to the file named by the BENCH_CAPTURE_OUT environment variable.
// Run by scripts/parity/bench-parse.js, not by hand.

import { register } from "node:module";
import { readdirSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const out = process.env.BENCH_CAPTURE_OUT;
if (!out) throw new Error("BENCH_CAPTURE_OUT is not set");
const testDir = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "kit", "bench", "test");

register("./bench-capture-hooks.mjs", import.meta.url);
globalThis.__record = true;
for (const f of readdirSync(testDir).filter((n) => n.endsWith(".test.js")).sort()) await import(join(testDir, f));

// The tests run after this module finishes; the exit event fires when they are done.
process.on("exit", (code) => {
  globalThis.__record = false;
  writeFileSync(out, JSON.stringify({ code, inputs: [...(globalThis.__inputs ?? [])] }));
});
