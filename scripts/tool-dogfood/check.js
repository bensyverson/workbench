// A tool leg's check: node check.js <leg dir>
// It runs from a leg's kit snapshot (setup.js) and, like the built legs' check it takes its runner from, judges
// nothing itself: `wb check` loads the studio and each package of the leg's, `wb preview` prints each of their views'
// sample states, and its own lines are only for what no kit tool can know. It says nothing of how a tool is imported
// or declared: whether the pages say so is the question of the run. Every run is logged with the files as they were.

import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { walk, tool, codesOf } from "../workbench-language-dogfood/built/check.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const WB = join(HERE, "../wb/wb.js");

/** The leg's own package folders: those with a manifest that it was not given. @param {string} dir @param {string[]} given */
const ownPackages = (dir, given) => readdirSync(dir, { withFileTypes: true })
  .filter((e) => e.isDirectory() && !["docs", ...given].includes(e.name) && existsSync(join(dir, e.name, "wb-package.json")))
  .map((e) => e.name).sort();

/** The names of a package's views, as `wb show` lists them; none for one that does not load. @param {string} dir @param {string} folder */
function viewsOf(dir, folder) {
  const said = spawnSync(process.execPath, [WB, "show", folder, "--json"], { cwd: dir, encoding: "utf8", timeout: 90_000 });
  try {
    const { result } = JSON.parse(said.stdout.trim().split("\n").pop() ?? "");
    return /** @type {string[]} */ (result.packages[0].views).map((v) => v.split(" ")[0]);
  } catch { return []; }
}

/** @param {string[]} argv @returns {number} */
function main(argv) {
  if (argv.length !== 1) { console.log("usage: check.sh    (loads what is in your folder)\n\nExit 0: nothing found. 1: something found. 2: bad invocation."); return 2; }
  const dir = resolve(argv[0]);
  /** @type {{ given: string[], sections: string[] }} */
  const leg = JSON.parse(readFileSync(join(HERE, "leg.json"), "utf8"));
  let failed = false;
  /** @type {string[]} */
  const codes = [];
  /** @type {string[]} */
  const own = [];
  /** @param {string} code @param {string} message */
  const say = (code, message) => { failed = true; own.push(code); console.log(`${code} (check.sh): ${message}`); };

  for (const p of leg.given) {
    const given = join(HERE, "given", p);
    if (!existsSync(join(dir, p))) { say("G001", `the package folder ${p}/ is gone`); continue; }
    const was = walk(given);
    const is = walk(join(dir, p));
    const changed = [...new Set([...was, ...is])].filter((f) => !was.includes(f) || !is.includes(f) || readFileSync(join(given, f), "utf8") !== readFileSync(join(dir, p, f), "utf8"));
    if (changed.length) say("G001", `${p}/ is a given package and was changed (${changed.join(", ")}): put it back as it was`);
  }
  const mine = ownPackages(dir, leg.given);
  if (!mine.length) say("G002", "no folder of your own holds a wb-package.json");

  /** @param {string} shown @param {string[]} args */
  const judge = (shown, args) => {
    const said = tool(dir, shown, args);
    if (said.status !== 0) failed = true;
    codes.push(...codesOf(said.json()));
  };
  const file = join(dir, "workbench.js");
  if (existsSync(file)) {
    judge("wb check workbench.js", ["wb/wb.js", "check", "workbench.js"]);
    const text = readFileSync(file, "utf8");
    for (const p of mine) if (!new RegExp(`\\bfrom\\s*["']${p}["']`).test(text)) say("G003", `workbench.js does not import your package ${p}`);
  } else say("G002", "workbench.js is gone");
  for (const p of mine) {
    judge(`wb check ${p}`, ["wb/wb.js", "check", p]);
    for (const view of viewsOf(dir, p)) judge(`wb preview ${p} ${view}`, ["wb/wb.js", "preview", p, view]);
  }

  console.log("");
  const report = existsSync(join(dir, "REPORT.md")) ? readFileSync(join(dir, "REPORT.md"), "utf8") : null;
  if (report === null) say("G004", "there is no REPORT.md");
  else for (const s of leg.sections) if (!report.split("\n").some((l) => /^#+\s/.test(l) && l.toLowerCase().includes(s.toLowerCase()))) say("G004", `REPORT.md has no heading "${s}"`);
  console.log(`check.sh: ${failed ? "not passed (see above)" : "passed"}. No input was sent, and what your files are meant to do was not judged.`);

  const log = process.env.TOOL_TRIAL_LOG;
  if (log) appendFileSync(log, `${JSON.stringify({ time: new Date().toISOString(), failed, codes, own, files: handIn(dir, leg.given) })}\n`);
  return failed ? 1 : 0;
}

/** The leg's own files, by path: its report and what it wrote of code and manifests. @param {string} dir @param {string[]} given */
export function handIn(dir, given) {
  const mine = walk(dir).filter((f) => !["docs", ...given].includes(f.split("/")[0]) && (f.endsWith(".js") || f.endsWith("wb-package.json") || f === "REPORT.md"));
  return Object.fromEntries(mine.map((f) => [f, readFileSync(join(dir, f), "utf8")]));
}

// by its real path: a link on the way (macOS's /var) would else leave the check unrun, which reads as a pass
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  try { process.exitCode = main(process.argv.slice(2)); } catch (e) {
    console.error(`the check itself failed: ${e instanceof Error ? e.message : e}`);
    process.exitCode = 3;
  }
}
