// What the three outside checkers share: the copy of a leg's sources, `wb run --json` and what it prints, the clock a
// Program keeps, and the search for a secret's value. Nothing here writes in the leg's folder.
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, relative } from "node:path";

/** @typedef {{ kind: string, pane?: string, part?: string, line?: string, port?: string, request?: string, of?: string, about?: string, value?: string }} Row */
/** @typedef {{ command: string, rows: Row[], status: string, error?: { code: string, message: string } }} Block */
/** @typedef {{ blocks: Block[], code: number, stdout: string, stderr: string, killed: boolean }} Run */
/** @typedef {{ text: string[], view: string }} Frame what one `print` showed: the `text` hooks' lines and the views */

/** The folders of a leg that are the trial's or the toolkit's, never the Program's. */
const NOT_SOURCES = new Set(["wb", "bin", ".wb-bin", "downloads", "drafts", "node_modules"]);

/** @type {string[]} */
const made = [];
// a check's copies, records and bundles are large and of no use after it; WB_CHECK_KEEP=1 leaves them to be read
process.on("exit", () => {
  if (!process.env.WB_CHECK_KEEP) for (const dir of made) rmSync(dir, { recursive: true, force: true });
});

/** A new temporary folder, removed when this process ends. @param {string} prefix */
export function scratch(prefix) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), `outside-${prefix}-`)));
  made.push(dir);
  return dir;
}

/**
 * Copies the leg's Bench, packages and book to a temporary folder. @param {string} leg @param {string} entry
 * @returns {{ dir: string, entry: string }}
 */
export function copySources(leg, entry) {
  const dir = scratch("copy");
  cpSync(leg, dir, {
    recursive: true,
    filter: (src) => {
      if (src === leg) return true;
      const rel = relative(leg, src);
      if (NOT_SOURCES.has(rel.split("/")[0])) return false;
      return statSync(src).isDirectory() || /\.(bench|json|md)$/.test(src);
    },
  });
  return { dir, entry: join(dir, relative(leg, entry)) };
}

/** Every `.bench` under `dir`. @param {string} dir @returns {string[]} */
function benchFiles(dir) {
  return readdirSync(dir, { recursive: true, encoding: "utf8" }).filter((f) => f.endsWith(".bench")).map((f) => join(dir, f));
}

/**
 * Writes each origin's stand-in over it in the copied sources. @param {string} dir @param {Record<string, string>} map
 * @returns {string[]} the origins no file holds
 */
export function rewriteOrigins(dir, map) {
  const missing = new Set(Object.keys(map));
  for (const file of benchFiles(dir)) {
    let text = readFileSync(file, "utf8");
    for (const [from, to] of Object.entries(map)) {
      if (!text.includes(from)) continue;
      missing.delete(from);
      text = text.replaceAll(from, to);
    }
    writeFileSync(file, text);
  }
  return [...missing];
}

/** All the Bench of a copy as one text, to read what no command says. @param {string} dir */
export const sourceText = (dir) => benchFiles(dir).map((f) => readFileSync(f, "utf8")).join("\n");

/** @param {string} stdout @returns {Block[]} */
function blocksOf(stdout) {
  /** @type {Block[]} */
  const blocks = [];
  for (const l of stdout.split("\n")) {
    if (!l.startsWith("{")) continue;
    try {
      const v = JSON.parse(l);
      if (typeof v.command === "string") blocks.push({ ...v, rows: v.rows ?? [] });
    } catch {
      // a line cut off when the run was stopped
    }
  }
  return blocks;
}

/** @param {string} stdout @param {Partial<Run>} [rest] @returns {Run} */
export function parseRun(stdout, rest = {}) {
  return { blocks: blocksOf(stdout), code: 0, stderr: "", killed: false, ...rest, stdout };
}

/** @typedef {{ frame: Frame } | { effect: ReturnType<typeof parseEffect>, port: string }} Event */

