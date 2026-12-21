// The check a paper leg runs on its files: `wb bench check`, the draft's rules (rules.md) and the
// response file's shape (OUTSIDE.md, [host.responses]). Usage: node check.js <folder> <task>
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** @typedef {{code: string, message: string}} Finding */
/** @typedef {{name: string, inout: boolean, type: string}} Param */

const OUTCOMES = new Map([
  ["Fetch", "Fetched"],
  ["Ask", "Answered"],
  ["Invoke", "Invoked"],
  ["Wake", "Woke"],
]);
const REFUSALS = ["notOffered", "declined", "tooLarge", "limited"];
/** Fields a response row may hold, by its `request`. */
const ROW_FIELDS = new Map([
  ["fetch", ["to", "path", "method", "status", "headers", "body"]],
  ["ask", ["tier", "contains", "text"]],
  ["invoke", ["server", "tool", "result"]],
]);
const NEEDS = new Map([
  ["watcher", { requests: ["Fetch", "Wake"], persist: true, secret: true }],
  ["triage", { requests: ["Fetch", "Ask", "Invoke"], persist: true, secret: true }],
  ["currency", { requests: ["Fetch", "Wake"], persist: true, secret: true }],
]);

/** The source with comments and the insides of strings blanked, offsets kept. */
function mask(/** @type {string} */ source) {
  return source.replace(/\/\/[^\n]*|"(?:\\.|[^"\\\n])*"/g, (m) =>
    m.startsWith('"') ? `"${" ".repeat(m.length - 2)}"` : " ".repeat(m.length),
  );
}

/** The offset of the bracket that closes the one at `open`. */
function closing(/** @type {string} */ masked, /** @type {number} */ open) {
  let depth = 0;
  for (let i = open; i < masked.length; i++) {
    if ("([{".includes(masked.charAt(i))) depth++;
    else if (")]}".includes(masked.charAt(i)) && --depth === 0) return i;
  }
  return masked.length;
}

/** Whether `at` is inside a top-level `let`. */
function inTopLet(/** @type {string} */ masked, /** @type {number} */ at) {
  const before = masked.slice(0, at);
  if (before.split("{").length !== before.split("}").length) return false;
  const declared = before.match(/^(?:(?:pub|export) )?(let|fn|record|union|enum|builder)\b/gm);
  return declared?.at(-1)?.endsWith("let") ?? false;
}

