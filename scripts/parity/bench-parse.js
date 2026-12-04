// The `bench-parse` parity job: kit/bench's parseBench over a corpus, the strings its own tests
// parse and a seeded mutation fuzz, written as goldens for crates/bench-syntax/tests.
// Imported by parity.js; `node scripts/parity/bench-parse.js dump <corpus PATH | string N | mutant N>`
// prints one JS dump, indented, to diff against the Rust one a failing test writes.

import { readdirSync, readFileSync, statSync, mkdtempSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parseBench } from "../../kit/bench/parser.js";
import { canonical, sha256 } from "../../kit/build/index.js";
import { random } from "../bench-port/checker/random.js";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..");
const LEGS = "scripts/bench-lang-trial/legs";
export const MUTANT_SEED = 12345;
export const MUTANT_COUNT = 4000;
/** Pieces the mutator inserts: brackets, quotes, comment openers, non-ASCII, half-written literals. */
const JUNK = ["{", "}", "(", ")", '"', "'", "\n", "//", "/*", "..", ">>", "é", "\u{1F600}", "{x:", "0x", "1e", "\\q", ";"];

const byBytes = (/** @type {string} */ a, /** @type {string} */ b) => Buffer.compare(Buffer.from(a), Buffer.from(b));

/** Every `.bench` file under the legs folder, as repo-relative paths in UTF-8 byte order. */
export function corpusPaths() {
  /** @type {string[]} */
  const out = [];
  const walk = (/** @type {string} */ rel) => {
    for (const n of readdirSync(join(root, rel))) {
      const p = `${rel}/${n}`;
      if (statSync(join(root, p)).isDirectory()) walk(p);
      else if (n.endsWith(".bench")) out.push(p);
    }
  };
  walk(LEGS);
  return out.sort(byBytes);
}

const dumpOf = (/** @type {string} */ src) => canonical(parseBench(src));

/**
 * Whether the JS result holds something a Rust `&str` and byte spans cannot say: a lone surrogate in
 * a string, a range that ends past the source, or an astral character reported as two lone halves
 * (Rust gives one diagnostic naming the character). All come from the JS lexer working on UTF-16 units.
 * @param {unknown} v @param {number} length
 * @returns {boolean}
 */
function jsQuirk(v, length) {
  if (typeof v === "string") return !v.isWellFormed();
  if (Array.isArray(v)) {
    if (v.length === 2 && typeof v[0] === "number" && typeof v[1] === "number" && v[1] > length) return true;
    return v.some((x) => jsQuirk(x, length));
  }
  if (v && typeof v === "object") {
    // JSON.stringify spells a lone surrogate as text, so the astral-character case shows only in the message.
    if (/^Unexpected character "\\ud[89a-f][0-9a-f]{2}"\.$/.test(/** @type {any} */ (v).message ?? "")) return true;
    return Object.values(v).some((x) => jsQuirk(x, length));
  }
  return false;
}

/** The dump's hash, or null when the result is one of the JS quirks above. */
function dumpHash(/** @type {string} */ src) {
  const r = parseBench(src);
  return jsQuirk(r, src.length) ? null : sha256(canonical(r));
}

