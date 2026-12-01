// The built legs' check: node check.js <leg dir>
// It runs from a leg's kit snapshot (setup.js). It judges nothing of the language itself: the kit's own tools build
// and play what the leg wrote, and their output is printed as they give it. Its own lines are only for what no kit
// tool can know: a file the task lists and the folder lacks, a changed given package, a report heading. Every run is
// logged with the files as they were.

import { spawnSync } from "node:child_process";
import { appendFileSync, existsSync, readdirSync, readFileSync, realpathSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const SCRIPTS = join(HERE, "../..");

/** @typedef {import("./tasks.js").Task} Task */

/** @param {string} dir @returns {string[]} every file under dir, relative, dotfiles left out */
export function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.name.startsWith(".") ? [] : e.isDirectory() ? walk(join(dir, e.name)).map((f) => join(e.name, f)) : [e.name])).sort();
}

/** The leg's own files, by path: its report and what it wrote of code and manifests. @param {string} dir @param {Task} task */
function handIn(dir, task) {
  const mine = walk(dir).filter((f) => !["docs", ...task.given].includes(f.split("/")[0]) && (f.endsWith(".js") || f.endsWith("wb-package.json") || f === "REPORT.md"));
  return Object.fromEntries(mine.map((f) => [f, readFileSync(join(dir, f), "utf8")]));
}

/**
 * Runs one of the kit's tools in the leg's folder and prints what it said, as it said it.
 * @param {string} dir @param {string} shown  the command as the leg would write it
 * @param {string[]} argv  the tool, under scripts/, and its arguments
 */
export function tool(dir, shown, argv) {
  const [script, ...rest] = argv;
  const run = (/** @type {string[]} */ more) => spawnSync(process.execPath, [join(SCRIPTS, script), ...rest, ...more], { cwd: dir, encoding: "utf8", timeout: 90_000 });
  const said = run([]);
  console.log(`\n== ${shown}`);
  process.stdout.write(said.stdout || said.stderr || `(no output; ${said.signal ?? `exit ${said.status}`})\n`);
  return { status: said.status ?? 3, json: () => run(["--json"]).stdout };
}

/** The codes in a tool's --json line, for the log. @param {string} out @returns {string[]} */
export function codesOf(out) {
  try {
    const r = JSON.parse(out.trim().split("\n").pop() ?? "");
    const listed = (r.result?.diagnostics ?? r.diagnostics ?? []).map((/** @type {{ code: string }} */ d) => d.code);
    return listed.length || !r.error ? listed : [r.error.code];
  } catch { return ["unreadable"]; }
}

/** @param {string[]} argv @returns {number} */
function main(argv) {
  if (argv.length !== 1) { console.log("usage: check.sh    (builds and plays what is in your folder)\n\nExit 0: nothing found. 1: something found. 2: bad invocation."); return 2; }
  const dir = resolve(argv[0]);
  /** @type {Task} */
  const task = JSON.parse(readFileSync(join(HERE, "leg.json"), "utf8"));
  let failed = false;
  /** @type {string[]} */
  const codes = [];
  /** @type {string[]} */
  const own = [];
  /** @param {string} code @param {string} message */
  const say = (code, message) => { failed = true; own.push(code); console.log(`${code} (check.sh): ${message}`); };

  for (const p of task.given) {
    const given = join(HERE, "given", p);
    if (!existsSync(join(dir, p))) { say("G001", `the package folder ${p}/ is gone`); continue; }
    const was = walk(given);
    const is = walk(join(dir, p));
    const changed = [...new Set([...was, ...is])].filter((f) => !was.includes(f) || !is.includes(f) || readFileSync(join(given, f), "utf8") !== readFileSync(join(dir, p, f), "utf8"));
    if (changed.length) say("G001", `${p}/ is a given package and was changed (${changed.join(", ")}): put it back as it was`);
  }
  for (const file of task.files) if (!existsSync(join(dir, file))) say("G002", `${file} is not in your folder`);

  /** @param {string} shown @param {string[]} args */
  const judge = (shown, args) => {
    const said = tool(dir, shown, args);
    if (said.status !== 0) failed = true;
    codes.push(...codesOf(said.json()));
    return said.status;
  };
  if (task.kind === "composing") {
    const [file] = task.files;
    if (existsSync(join(dir, file)) && judge(`wb check ${file}`, ["wb/wb.js", "check", file]) === 0) tool(dir, `wb run ${file}`, ["wb/wb.js", "run", file]);
  } else {
    const folder = task.files[0].split("/")[0];
    if (existsSync(join(dir, folder))) {
      judge(`package check ${folder}`, ["pkg-trial/check.js", folder]);
      judge(`wb check ${folder}`, ["wb/wb.js", "check", folder]);
      const manifest = join(dir, folder, "wb-package.json");
      const example = task.files[task.files.length - 1].slice(folder.length + 1);
      let examples;
      try { examples = JSON.parse(readFileSync(manifest, "utf8")).examples; } catch { examples = null; }
      if (examples !== null && !(Array.isArray(examples) && examples.includes(example))) say("G003", `${folder}/wb-package.json does not list ${example} under "examples", so it was not played`);
    }
  }

  console.log("");
  const report = existsSync(join(dir, "REPORT.md")) ? readFileSync(join(dir, "REPORT.md"), "utf8") : null;
  if (report === null) say("G004", "there is no REPORT.md");
  else for (const s of task.sections) if (!report.split("\n").some((l) => /^#+\s/.test(l) && l.toLowerCase().includes(s.toLowerCase()))) say("G004", `REPORT.md has no heading "${s}"`);
  console.log(`check.sh: ${failed ? "not passed (see above)" : "passed"}. No input was sent, and what your files are meant to do was not judged.`);

  const log = process.env.WBBUILT_TRIAL_LOG;
  if (log) appendFileSync(log, `${JSON.stringify({ time: new Date().toISOString(), failed, codes, own, files: handIn(dir, task) })}\n`);
  return failed ? 1 : 0;
}

// by its real path: a link on the way (macOS's /var) would else leave the check unrun, which reads as a pass
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  try { process.exitCode = main(process.argv.slice(2)); } catch (e) {
    console.error(`the check itself failed: ${e instanceof Error ? e.message : e}`);
    process.exitCode = 3;
  }
}
