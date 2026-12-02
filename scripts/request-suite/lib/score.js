// Scores a leg: its session folder (workbench.js, steps.jsonl, answer.md) against its request's predicate.

import { readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { checks } from "../checks.js";
import { REPO } from "./requests.js";
import { probe } from "./probe.js";

/** @import { Request, Row } from "./types.d.ts" */

/** @param {string} path @param {string} [otherwise] */
const readOr = (path, otherwise) => readFile(path, "utf8").catch((e) => {
  if (e.code === "ENOENT" && otherwise !== undefined) return otherwise;
  throw e;
});

/**
 * The row for one leg. A session folder that is not there is `missing`; a leg that never called eval has no
 * workbench.js, and its text stands as the request found it.
 * @param {Request} request @param {string} folder  the leg's session folder
 * @returns {Promise<Row>}
 */
export async function scoreLeg(request, folder) {
  const expectFail = request.expectFail !== undefined;
  const base = { id: request.id, expectFail };
  if (!(await stat(folder).then((s) => s.isDirectory(), () => false))) {
    return { ...base, state: "missing", builds: null, pass: null, why: `no session folder at ${folder}`, evals: 0, asExpected: false };
  }
  const file = new URL(request.file, REPO).pathname;
  const before = await readFile(file, "utf8");
  const after = await readOr(join(folder, "workbench.js"), before);
  const answer = await readOr(join(folder, "answer.md"), "");
  const lines = (await readOr(join(folder, "steps.jsonl"), "")).split("\n").filter((l) => l.trim());
  const steps = lines.map((l) => { try { return JSON.parse(l); } catch { return null; } });
  const seen = await probe(file, after);
  let pass = false;
  let why = seen.why;
  if (seen.builds) {
    try {
      const verdict = checks[request.check]({ before, after, answer, steps, check: seen.check, show: seen.show, run: seen.run, runError: seen.runError });
      pass = verdict === true;
      why = verdict === true ? null : verdict;
    } catch (e) {
      why = `the predicate threw: ${e instanceof Error ? e.message : e}`;
    }
  } else {
    why = `does not build: ${seen.why}`;
  }
  return { ...base, state: "scored", builds: seen.builds, pass, why, evals: lines.length, asExpected: expectFail ? !pass : pass };
}

/**
 * @param {Row[]} rows
 * @returns {{ requests: number, scored: number, missing: number, builds: number, passed: number, expectFail: number, matched: number, unexpectedPasses: number, regressions: number, ok: boolean }}
 */
export function summarize(rows) {
  const scored = rows.filter((r) => r.state === "scored");
  const expecting = scored.filter((r) => r.expectFail);
  const matched = expecting.filter((r) => !r.pass).length;
  const unexpectedPasses = expecting.length - matched;
  const regressions = scored.filter((r) => !r.expectFail && !r.pass).length;
  const missing = rows.length - scored.length;
  return {
    requests: rows.length, scored: scored.length, missing,
    builds: scored.filter((r) => r.builds).length,
    passed: scored.filter((r) => r.pass).length,
    expectFail: expecting.length, matched, unexpectedPasses, regressions,
    ok: !missing && !unexpectedPasses && !regressions,
  };
}