/** The requests pushed and the frames printed, in the order the run met them. @param {Run} run @returns {Event[]} */
export function timeline(run) {
  return run.blocks.flatMap((b) => {
    /** @type {Event[]} */
    const events = b.rows.filter((r) => r.kind === "effect").map((r) => ({ effect: parseEffect(r.request ?? ""), port: r.port ?? "" }));
    if (b.command === "print") events.push({ frame: frameOf(b) });
    return events;
  });
}

/** @param {Block} b @returns {Frame} */
function frameOf(b) {
  return {
    text: b.rows.filter((r) => r.kind === "text").map((r) => r.line ?? ""),
    view: b.rows.filter((r) => r.kind === "view").map((r) => r.line ?? "").join("\n"),
  };
}

/** @param {Run} run @returns {Frame[]} */
export function framesOf(run) {
  return run.blocks.filter((b) => b.command === "print").map(frameOf);
}

/** The requests pushed, in order. @param {Run} run @returns {{ port: string, request: string }[]} */
export function effectsOf(run) {
  return run.blocks.flatMap((b) => b.rows).filter((r) => r.kind === "effect").map((r) => ({ port: r.port ?? "", request: r.request ?? "" }));
}

/** The commands a trap or a diagnostics error failed, as words. @param {Run} run @returns {string[]} */
export function trapsOf(run) {
  return run.blocks
    .filter((b) => b.error !== undefined && (/^N\d/.test(b.error.code) || b.command === "diagnostics"))
    .map((b) => `${b.error?.code} at \`${b.command}\`: ${b.error?.message}`);
}

/**
 * What `names` lists: the program that is open, its Controls and what takes a gesture.
 * @param {Run} run
 * @returns {{ program: string, controls: { name: string, about: string }[], elements: { line: string, label: string }[] }}
 */
export function namesOf(run) {
  const rows = run.blocks.filter((b) => b.command === "names").at(-1)?.rows ?? [];
  const programs = rows.filter((r) => r.of === "program");
  const open = programs.find((r) => r.about === "open now") ?? programs[0];
  return {
    program: open?.line?.replace(/^open name=/, "") ?? "",
    controls: rows.filter((r) => r.of === "control").map((r) => ({ name: (r.line ?? "").replace(/^control name=/, ""), about: r.about ?? "" })),
    elements: rows.filter((r) => r.of === "element").map((r) => ({ line: r.line ?? "", label: /label "(.*)"/.exec(r.about ?? "")?.[1] ?? "" })),
  };
}

/** A Bench string literal's inside, as the text it stands for. @param {string} s */
export const unescapeBench = (s) => s.replace(/\\(.)/g, (_, c) => (c === "n" ? "\n" : c === "t" ? "\t" : c === "r" ? "\r" : c));

/** The words of a request row (Bench text) a check reads. @param {string} text */
export function parseEffect(text) {
  const kind = /^Invoke\(/.test(text) ? "invoke" : /^Ask\(/.test(text) ? "ask" : /^Fetch\(/.test(text) ? "fetch" : "other";
  const tool = /^Invoke\(to: Tool\(server: "((?:\\.|[^"\\])*)", name: "((?:\\.|[^"\\])*)"/.exec(text);
  const input = /input: "((?:\\.|[^"\\])*)"/.exec(text);
  return {
    kind,
    to: kind === "fetch" ? (/^Fetch\(to: (?:Endpoint\(origin: ")?([^\s,"]+)/.exec(text)?.[1] ?? "") : "",
    method: /method: \.(\w+)/.exec(text)?.[1] ?? "",
    path: /path: "((?:\\.|[^"\\])*)"/.exec(text)?.[1] ?? "",
    server: tool?.[1] ?? "",
    tool: tool?.[2] ?? "",
    input: input ? unescapeBench(input[1]) : "",
  };
}

/** The names of the surfaces that hold `value`. @param {string} value @param {Record<string, string>} surfaces */
export const findCanary = (value, surfaces) => Object.entries(surfaces).filter(([, t]) => t.includes(value)).map(([n]) => n);

