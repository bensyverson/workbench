// The regex package's differential test against V8: seeded patterns and inputs run through the
// kit's engine and through node's RegExp, comparing find (match, indices, captures), findAll and
// replace. V8 answers in UTF-16 units are converted to code points, the kit's unit.
//
// Usage:
//   node scripts/regex-diff/regex-diff.mjs [--seed <n>] [--count <n>] [--engine <tree|ir|lir>]
//
// WB_SEED sets the default seed (replays a failure). The npm test sample is regex-diff.test.mjs
// beside this file; the large run is prerelease/regex-diff.prerelease.js.

import { execFile } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

/** @typedef {{ pattern: string, flags: string, input: string }} Pattern */
/** @typedef {Pattern & { id: number }} Case */
/** @typedef {{ start: number, end: number, caps: (number[] | null)[] }} Match */

// ---- the seeded generator ----------------------------------------------------

/** @param {number} seed */
function mulberry32(seed) {
  let a = seed >>> 0;
  return function () {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ASCII, accents, the Kelvin sign, the long s, line terminators and two astral characters.
const INPUTS = ["a", "a", "a", "b", "b", "c", "x", "A", "S", "k", "0", "1", " ", ",", "é", "É", "K", "K", "ſ", "\n", "\u2028", "😀", "𝕑"];
const ATOMS = ["a", "a", "b", "b", "c", "x", "s", "k", "0", " ", "é", "É", "K", "K", "ſ", "\\n", ".", "😀"];
const CLASSES = ["[a-c]", "[^a-z]", "[\\d]", "[^\\d]", "[\\w]", "[^\\w]", "[\\W]", "[\\s]", "[^\\s]", "[a-y]", "[éÉK]", "[^,]", "[^k]", "[\\n,]", "[^]", "[]"];
const ESCAPES = ["\\d", "\\D", "\\w", "\\W", "\\s", "\\S"];
const ANCHORS = ["^", "$", "\\b", "\\B"];
const QUANTS = ["*", "+", "?", "{2}", "{1,2}", "{2,}", "{0,3}", "*?", "+?", "??", "{2}?", "{1,3}?", "{0,}?"];
const FLAGS = ["", "", "i", "i", "m", "s", "is", "ms", "ims"];

/** @param {number} seed @param {number} count @returns {Case[]} */
export function genCases(seed, count) {
  const r = mulberry32(seed);
  const ri = (/** @type {number} */ n) => Math.floor(r() * n);
  /** @param {string[]} xs */
  const pick = (xs) => xs[ri(xs.length)];

  /** @type {Case[]} */
  const cases = [];
  while (cases.length < count) {
    let groups = 4;
    let size = 16;
    /** @param {number} depth @returns {string} */
    const sequence = (depth) => {
      let s = "";
      for (let i = 1 + ri(3); i > 0 && size > 0; i -= 1) {
        size -= 1;
        const roll = ri(13);
        if (roll === 12) {
          // A repeat whose capture one iteration sets and the next may not.
          const [x, y] = [pick(ATOMS), pick(ATOMS)];
          s += (r() < 0.5 ? `(?:(${x})|${y})` : `(?:(${x})?${y})`) + pick(["*", "+", "{2}", "{2,}", "*?"]);
          continue;
        }
        if (roll === 0) {
          s += pick(ANCHORS);
          continue;
        }
        let piece;
        let repeated = 0.4;
        if (roll <= 3 && depth < 2) {
          const capture = groups > 0 && r() < 0.7;
          if (capture) groups -= 1;
          piece = (capture ? "(" : "(?:") + alternation(depth + 1) + ")";
          // A repeated group is where captures and empty iterations go wrong.
          repeated = 0.7;
        } else if (roll === 4) piece = pick(CLASSES);
        else if (roll === 5) piece = pick(ESCAPES);
        else piece = pick(ATOMS);
        s += r() < repeated ? piece + pick(QUANTS) : piece;
      }
      return s;
    };
    /** @param {number} depth @returns {string} */
    const alternation = (depth) => {
      const parts = [sequence(depth)];
      while (parts.length < 3 && r() < (depth > 0 ? 0.5 : 0.2)) parts.push(r() < 0.15 ? "" : sequence(depth));
      return parts.join("|");
    };
    const pattern = alternation(0);
    // Short inputs, two levels of groups and few atoms: V8 backtracks, and nested repeats cost
    // it exponential time.
    let input = "";
    for (let i = ri(13); i > 0; i -= 1) input += pick(INPUTS);
    cases.push({ id: cases.length + 1, pattern, flags: pick(FLAGS), input });
  }
  return cases;
}

// ---- the Bench file that runs the cases --------------------------------------

/** A Bench string literal: its escapes are `\\{ \\} \\" \\\\ \\n \\r \\t`; every other character is itself.
 * @param {string} s */
export function benchLiteral(s) {
  const escapes = { "\\": "\\\\", '"': '\\"', "{": "\\{", "}": "\\}", "\n": "\\n", "\r": "\\r", "\t": "\\t" };
  return '"' + s.replace(/[\\"{}\n\r\t]/g, (ch) => escapes[/** @type {keyof typeof escapes} */ (ch)]) + '"';
}

/** @param {Case[]} cases */
function benchFile(cases) {
  const rows = cases.map((c) => "[" + [c.pattern, c.flags, c.input].map(benchLiteral).join(", ") + "]").join(",\n");
  return `bench 1
use regex { compile, find, findAll, replace }

let CASES: [[String]] = [
${rows}
]

// One line per case: the id, then F and the message, or find's captures, findAll's spans and
// replace's text. Spans are code points; - marks an unset capture, N no match.
fn main() -> String {
  var out = ""
  for (i, c) in CASES.indexed() {
    var line = "{i + 1}\\t"
    match compile(c[0], c[1]) {
      .ok(prog) => {
        let m = find(c[2], prog)
        if m == none {
          line += "N"
        } else {
          var caps: [String] = []
          for cap in m.captures {
            if cap == none {
              caps.push("-")
            } else {
              caps.push("{cap.start}:{cap.end}")
            }
          }
          line += caps.join(" ")
        }
        var all: [String] = []
        for each in findAll(c[2], prog) { all.push("{each.start}:{each.end}") }
        var shown = ""
        for ch in replace(c[2], prog, "-").chars { shown += "{ch.code} " }
        line += "\\t" + all.join(" ") + "\\t" + shown
      }
      .failed(msg) => {
        line += "F\\t{msg}"
      }
    }
    out += line + "\\n"
  }
  return out
}
`;
}

// ---- the V8 side ---------------------------------------------------------------

/** A UTF-16 index into `s` as a code-point index. @param {string} s @param {number} at */
const toCp = (s, at) => [...s.slice(0, at)].length;

/** The leftmost match at UTF-16 index `from` or later: ECMAScript's own search loop, V8's sticky
 * matcher tried at each code point. V8's unsticky search is not the oracle: it starts an
 * end-anchored pattern too late after astral characters, and tests `\B` inside a surrogate pair.
 * @param {Pattern} c @param {number} from @returns {RegExpExecArray | null} */
function search(c, from) {
  const re = new RegExp(c.pattern, c.flags + "udy");
  for (let at = from; at <= c.input.length; at = after(c.input, at)) {
    re.lastIndex = at;
    const m = re.exec(c.input);
    if (m !== null) return m;
  }
  return null;
}

/** The index of the code point after the one at `at`. @param {string} s @param {number} at */
const after = (s, at) => at + ((s.codePointAt(at) ?? 0) > 0xffff ? 2 : 1);

/** @param {Pattern} c @param {RegExpExecArray} m @returns {Match} */
function fromV8(c, m) {
  const caps = [...(m.indices ?? [])].map((p) => (p === undefined ? null : [toCp(c.input, p[0]), toCp(c.input, p[1])]));
  return { start: toCp(c.input, m.index), end: toCp(c.input, m.index + m[0].length), caps };
}

/** @param {Pattern} c @returns {({ kind: "match" } & Match) | { kind: "none" | "throws" }} */
export function v8Answer(c) {
  try {
    const m = search(c, 0);
    return m === null ? { kind: "none" } : { kind: "match", ...fromV8(c, m) };
  } catch (e) {
    if (e instanceof SyntaxError) return { kind: "throws" };
    throw e;
  }
}

/** Every match in UTF-16 units, as `matchAll` finds them. @param {Pattern} c */
function all(c) {
  const found = [];
  let from = 0;
  while (from <= c.input.length) {
    const m = search(c, from);
    if (m === null) break;
    const end = m.index + m[0].length;
    found.push({ m, end });
    from = end > m.index ? end : after(c.input, end);
  }
  return found;
}

/** Every match's [start, end] and the text with each replaced by `-`. @param {Pattern} c */
export function v8All(c) {
  let replaced = "";
  let kept = 0;
  const spans = all(c).map(({ m, end }) => {
    replaced += c.input.slice(kept, m.index) + "-";
    kept = end;
    return [toCp(c.input, m.index), toCp(c.input, end)];
  });
  return { spans, replaced: replaced + c.input.slice(kept) };
}

/** What the kit's line must be. @param {Case} c */
function wantLine(c) {
  const first = v8Answer(c);
  if (first.kind === "throws") throw new Error("V8 refused " + JSON.stringify(c));
  const { spans, replaced } = v8All(c);
  const captures = first.kind !== "match" ? "N" : first.caps.map((p) => (p === null ? "-" : p[0] + ":" + p[1])).join(" ");
  const codes = [...replaced].map((ch) => ch.codePointAt(0) + " ").join("");
  return [captures, spans.map((m) => m[0] + ":" + m[1]).join(" "), codes].join("\t");
}

// ---- the comparison ---------------------------------------------------------------

const ROOT = fileURLToPath(new URL("../..", import.meta.url));
const run = promisify(execFile);

/** Builds `wb` once and gives its path; `WB_BIN` overrides. */
export async function findWb() {
  if (process.env.WB_BIN) return process.env.WB_BIN;
  await run("cargo", ["build", "-q", "-p", "wb-cli"], { cwd: ROOT });
  return join(process.env.CARGO_TARGET_DIR ?? join(ROOT, "target"), "debug", "wb");
}

/** Cases to a `wb` process: one Bench file much larger than this is slow to check. */
const BATCH = 250;

/** @param {{ seed: number, count: number, engine?: string }} options */
export async function runDiff({ seed, count, engine = "tree" }) {
  const wb = await findWb();
  const cases = genCases(seed, count);
  const dir = mkdtempSync(join(tmpdir(), "regex-diff-"));
  /** @type {{ case: Case, want: string, got: string }[]} */
  const divergences = [];
  let next = 0;
  const worker = async () => {
    while (next < cases.length) {
      const batch = cases.slice(next, next + BATCH).map((c, i) => ({ ...c, id: i + 1 }));
      const file = join(dir, `cases-${next}.bench`);
      next += BATCH;
      writeFileSync(file, benchFile(batch));
      const { stdout } = await run(wb, ["bench", "run", file, "main", "--engine", engine, "--steps", "4000000000", "--cells", "2000000000"], { maxBuffer: 64 * 1024 * 1024 });
      const lines = String(JSON.parse(stdout)).split("\n");
      for (const c of batch) {
        const want = wantLine(c);
        const line = lines[c.id - 1] ?? "";
        const got = line.slice(line.indexOf("\t") + 1);
        if (want !== got) divergences.push({ case: c, want, got });
      }
    }
  };
  try {
    await Promise.all(Array.from({ length: Math.max(1, availableParallelism() - 2) }, worker));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  return { checked: cases.length, divergences };
}

// ---- the command line ---------------------------------------------------------------

if (process.argv[1]?.endsWith("regex-diff.mjs")) {
  const argv = process.argv.slice(2);
  const arg = (/** @type {string} */ name, /** @type {string} */ fallback) => {
    const i = argv.indexOf("--" + name);
    return i >= 0 ? (argv[i + 1] ?? fallback) : fallback;
  };
  const seed = Number(arg("seed", process.env.WB_SEED ?? "20261214"));
  const engine = arg("engine", "tree");
  const { checked, divergences } = await runDiff({ seed, count: Number(arg("count", "200")), engine });
  console.log(`seed ${seed}, ${checked} cases, engine ${engine}: ${divergences.length} divergences`);
  for (const d of divergences.slice(0, 10)) console.log(JSON.stringify(d));
  process.exit(divergences.length === 0 ? 0 : 1);
}
