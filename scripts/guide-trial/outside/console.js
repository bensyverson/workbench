// A headless load of an outside page (check.sh) really calls `*.example.net` and `.org`, which cannot answer, and opens
// `triage`'s artifact from a file, where there is no model: neither is the leg's error. Usage: node console.js <task> < console-lines
import { isMain } from "../ladder/common.js";

/** The origins each task's request names. @type {Record<string, string[]>} */
const ORIGINS = { watcher: ["https://status.example.net", "https://hooks.example.org"], currency: ["https://rates.example.net"], triage: [] };

/** The two things a browser says of a request it could not make. */
const BROWSER = /^(?:error|warn\w*)\s+(?:Failed to load resource\b|(?:Fetch API|XMLHttpRequest) cannot load )/;

/** Whether the line is the kit's card for a `triage` page outside an artifact: it names a model and a tool and nothing else. @param {string} line */
function noClaude(line) {
  const lacking = [...line.matchAll(/(host\.[\w.]+) is not offered here/g)].map((m) => m[1]);
  return /^warn\w*\s.*\bWB009\b/.test(line) && lacking.length > 0 && lacking.every((c) => c === "host.model" || c === "host.tool");
}

/** Whether a console line is only about where the page was opened: a task's origin that cannot answer, or, for `triage`, no Claude. @param {string} task @param {string} line */
export function unreachable(task, line) {
  if (task === "triage") return noClaude(line);
  return BROWSER.test(line) && (ORIGINS[task] ?? []).some((o) => new RegExp(`${o.replace(/\./g, "\\.")}(?![\\w.-])`).test(line));
}

if (isMain(import.meta.url)) {
  const { readFileSync } = await import("node:fs");
  const task = process.argv[2];
  for (const line of readFileSync(0, "utf8").split("\n")) if (line !== "" && !unreachable(task, line)) console.log(line);
}