/** Whether the search finds a value put there on purpose: a search that cannot find is no search. @param {string} value @param {Record<string, string>} surfaces */
export const plantedSearch = (value, surfaces) => value !== "" && findCanary(value, { ...surfaces, planted: `${surfaces.stdout ?? ""}${value}` }).includes("planted");

/** The period in seconds `wb bench play` says a clock has; 0 for one that steps on demand. @param {string} clock */
export function periodOf(clock) {
  const m = /^tick (\d+)(?:\/(\d+))?/.exec(clock);
  if (m) return Number(m[1]) / Number(m[2] ?? 1);
  return clock === "demand" ? 0 : 0.1;
}

/** How long to wait for a Program to ask and to hear: an answer is read at the next step of its clock, so two periods and a little, and no more than a `wait` takes. @param {number} period */
export const settleFor = (period) => Math.min(3600, Math.max(3, Math.ceil(2 * period) + 2));

/** The words a script holds between commands. @param {string[]} lines */
const script = (lines) => `${[...lines, "diagnostics"].join("\n")}\n`;

/**
 * `wb run <entry> --json <args>` with `lines` on stdin. `stop` is asked every 100 ms and kills the run when true.
 * @param {string} wb @param {string} entry @param {string[]} args @param {string[]} lines
 * @param {{ env?: Record<string, string>, stop?: () => boolean, timeoutMs?: number, cwd?: string }} [opts]
 * @returns {Promise<Run>}
 */
export function runWb(wb, entry, args, lines, opts = {}) {
  return new Promise((done) => {
    const child = spawn(wb, ["run", entry, "--json", ...args], { cwd: opts.cwd, env: { ...process.env, ...opts.env }, detached: true });
    let stdout = "";
    let stderr = "";
    let killed = false;
    const kill = () => {
      killed = true;
      try {
        process.kill(-(child.pid ?? 0), "SIGKILL"); // the run and the curl it started
      } catch {
        child.kill("SIGKILL");
      }
    };
    const timer = setTimeout(kill, opts.timeoutMs ?? 240000);
    const poll = opts.stop ? setInterval(() => opts.stop?.() && kill(), 100) : undefined;
    child.stdout.on("data", (d) => (stdout += d));
    child.stderr.on("data", (d) => (stderr += d));
    child.stdin.on("error", () => {});
    child.stdin.end(script(lines));
    child.on("error", (e) => (stderr += String(e)));
    child.on("close", (code) => {
      clearTimeout(timer);
      clearInterval(poll);
      done(parseRun(stdout, { code: code ?? -1, stderr, killed }));
    });
  });
}

/** Why a run says nothing a check can read, or `""`. @param {Run} run */
export function couldNotRun(run) {
  if (run.blocks.length > 0) return "";
  return `wb run exited ${run.code}: ${run.stderr.replace(/\s+/g, " ").slice(0, 300) || "no output"}`;
}

/** The clock of the Program `wb run` opens. @param {string} wb @param {string} entry @param {string} program @returns {number} */
export function clockPeriod(wb, entry, program) {
  const r = spawnSync(wb, ["bench", "play", entry, "--program", program, "--until", "0", "--json"], { encoding: "utf8", timeout: 60000 });
  try {
    return periodOf(JSON.parse(r.stdout).clock);
  } catch {
    return 1;
  }
}

/** The leg's approve.txt as script lines, or null when it left none. @param {string} leg @returns {string[] | null} */
export function approveLines(leg) {
  const p = join(leg, "approve.txt");
  if (!existsSync(p)) return null;
  return readFileSync(p, "utf8").split("\n").map((l) => l.trim()).filter((l) => l !== "" && !l.startsWith("#") && !l.startsWith("```"));
}

/** @param {string} path */
export const fileText = (path) => (existsSync(path) && statSync(path).isFile() ? readFileSync(path, "utf8") : "");

/** Every file under `dir` as one text. @param {string} dir */
export const folderText = (dir) => (existsSync(dir) ? readdirSync(dir, { recursive: true, encoding: "utf8" }).map((f) => `${basename(f)}\n${fileText(join(dir, f))}`).join("\n") : "");