/** The strings kit/bench's tests give parseBench and lex, found by running those tests with a hook. */
function testInputs() {
  const dir = mkdtempSync(join(tmpdir(), "bench-capture-"));
  const out = join(dir, "inputs.json");
  try {
    execFileSync(process.execPath, [join(here, "bench-capture.mjs")], {
      env: { ...process.env, BENCH_CAPTURE_OUT: out },
      stdio: "ignore",
    });
    /** @type {{ code: number, inputs: string[] }} */
    const r = JSON.parse(readFileSync(out, "utf8"));
    if (r.code !== 0) throw new Error(`kit/bench's tests exited ${r.code} under the capture hook`);
    return r.inputs;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** @returns {{ corpus: { path: string, source: string }[], strings: string[], skipped: number }} */
function inputs() {
  const corpus = corpusPaths().map((path) => ({ path, source: readFileSync(join(root, path), "utf8") }));
  const files = new Set(corpus.map((c) => c.source));
  const all = [...new Set(testInputs())].filter((s) => !files.has(s));
  const strings = all.filter((s) => s.isWellFormed() && !jsQuirk(parseBench(s), s.length)).sort(byBytes);
  return { corpus, strings, skipped: all.length - strings.length };
}

/** The mutants, as code-point arrays joined: the same operations on code points in Rust (tests/common/mutate.rs). */
function mutants(/** @type {string[]} */ pool) {
  const rng = random(MUTANT_SEED);
  const rnd = (/** @type {number} */ n) => rng.int(0, n - 1);
  const out = [];
  for (let k = 0; k < MUTANT_COUNT; k++) {
    let s = Array.from(pool[rnd(pool.length)]);
    for (let m = 1 + rnd(3); m > 0; m--) {
      const at = rnd(s.length + 1);
      const op = rnd(3);
      if (op === 0) s = [...s.slice(0, at), ...s.slice(at + 1 + rnd(4))];
      else if (op === 1) s = [...s.slice(0, at), ...Array.from(JUNK[rnd(JUNK.length)]), ...s.slice(at)];
      else s = [...s.slice(0, at), ...s.slice(at, at + 1 + rnd(30)), ...s.slice(at)];
    }
    out.push(s.join(""));
  }
  return out;
}

/** The three bench-parse goldens, keyed by path under the repo root. */
export function benchParseGoldens() {
  const { corpus, strings, skipped } = inputs();
  const ms = mutants([...corpus.map((c) => c.source), ...strings]);
  const hashes = ms.map(dumpHash);
  console.log(
    `bench-parse: ${corpus.length} corpus files, ${strings.length} test strings (${skipped} left out: lone surrogate or JS quirk), ` +
      `${hashes.filter((h) => h).length}/${MUTANT_COUNT} mutants comparable`,
  );
  const dir = "crates/bench-syntax/tests/golden";
  return {
    [`${dir}/corpus.json`]: corpus.map((c) => ({ path: c.path, source: sha256(c.source), dump: sha256(dumpOf(c.source)) })),
    [`${dir}/test-strings.json`]: strings.map((source) => ({ source, dump: dumpOf(source) })),
    [`${dir}/mutants.json`]: { seed: MUTANT_SEED, count: MUTANT_COUNT, hashes },
  };
}

/** `canonical` text laid out one value per line, as `JSON.stringify(v, null, 1)` would (NaN and friends included). */
export function pretty(/** @type {string} */ text) {
  let out = "";
  let depth = 0;
  let inString = false;
  const nl = () => "\n" + " ".repeat(depth);
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (inString) {
      out += c;
      if (c === "\\") out += text[++i];
      else if (c === '"') inString = false;
    } else if (c === '"') { inString = true; out += c; }
    else if (c === "{" || c === "[") {
      const close = c === "{" ? "}" : "]";
      if (text[i + 1] === close) { out += c + close; i++; } else { depth++; out += c + nl(); }
    } else if (c === "}" || c === "]") { depth--; out += nl() + c; }
    else if (c === ",") out += "," + nl();
    else if (c === ":") out += ": ";
    else out += c;
  }
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [cmd, kind, key] = process.argv.slice(2);
  if (cmd !== "dump" || !kind || key === undefined) {
    console.error("usage: node scripts/parity/bench-parse.js dump <corpus PATH | string N | mutant N>");
    process.exit(2);
  }
  const { corpus, strings } = inputs();
  const src =
    kind === "corpus" ? readFileSync(join(root, key), "utf8")
    : kind === "string" ? strings[Number(key)]
    : mutants([...corpus.map((c) => c.source), ...strings])[Number(key)];
  if (src === undefined) { console.error(`no such ${kind}: ${key}`); process.exit(2); }
  console.log(pretty(dumpOf(src)));
}
