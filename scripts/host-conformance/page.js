// The page builder: joins web modules and a capability's script into one self-contained HTML text that runs from file://
// (module imports are refused there), the way `wb bundle` and scripts/gpu-parity/lib.js do. The page does its work at load and
// hands one string back through `done(text)`; README.md has the convention.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The repository root. */
export const ROOT = fileURLToPath(new URL("../../", import.meta.url));

/**
 * Text as plain script: single-line imports dropped, `export ` stripped. A form it cannot flatten throws rather than ships a
 * page that fails at load.
 * @param {string} text
 * @returns {string}
 */
export function plain(text) {
  const lines = text
    .split("\n")
    .filter((l) => !/^import .* from ".*";$/.test(l))
    .map((l) => l.replace(/^export (?!default\b|[{*])/, ""));
  const bad = lines.find((l) => /^import[\s{*"']/.test(l) || /^export[\s{*]/.test(l));
  if (bad !== undefined) throw new Error(`plain: cannot flatten \`${bad.slice(0, 60)}\` (only one-line \`import x from "y";\` and \`export <declaration>\`)`);
  return lines.join("\n");
}

/**
 * The text of a file under `web/`, as plain script.
 * @param {string} name e.g. `abi.js`
 * @returns {string}
 */
export function webModule(name) {
  return plain(readFileSync(join(ROOT, "web", name), "utf8"));
}

/** Script text safe inside a `<script>` element. @param {string} s */
const inline = (s) => s.replaceAll("</script", "<\\/script");

/**
 * The page: `<pre id=...>running</pre>`, the `done(text)` helper, the named web modules as plain script, then `script`, which runs
 * as an async function body (it may `await`). `done(text)` writes the text and marks the element finished; a throw, an
 * unhandled rejection or an uncaught error is logged to the console and marks it failed, so a broken page ends the run
 * at once instead of timing out.
 * @param {{ script: string, modules?: string[], id?: string }} spec
 * @returns {string}
 */
export function pageHtml({ script, modules = [], id = "result" }) {
  const helper = `
const __out = document.getElementById(${JSON.stringify(id)});
function __finish(text, state) {
  if (__out.hasAttribute("data-done")) return;
  __out.textContent = text;
  __out.setAttribute("data-done", state);
}
function done(text) { __finish(String(text), "ok"); }
function __fail(err) {
  // WebKit's stack lacks the message that Chromium's carries, so say it first.
  const said = err && err.message ? String(err.name) + ": " + err.message : String(err);
  const stack = err && err.stack ? String(err.stack) : "";
  const text = stack.includes(said) ? stack : said + (stack ? "\\n" + stack : "");
  console.error(text);
  __finish(text, "error");
}
window.addEventListener("error", (e) => __fail(e.error || e.message));
window.addEventListener("unhandledrejection", (e) => __fail(e.reason));`;
  const run = `
Promise.resolve().then(async () => {
${script}
}).catch(function (err) { __fail(err); });`;
  return `<!doctype html>
<meta charset="utf-8">
<pre id="${id}">running</pre>
<script>
${inline(helper)}
${modules.map((m) => inline(webModule(m))).join("\n")}
${inline(run)}
</script>
`;
}
