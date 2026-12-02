// The request suite's command: plans the legs a blind agent runs and scores what they left. No model calls.
//
// Usage: node scripts/request-suite/run.js plan | score <results folder> | list   (--help for the flags)

import { stat } from "node:fs/promises";
import { join } from "node:path";
import { defaultResults, legCommands, planLines } from "./lib/plan.js";
import { loadRequests, select } from "./lib/requests.js";
import { scoreLeg, summarize } from "./lib/score.js";
import { tableLines } from "./lib/table.js";

const PRIMER = `request-suite: a fixed list of realistic requests to the in-page agent, and a score for what blind legs leave.

  plan  [--only <id>] [--results <folder>] [--json]   the commands to run each request's blind leg
  score <results folder> [--only <id>] [--json]       the table: builds, predicate, eval calls, expectFail
  list  [--json]                                      each request's id, kind and workbench

Start with: node scripts/request-suite/run.js plan
Run from the repo root. Exit codes: 0 as expected, 1 a regression, a missing leg or an unexpected pass, 2 bad invocation, 4 a file could not be read.
Files: scripts/request-suite/README.md`;

const HELP = {
  plan: "plan [--only <id>] [--results <folder>] [--json]\n  Prints, for each request, the commands a blind leg runs. --results is where the session folders go (default: a folder under the temp directory).\n  example: node scripts/request-suite/run.js plan --only survey-two-rovers --results /tmp/suite-1",
  score: "score <results folder> [--only <id>] [--json]\n  Reads <results folder>/<id>/ for each request (workbench.js, steps.jsonl, answer.md) and prints one row each and a summary.\n  Exit 0 when every row is as expected, 1 when not.\n  example: node scripts/request-suite/run.js score /tmp/suite-1",
  list: "list [--json]\n  Prints each request's id, kind and workbench file.",
};

/** @param {string} why @returns {never} */
function usage(why) {
  console.error(`${why}\nrun: node scripts/request-suite/run.js --help`);
  process.exit(2);
}

/**
 * @param {string[]} args  after the verb
 * @param {string[]} valued  the flags that take a value
 * @returns {{ flags: Map<string, string | true>, rest: string[] }}
 */
function parse(args, valued) {
  /** @type {Map<string, string | true>} */
  const flags = new Map();
  /** @type {string[]} */
  const rest = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === "--json") flags.set(a, true);
    else if (valued.includes(a)) {
      const value = args[++i];
      if (value === undefined || value.startsWith("--")) usage(`${a} takes a value`);
      flags.set(a, value);
    } else if (a.startsWith("--")) usage(`${a} is not a flag of this verb`);
    else rest.push(a);
  }
  return { flags, rest };
}

const [verb, ...args] = process.argv.slice(2);
if (verb === undefined || verb === "--help" || verb === "-h" || verb === "help") {
  console.log(PRIMER);
  process.exit(0);
}
if (!Object.hasOwn(HELP, verb)) usage(`${verb} is not a verb: they are plan, score, list`);
if (args.includes("--help")) {
  console.log(HELP[/** @type {keyof typeof HELP} */ (verb)]);
  process.exit(0);
}

const { flags, rest } = parse(args, verb === "list" ? [] : verb === "plan" ? ["--only", "--results"] : ["--only"]);
const json = flags.has("--json");
if (verb === "score" ? rest.length !== 1 : rest.length) usage(verb === "score" ? "score takes one results folder" : `${verb} takes no arguments, only flags`);

/** @type {Awaited<ReturnType<typeof loadRequests>>} */
let all;
try {
  all = await loadRequests();
} catch (e) {
  console.error(`${e instanceof Error ? e.message : e}\nfix: edit scripts/request-suite/requests.json or checks.js`);
  process.exit(4);
}
let chosen = all;
try {
  chosen = select(all, /** @type {string | undefined} */ (flags.get("--only")));
} catch (e) {
  usage(e instanceof Error ? e.message : String(e));
}

if (verb === "list") {
  if (json) console.log(JSON.stringify(all.map(({ id, kind, file, request, expectFail }) => ({ id, kind, file, request, expectFail })), null, 1));
  else for (const r of all) console.log(`${r.id}  [${r.kind}]  ${r.file}${r.expectFail ? `  (expect fail: ${r.expectFail.code})` : ""}`);
} else if (verb === "plan") {
  const results = /** @type {string} */ (flags.get("--results") ?? defaultResults());
  if (json) console.log(JSON.stringify(chosen.map((r) => ({ id: r.id, file: r.file, request: r.request, expectFail: r.expectFail ?? null, ...legCommands(r, results) })), null, 1));
  else console.log(planLines(chosen, results).join("\n"));
} else {
  const results = rest[0];
  if (!(await stat(results).then((s) => s.isDirectory(), () => false))) {
    console.error(`${results} is not a folder\nfix: give the folder the legs' session folders are in, one per request id; run plan to see where they go`);
    process.exit(4);
  }
  const rows = [];
  for (const r of chosen) rows.push(await scoreLeg(r, join(results, r.id)));
  if (json) console.log(JSON.stringify({ rows, summary: summarize(rows) }, null, 1));
  else console.log(tableLines(rows).join("\n"));
  // a probe may leave a run's timer behind
  process.exitCode = summarize(rows).ok ? 0 : 1;
  process.stdout.write("", () => process.exit(process.exitCode));
}
