// What a person reads of the kit (a message, a label, a help text) says the workbench language, never the form it
// replaced: no "glue" and no compose(). A string that is one identifier is an internal value, not a sentence.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parseModule, walkNodes } from "../parse/module.js";

const KIT = fileURLToPath(new URL("..", import.meta.url));
const RETIRED = /\bglues?\b|\bcompose\(|\bglue file\b/i;

/** @param {string} dir @returns {string[]} product files under `dir` ending `.js` or `.html` */
function product(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name);
    if (e.isDirectory()) return ["test", "prerelease", "fixtures", "vendor", "node_modules"].includes(e.name) ? [] : product(p);
    return p.endsWith(".js") || p.endsWith(".html") ? [p] : [];
  });
}

test("no string or label of the kit says glue or compose()", () => {
  /** @type {string[]} */
  const said = [];
  for (const file of product(KIT)) {
    const text = readFileSync(file, "utf8");
    const at = (/** @type {string} */ s, /** @type {number} */ line) => { if (!/^[\w-]+$/.test(s) && RETIRED.test(s)) said.push(`${relative(KIT, file)}:${line}: ${s}`); };
    if (file.endsWith(".html")) text.split("\n").forEach((l, i) => at(l.replace(/<[^>]*>/g, " "), i + 1));
    else walkNodes(parseModule(text), (n) => {
      const node = /** @type {any} */ (n);
      if (node.type === "Literal" && typeof node.value === "string") at(node.value, node.loc.start.line);
      if (node.type === "TemplateElement") at(node.value.raw, node.loc.start.line);
    });
  }
  assert.deepEqual(said, []);
});
