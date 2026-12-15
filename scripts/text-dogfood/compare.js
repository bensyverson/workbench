// One comparison per program: the same file and query through `wb run`, the bundled page in headless Brave and the C
// export, as one canonical dump each (counts, then each shown line with its matches bracketed). See README.md.
// Usage: node compare.js <leg> --leg-dir <folder> --wb <wb> --work <dir> <case> [<case> ...]
//   <case> is <file>::<query>; <leg> is a folder of legs/ holding config.js and main.c.
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { joinRows } from "./markup.js";
import { openWithFile, settled, type } from "./page.js";

const here = fileURLToPath(new URL(".", import.meta.url));
const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { "leg-dir": { type: "string" }, wb: { type: "string" }, work: { type: "string" } },
});
const [leg, ...cases] = positionals;
const legDir = resolve(values["leg-dir"] ?? "");
const wb = resolve(values.wb ?? "");
const work = resolve(values.work ?? "", leg);
/** @type {{ default: import("./types.js").LegConfig }} */
const { default: config } = await import(`./legs/${leg}/config.js`);

mkdirSync(work, { recursive: true });
const program = join(legDir, config.program);
const cDir = join(work, "c");
execFileSync(wb, ["export", "c", program, "--out", cDir], { stdio: "pipe" });
execFileSync("cp", [join(here, "legs", leg, "main.c"), cDir]);
// The export's own printed line, plus the warnings the leaf asks for.
const exe = join(work, "tool");
const sources = execFileSync("ls", [cDir], { encoding: "utf8" })
  .split("\n")
  .filter((f) => f.endsWith(".c"));
const built = spawnSync("cc", ["-std=c11", "-Wall", "-Wextra", "-O1", "-ffp-contract=off", "-o", exe, ...sources, "-lm"], {
  cwd: cDir,
  encoding: "utf8",
});
if (built.status !== 0) throw new Error(`cc failed:\n${built.stderr}`);
if (built.stderr.trim()) console.log(`cc warnings:\n${built.stderr.trim()}`);

/** @param {string} file @param {string} query */
function fromC(file, query) {
  const r = spawnSync(exe, [file, query], { encoding: "utf8", maxBuffer: 1 << 28 });
  return r.status === 0 ? r.stdout.trimEnd() : `exit ${r.status}: ${r.stdout.trim()}`;
}

/** @param {string} file @param {string} query */
function fromRun(file, query) {
  const script = config.script(file, query).join("\n") + "\n";
  const r = spawnSync(wb, ["run", program, "--json"], { input: script, encoding: "utf8", maxBuffer: 1 << 28 });
  const rows = r.stdout.split("\n").filter(Boolean).map((l) => JSON.parse(l));
  const failed = rows.find((row) => row.status === "error");
  if (failed) return `wb run: ${failed.command}: ${failed.error.code} ${failed.error.message}`;
  const print = rows.findLast((row) => row.command?.startsWith("print"));
  const lines = print.rows.map((/** @type {{ line: string }} */ row) => row.line);
  // A pane that prints the Program's text hook gives its lines; one that prints a view gives markup.
  return config.fromText ? lines.join("\n") : config.canonical(joinRows(lines));
}

/** @param {string} file @param {string} query */
async function fromPage(file, query) {
  const b = await openWithFile(join(legDir, config.page), file);
  try {
    await config.type(b, type, query);
    const html = await settled(b, () => b.ev(config.read));
    return config.canonical(html);
  } finally {
    b.close();
  }
}

let differ = 0;
for (const one of cases) {
  const at = one.indexOf("::");
  const file = resolve(one.slice(0, at));
  const query = one.slice(at + 2);
  const run = fromRun(file, query);
  const page = await fromPage(file, query);
  const c = fromC(file, query);
  const equal = run === page && run === c;
  if (!equal) differ++;
  console.log(`${equal ? "equal" : "DIFFER"}  ${one.slice(0, at).split("/").pop()} ${JSON.stringify(query)}  ${run.split("\n")[0]} (${run.split("\n").length - 1} lines)`);
  if (!equal) {
    for (const [name, got] of [["wb run", run], ["page", page], ["c", c]]) console.log(`--- ${name}\n${got.split("\n").slice(0, 8).join("\n")}`);
  }
}
console.log(`${cases.length - differ}/${cases.length} equal`);
process.exit(differ ? 1 : 0);
