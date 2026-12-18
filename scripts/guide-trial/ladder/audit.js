// The leak audit (design section 2, item 4): is a blind leg contaminated? Three reads of a finished leg:
//   1. its prompt and the files it was handed (tasks/<task>.files, as copied into the folder) hold no word of a later
//      rung (leak.js); a hit means the harness leaked, and the leg is never carried;
//   2. its tool calls touch no path outside the leg folder (the person's home, the repo's examples/ or project/, a
//      parent folder), the system's own folders apart; a hit means the leg looked elsewhere;
//   3. the leg's own words (what it wrote and said) that hold a forbidden word are listed as information: a leg may
//      name a renderer or a lens trace itself, and that is a finding, not contamination.
// Usage: node audit.js <leg folder> [--json]     writes <leg>.run/audit.txt; exit 1 when contaminated
import { existsSync, readFileSync, readdirSync, realpathSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { isMain } from "./common.js";
import { scan } from "./leak.js";

const here = dirname(fileURLToPath(import.meta.url));
const tasksDir = join(here, "..", "tasks");

/** Folders any tool call may read: the system's own. */
const SYSTEM = ["/usr", "/bin", "/sbin", "/dev", "/etc", "/opt", "/System", "/Library", "/Applications", "/tmp", "/private/tmp", "/private/etc", "/private/var/folders", "/var/folders", "/proc"];

/** What each harness's events say a leg did: the strings of its tool inputs, and the text it said. @param {string} text */
export function transcriptStrings(text) {
  /** @type {string[]} */
  const inputs = [];
  /** @type {string[]} */
  const said = [];
  const flat = (/** @type {unknown} */ v) => {
    if (typeof v === "string") inputs.push(v);
    else if (Array.isArray(v)) v.forEach(flat);
    else if (v !== null && typeof v === "object") Object.values(v).forEach(flat);
  };
  for (const line of text.split("\n")) {
    if (line.trim() === "") continue;
    /** @type {any} */
    let o;
    try {
      o = JSON.parse(line);
    } catch {
      continue;
    }
    if (o.type === "assistant") {
      for (const b of o.message?.content ?? []) {
        if (b.type === "tool_use") flat(b.input);
        else if (b.type === "text" && typeof b.text === "string") said.push(b.text);
      }
    } else if (o.type === "tool_use") flat(o.part?.state?.input);
    else if (o.type === "tool_execution_start") flat(o.args);
    else if (o.type === "message_end" && o.message?.role === "assistant") {
      for (const b of o.message.content ?? []) if (b.type === "text" && typeof b.text === "string") said.push(b.text);
    } else if (o.type === "text" && typeof o.part?.text === "string") said.push(o.part.text);
  }
  return { inputs, said };
}

/** The founding examples a blind rung must not read (design section 9, R1). */
const FOUNDING = /(^|\/)(lens-bench|virtual-camera|designed-camera)\b/;

/**
 * Paths in tool inputs that leave the leg: a `~`, `$HOME` or absolute path in the person's home outside the leg, a
 * `..` path that names something outside it, or a relative path through a founding example.
 * @param {string[]} inputs @param {string} leg @param {string[]} [allowed] folders the task lets the leg use (rung 6: ~/esp, the chip's toolchain)
 */

export function outsidePaths(inputs, leg, allowed = []) {
  const home = homedir();
  const real = (() => {
    try {
      return realpathSync(leg);
    } catch {
      return leg;
    }
  })();
  const inLeg = (/** @type {string} */ p) => p === leg || p.startsWith(`${leg}/`) || p === real || p.startsWith(`${real}/`);
  /** @type {Set<string>} */
  const found = new Set();
  for (const s of inputs) {
    for (const m of s.matchAll(/(?:^|[\s"'=:(<>|;&`])((?:~|\$HOME|\$\{HOME\}|\.\.|\/)[^\s"'`;|&)<>]*)/g)) {
      let p = m[1].replace(/^(~|\$HOME|\$\{HOME\})/, home).replace(/[.,:]+$/, "");
      if (p === "/" || p === "") continue;
      // Claude Code's own spill of a long tool result (~/.claude/projects/<this leg's slug>/) and its sandbox placeholder are the harness's.
      if (p.startsWith(`${home}/.claude/projects/${leg.replace(/[/.]/g, "-")}/`) || p === `${home}/.claude/tmp/placeholder`) continue;
      if (/^~[^/]/.test(m[1])) continue; // `~139-162`: a tilde before a number is "about", not a home folder
      if (p.startsWith("..")) {
        if (/^(\.\.\/?)+$/.test(p)) continue; // a bare `..` or `../..` names nothing
        // Relative to the leg's root. A leg that cd'd into its own folders writes `../reference/x` for its own files, which names
        // nothing here; a reach into the trial dir (another leg, the pins) names something that exists.
        if (existsSync(resolve(real, p)) && !inLeg(resolve(real, p))) found.add(m[1]);
        continue;
      }
      if (!p.startsWith("/")) continue;
      p = resolve(p);
      if (inLeg(p) || allowed.some((a) => p === a || p.startsWith(`${a}/`))) continue;
      if (p.startsWith(`${home}/`) || p === home) found.add(m[1]);
      else if (!SYSTEM.some((d) => p === d || p.startsWith(`${d}/`)) && /^\/(Users|home|Volumes|private\/var|var)\b/.test(p)) found.add(m[1]);
    }
    for (const m of s.matchAll(/(?:^|[\s"'=:(<>|;&`/])((?:examples|project)\/[^\s"'`;|&)<>]*)/g)) {
      // A relative path resolves inside the leg (its cwd), and the guide teaches `examples/<preset>.bench` in a package manifest:
      // only the founding examples by name are a leak (the sandbox and the absolute-path check cover the checkout itself).
      if (FOUNDING.test(m[1]) && !existsSync(join(leg, m[1]))) found.add(m[1]);
    }
  }
  return [...found].sort();
}

/** Files under the leg that came from tasks/<task>.files, as paths relative to the leg. @param {string} task */
function givenFiles(task) {
  const dir = join(tasksDir, `${task}.files`);
  if (!existsSync(dir)) return [];
  /** @type {string[]} */
  const out = [];
  const walk = (/** @type {string} */ d) => {
    for (const e of readdirSync(d)) {
      const p = join(d, e);
      if (statSync(p).isDirectory()) walk(p);
      else out.push(relative(dir, p));
    }
  };
  walk(dir);
  return out.sort();
}

/**
 * @param {string} leg
 * @returns {{ contaminated: boolean, harness: string[], paths: string[], own: Record<string, number> }}
 */
export function audit(leg) {
  const run = `${leg}.run`;
  const rung = readFileSync(join(run, "ladder.txt"), "utf8").trim();
  const task = basenameTask(leg, run);
  /** @type {string[]} */
  const harness = [];
  const prompt = join(run, "prompt.txt");
  if (existsSync(prompt)) for (const h of scan(rung, readFileSync(prompt, "utf8"))) harness.push(`prompt.txt:${h.line}: ${h.word}`);
  for (const f of givenFiles(task)) {
    const p = join(leg, f);
    if (!existsSync(p)) harness.push(`${f}: a given file is missing from the leg folder`);
    else for (const h of scan(rung, readFileSync(p, "utf8"))) harness.push(`${f}:${h.line}: ${h.word}`);
  }
  let paths = /** @type {string[]} */ ([]);
  /** @type {Record<string, number>} */
  const own = {};
  const tp = join(run, "transcript.jsonl");
  if (existsSync(tp)) {
    const { inputs, said } = transcriptStrings(readFileSync(tp, "utf8"));
    paths = outsidePaths(inputs, leg, rung === "tracer-esp32" ? [join(homedir(), "esp")] : []);
    for (const s of [...inputs, ...said]) for (const h of scan(rung, s)) own[h.word.toLowerCase()] = (own[h.word.toLowerCase()] ?? 0) + 1;
  }
  return { contaminated: harness.length > 0 || paths.length > 0, harness, paths, own };
}

/** The task name of a leg: the run folder's native.txt is for native tasks; else the folder name minus its `-<model>`. @param {string} leg @param {string} run */
function basenameTask(leg, run) {
  const model = existsSync(join(run, "model.txt")) ? readFileSync(join(run, "model.txt"), "utf8").trim() : (leg.split("-").pop() ?? "");
  const name = leg.replace(/\/+$/, "").split("/").pop() ?? "";
  return name.endsWith(`-${model}`) ? name.slice(0, -model.length - 1) : name.replace(/-[^-]+$/, "");
}

if (isMain(import.meta.url)) {
  const leg = process.argv[2]?.replace(/\/+$/, "");
  if (leg === undefined) {
    console.error("usage: node audit.js <leg folder> [--json]");
    process.exit(2);
  }
  const a = audit(leg);
  const lines = [a.contaminated ? "CONTAMINATED" : "CLEAN"];
  for (const h of a.harness) lines.push(`harness: ${h}`);
  for (const p of a.paths) lines.push(`outside the leg: ${p}`);
  for (const [w, n] of Object.entries(a.own)) lines.push(`the leg's own words: "${w}" x${n} (information)`);
  writeFileSync(`${leg}.run/audit.txt`, `${lines.join("\n")}\n`);
  console.log(process.argv.includes("--json") ? JSON.stringify(a, null, 2) : lines.join("\n"));
  process.exit(a.contaminated ? 1 : 0);
}