/** @returns {Param[]} the parameters of every `fn step(` */
function stepParams(/** @type {string} */ masked) {
  /** @type {Param[]} */
  const params = [];
  for (const found of masked.matchAll(/\bfn\s+step\s*\(/g)) {
    const open = found.index + found[0].length - 1;
    const list = masked.slice(open + 1, closing(masked, open));
    for (const p of list.matchAll(/(\w+)\s*:\s*(inout\s+)?\[\s*(\w+)\s+(?:max|last)\b/g)) {
      params.push({ name: p[1] ?? "", inout: p[2] !== undefined, type: p[3] ?? "" });
    }
  }
  return params;
}

/** @returns {Finding[]} */
function destinations(/** @type {string} */ source, /** @type {string} */ masked) {
  /** @type {Finding[]} */
  const found = [];
  const add = (/** @type {string} */ code, /** @type {number} */ at, /** @type {string} */ message) =>
    found.push({ code, message: `line ${source.slice(0, at).split("\n").length}: ${message}` });
  for (const m of masked.matchAll(/(?<![\w.])(Endpoint|Model|Tool|secret)\s*\(|\.\((?=\s*(?:origin|tier|server)\s*:)/g)) {
    const open = m.index + m[0].indexOf("(");
    const call = masked.slice(open, closing(masked, open) + 1);
    if (!inTopLet(masked, m.index)) {
      add("R3", m.index, "a destination or a secret is made only in a top-level `let`");
      continue;
    }
    if (m[1] === "secret") continue;
    if (!/\blimit\s*:/.test(call)) add("R4", m.index, "this destination states no `limit:`");
    if ((m[1] === "Tool" || /^\(\s*server\s*:/.test(call)) && !/\beffect\s*:/.test(call)) {
      add("R4", m.index, "this tool states no `effect:`");
    }
  }
  for (const m of masked.matchAll(/\bSecret\s*\(/g)) add("R5", m.index, "write `secret(\"<name>\")`, never `Secret(…)`");
  for (const m of masked.matchAll(/\borigin\s*:\s*"/g)) {
    const from = m.index + m[0].length;
    const origin = source.slice(from, masked.indexOf('"', from));
    // A record's own field named `origin` is followed by a type, not a string, so it never gets here.
    if (!/^https:\/\/[^/?#\s{}]+$/.test(origin)) add("R3", m.index, `"${origin}" is not an origin: https, a host, no path`);
  }
  return found;
}

/** @returns {Finding[]} */
function pairing(/** @type {Param[]} */ params) {
  /** @type {Finding[]} */
  const found = [];
  const add = (/** @type {string} */ message) => found.push({ code: "R6", message });
  for (const [request, outcome] of OUTCOMES) {
    const sent = params.filter((p) => p.type === request);
    const got = params.filter((p) => p.type === outcome);
    if (sent.some((p) => !p.inout)) add(`a \`${request}\` is an output of \`step\` (\`inout\`), never an input`);
    if (got.some((p) => p.inout)) add(`an \`${outcome}\` is an input of \`step\`, never \`inout\``);
    if (sent.length > 1 || got.length > 1) add(`\`step\` has at most one output of \`${request}\` and one input of \`${outcome}\``);
    if (sent.length !== 0 && got.length === 0) add(`a Program that pushes \`${request}\` takes \`${outcome}\` as an input`);
    if (sent.length === 0 && got.length !== 0) add(`\`${outcome}\` comes in but no \`${request}\` goes out`);
  }
  return found;
}

/** @returns {Finding[]} the draft's rules that `wb` cannot see */
export function checkProgram(/** @type {string} */ source, /** @type {string | undefined} */ task) {
  const masked = mask(source);
  const params = stepParams(masked);
  const found = [...destinations(source, masked), ...pairing(params)];
  if (!/\bui\s+\w+\s*\{/.test(masked) || !/(->\s*Node\b|\bview\s+\w+\s*\()/.test(masked)) {
    found.push({ code: "R7", message: "the Program has no `ui` block with a view" });
  }
  const needs = task === undefined ? undefined : NEEDS.get(task);
  if (needs) {
    for (const request of needs.requests) {
      if (!params.some((p) => p.type === request)) found.push({ code: "T", message: `the task needs a \`${request}\` output` });
    }
    if (needs.persist && !/\bpersist\s+\w+\s*:/.test(masked)) found.push({ code: "T", message: "the task needs a `persist` field" });
    if (needs.secret && !/(?<![\w.])secret\s*\(/.test(masked)) found.push({ code: "T", message: "the task needs a secret, by name" });
  }
  return found;
}

/** The string values of `<label>: "…"` in the source. */
function labeled(/** @type {string} */ source, /** @type {string} */ label) {
  return [...source.matchAll(new RegExp(`\\b${label}\\s*:\\s*"([^"\\n]*)"`, "g"))].map((m) => m[1] ?? "");
}

/** @returns {Finding[]} */
export function checkResponses(/** @type {string} */ text, /** @type {string} */ source, /** @type {(file: string) => boolean} */ exists) {
  /** @type {Finding[]} */
  const found = [];
  const add = (/** @type {string} */ message) => found.push({ code: "R8", message: `responses.json: ${message}` });
  /** @type {unknown} */
  let rows;
  try {
    rows = JSON.parse(text);
  } catch (e) {
    add(`not JSON (${e instanceof Error ? e.message : String(e)})`);
    return found;
  }
  if (!Array.isArray(rows) || rows.length === 0) {
    add("a JSON array of rows");
    return found;
  }
  const origins = labeled(source, "origin");
  const servers = labeled(source, "server");
  let unhappy = false;
  for (const [i, value] of rows.entries()) {
    const at = `row ${i + 1}`;
    const row = /** @type {Record<string, unknown>} */ (typeof value === "object" && value !== null ? value : {});
    const kind = String(row["request"]);
    const fields = ROW_FIELDS.get(kind);
    if (!fields) {
      add(`${at}: "request" is "fetch", "ask" or "invoke"`);
      continue;
    }
    for (const key of Object.keys(row)) {
      if (!["request", "outcome", "why", ...fields].includes(key)) add(`${at}: no field "${key}" for a ${kind}`);
    }
    const outcome = row["outcome"];
    if (outcome === "done") {
      if (kind === "fetch" && typeof row["status"] !== "number") add(`${at}: a fetch that is done has a "status"`);
      if (kind === "ask" && typeof row["text"] !== "string") add(`${at}: an ask that is done has a "text"`);
      if (kind === "invoke" && typeof row["result"] !== "string") add(`${at}: an invoke that is done has a "result" file`);
    } else if (outcome === "refused") {
      unhappy = true;
      if (!REFUSALS.includes(String(row["why"]))) add(`${at}: "why" is one of ${REFUSALS.join(", ")}`);
    } else if (outcome === "failed") {
      unhappy = true;
      if (typeof row["why"] !== "string") add(`${at}: a failure says "why"`);
    } else {
      add(`${at}: "outcome" is "done", "refused" or "failed"`);
    }
    for (const key of ["body", "result"]) {
      const file = row[key];
      if (typeof file === "string" && !exists(file)) add(`${at}: no file ${file}`);
    }
    if (typeof row["to"] === "string" && !origins.includes(row["to"])) add(`${at}: no endpoint with the origin ${row["to"]}`);
    if (typeof row["server"] === "string" && !servers.includes(row["server"])) {
      add(`${at}: no tool of the server ${row["server"]}`);
    }
  }
  if (!unhappy) add("at least one row is a refusal or a failure");
  return found;
}

/** `wb bench check`'s findings, less the A072 the host lifts between outcome cases. */
export function keptFindings(/** @type {string} */ output) {
  /** @type {string[]} */
  const kept = [];
  let dropping = false;
  for (const line of output.split("\n")) {
    if (line.startsWith("  ")) {
      if (!dropping && kept.length !== 0) kept.push(line);
      continue;
    }
    dropping = /A072 The port name `(done|refused|failed)`/.test(line);
    if (!dropping && line !== "" && !/^ok( |$)/.test(line) && !/^\d+ findings? in /.test(line)) kept.push(line);
  }
  return kept;
}

function main(/** @type {string} */ folder, /** @type {string | undefined} */ task) {
  const read = (/** @type {string} */ name) => readFileSync(join(folder, name), "utf8");
  const problems = ["program.bench", "responses.json", "test.wbrun"]
    .filter((f) => !existsSync(join(folder, f)))
    .map((f) => `F no ${f} yet`);
  if (existsSync(join(folder, "program.bench"))) {
    const source = read("program.bench");
    const wb = spawnSync(process.env["WB"] ?? "wb", ["bench", "check", join(folder, "program.bench")], { encoding: "utf8" });
    if (wb.error) problems.push(`wb did not run: ${wb.error.message}`);
    else {
      const kept = keptFindings(`${wb.stdout}${wb.stderr}`);
      problems.push(...kept);
      if (kept.length === 0 && wb.status !== 0 && !wb.stdout.includes("A072") && !wb.stderr.includes("A072")) {
        problems.push(`wb bench check exited ${wb.status}`);
      }
    }
    problems.push(...checkProgram(source, task).map((f) => `${f.code} ${f.message}`));
    if (existsSync(join(folder, "responses.json"))) {
      const found = checkResponses(read("responses.json"), source, (f) => existsSync(join(folder, f)));
      problems.push(...found.map((f) => `${f.code} ${f.message}`));
    }
  }
  console.log(problems.length === 0 ? "all passed" : problems.join("\n"));
  process.exitCode = problems.length === 0 ? 0 : 1;
}

if (import.meta.main) {
  const [folder, task] = process.argv.slice(2);
  if (folder === undefined) {
    console.error("usage: node check.js <folder> [<task>]");
    process.exitCode = 2;
  } else {
    main(folder, task);
  }
}
