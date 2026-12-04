// Parity check: the JS Bench parser against the Rust/wasm one, on every corpus
// file and every source string kit/bench/test/*.test.js feeds the parser or lexer.
// Run: node spike/rust/bench-parse/parity.mjs   (prints test-runner noise first, then the summary)

import { register } from "node:module";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "../../..");
register("./capture-hooks.mjs", import.meta.url);
globalThis.__record = true;

const { loadFromDisk } = await import("./shim.js");
const wasm = await loadFromDisk();
const { parseBench: jsParse } = await import(join(root, "kit/bench/parser.js"));

// Running the kit's tests in this process records their inputs.
const testDir = join(root, "kit/bench/test");
for (const f of readdirSync(testDir).filter((n) => n.endsWith(".test.js"))) await import(join(testDir, f));

/** @param {string} dir @returns {string[]} */
function benchFiles(dir) {
  const out = [];
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) out.push(...benchFiles(p));
    else if (n.endsWith(".bench")) out.push(p);
  }
  return out;
}

/** Deep equality of two JSON values (own recursion: node's isDeepStrictEqual overflows the stack on deep trees). */
function same(a, b) {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object" || Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a);
  if (ka.length !== Object.keys(b).length) return false;
  for (const k of ka) if (!(k in b) || !same(a[k], b[k])) return false;
  return true;
}

/** First path where two JSON values differ. */
function firstDiff(a, b, path = "$") {
  if (same(a, b)) return null;
  if (a && b && typeof a === "object" && typeof b === "object" && Array.isArray(a) === Array.isArray(b)) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const d = firstDiff(a[k], b[k], `${path}.${k}`);
      if (d) return d;
    }
  }
  return `${path}: js=${JSON.stringify(a)?.slice(0, 120)} rust=${JSON.stringify(b)?.slice(0, 120)}`;
}

function compare(label, src, mismatches) {
  const js = JSON.parse(JSON.stringify(jsParse(src)));
  let rs;
  try { rs = wasm.parseBench(src); } catch (e) { mismatches.push(`${label}: wasm threw ${e}`); return false; }
  const d = firstDiff(js, rs);
  if (d) { mismatches.push(`${label}: ${d}`); return false; }
  return true;
}

process.on("exit", () => {
  globalThis.__record = false;
  const inputs = [...(globalThis.__inputs ?? [])];
  const legs = join(root, "scripts/bench-lang-trial/legs");
  const corpus = ["round3", "round4", "round5", "round6", "round7"].flatMap((r) => benchFiles(join(legs, r)));
  const extra = benchFiles(legs).filter((f) => !corpus.includes(f));
  const mismatches = [];
  const tally = (label, items, name, text) => {
    let ok = 0;
    for (const it of items) if (compare(name(it), text(it), mismatches)) ok++;
    console.log(`${label}: ${ok}/${items.length} match`);
  };
  console.log("");
  tally("PARITY corpus round3..round7 (.bench)", corpus, (f) => f.slice(root.length + 1), (f) => readFileSync(f, "utf8"));
  tally("PARITY corpus, every other leg dir (.bench)", extra, (f) => f.slice(root.length + 1), (f) => readFileSync(f, "utf8"));
  tally("PARITY test inputs (distinct strings given to parseBench/lex by kit/bench/test)", inputs, (s) => `test input ${JSON.stringify(s.slice(0, 60))}`, (s) => s);
  // Seeded mutation fuzz: delete, duplicate or insert junk in each source to exercise error recovery.
  let seed = 12345;
  const rnd = (n) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % n; };
  const pool = [...corpus, ...extra].map((f) => readFileSync(f, "utf8")).concat(inputs);
  const junk = ["{", "}", "(", ")", '"', "'", "\n", "//", "/*", "..", ">>", "é", "\u{1F600}", "{x:", "0x", "1e", "\\q", ";"];
  const mutants = [];
  for (let k = 0; k < 4000; k++) {
    let s = pool[rnd(pool.length)];
    for (let m = 1 + rnd(3); m > 0; m--) {
      const at = rnd(s.length + 1);
      const op = rnd(3);
      s = op === 0 ? s.slice(0, at) + s.slice(at + 1 + rnd(4)) : op === 1 ? s.slice(0, at) + junk[rnd(junk.length)] + s.slice(at) : s.slice(0, at) + s.slice(at, at + 1 + rnd(30)) + s.slice(at);
    }
    mutants.push(s);
  }
  tally("PARITY mutation fuzz (seed 12345)", mutants, (s) => `mutant ${JSON.stringify(s.slice(0, 50))}`, (s) => s);
  for (const m of mismatches.slice(0, 40)) console.log("MISMATCH " + m);
  if (mismatches.length > 40) console.log(`... ${mismatches.length - 40} more`);
});
