// The headless side: Monospace.width for each string, asked of `wb preview` (a Bench file with one panel and one sample per
// string; each sample's text box is `fit`, so its printed width is the solver's width of that string). No constants are copied
// from crates/wb-panel: the numbers are whatever the `wb` on this machine says.

import { execFile } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { ROOT } from "../page.js";

const run = promisify(execFile);

/** The widest cell `wb preview --size` takes; a string must fit in it on one line. */
export const CELL = 4000;
/** Line height of the panel's text (`wb_panel::LINE`): a taller box means the text wrapped. */
const LINE = 15;

/**
 * The `wb` binary: `WB_BIN`, else this checkout's release build, else its debug build, else the main checkout's (a worktree
 * has no `target/` of its own). `null` where there is none.
 * @param {{ env?: Record<string, string | undefined>, root?: string, mainRoot?: () => string | null }} [where]
 * @returns {string | null}
 */
export function findWb({ env = process.env, root = ROOT, mainRoot = commonRoot } = {}) {
  if (env.WB_BIN) return existsSync(env.WB_BIN) ? env.WB_BIN : null;
  const roots = [root, mainRoot()].filter((r) => r !== null);
  for (const r of roots) for (const profile of ["release", "debug"]) if (existsSync(join(r, "target", profile, "wb"))) return join(r, "target", profile, "wb");
  return null;
}

/** The root of the repository this worktree belongs to (the folder holding the shared `.git`), or null. @returns {string | null} */
function commonRoot() {
  const git = join(ROOT, ".git");
  // A worktree's `.git` is a file naming `<main>/.git/worktrees/<name>`.
  try {
    if (statSync(git).isDirectory()) return null;
    const m = /^gitdir: (.*)\/\.git\/worktrees\//m.exec(readFileSync(git, "utf8"));
    return m ? m[1] : null;
  } catch {
    return null;
  }
}

/** Whether a string can be written as a Bench literal and read back as itself (no quote, backslash, brace or control). @param {string} s */
export function literalSafe(s) {
  return s.length > 0 && !/["\\{}]|\p{Cc}|^\s|\s$/u.test(s);
}

/**
 * The Bench file: a panel that shows `st.s` in one `fit` text box, and one sample (`s0`, `s1`, ...) for each string.
 * @param {readonly string[]} strings each safe for a literal
 * @returns {string}
 */
export function benchFile(strings) {
  const bad = strings.find((s) => !literalSafe(s));
  if (bad !== undefined) throw new Error(`benchFile: ${JSON.stringify(bad)} cannot be written as a Bench literal`);
  const samples = strings.map((s, i) => `  preview s${i}() -> (State, P) {\n    return (State(s: "${s}"), P())\n  }\n`).join("\n");
  return `bench 1

use view { Box, View, col, label }

pub builder P {
  title: String = "t",
}

record State {
  s: String = "",
}

union Problem {
  none(at: Site),
}

pub language P {
  fn check(p: P) -> [Problem] {
    return []
  }

  fn describe(e: Problem) -> Report {
    return match e {
      .none(at) => Report(message: "none", tip: "none", at: at)
    }
  }

  fn clock(p: P) -> Clock {
    return .demand
  }

  fn init(p: P) -> State {
    return State()
  }

  fn step(st: inout State, p: P) {
  }

  fn text(st: State, p: P) -> String {
    return st.s
  }
}

pub ui P {
  page = .pane(view: probe)

  /// Probe
  fn probe(st: State, p: P, v: View) -> Box {
    return col(.(gap: 0.0, pad: 0.0), [label(st.s, .())])
  }

${samples}}
`;
}

/**
 * The widths in `wb preview --json`'s answer, one per sample `s<i>` in order.
 * @param {string} json
 * @param {number} count how many samples were written
 * @returns {number[]}
 */
export function parseWidths(json, count) {
  const answer = JSON.parse(json);
  if (!answer.ok) throw new Error(`wb preview: not ok: ${json.slice(0, 300)}`);
  /** @type {number[]} */
  const widths = new Array(count).fill(NaN);
  for (const state of answer.states) {
    const i = /^s(\d+)$/.exec(state.name)?.[1];
    if (i === undefined) throw new Error(`wb preview: sample ${state.name} is not one of ours`);
    const line = /** @type {string[]} */ (state.lines).find((l) => /^\s+text \d+,\d+ \d+x\d+ /.test(l));
    const m = line && /text (\d+),(\d+) (\d+)x(\d+) /.exec(line);
    if (!m) throw new Error(`wb preview: sample ${state.name} has no text box in ${JSON.stringify(state.lines)}`);
    if (Number(m[4]) !== LINE) throw new Error(`wb preview: sample ${state.name} wrapped (box ${m[3]}x${m[4]}): shorten the string`);
    widths[Number(i)] = Number(m[3]);
  }
  const missing = widths.findIndex((w) => Number.isNaN(w));
  if (missing >= 0) throw new Error(`wb preview: no answer for sample s${missing}`);
  return widths;
}

/**
 * `Monospace.width` of each string, rounded up to whole px (the box width the solver gives a `fit` text), from `wb preview`.
 * @param {readonly string[]} strings
 * @param {{ wb?: string, timeoutMs?: number }} [options]
 * @returns {Promise<number[]>}
 */
export async function headlessWidths(strings, { wb = findWb() ?? "", timeoutMs = 300_000 } = {}) {
  if (!wb) throw new Error("no wb binary: build one (cargo build --release -p wb-cli) or set WB_BIN");
  const dir = mkdtempSync(join(tmpdir(), "text-conformance-"));
  try {
    const file = join(dir, "probe.bench");
    writeFileSync(file, benchFile(strings));
    const { stdout } = await run(wb, ["preview", file, "--size", `${CELL}x${CELL}`, "--json"], { maxBuffer: 1 << 28, timeout: timeoutMs });
    return parseWidths(stdout, strings.length);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
