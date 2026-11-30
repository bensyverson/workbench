// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// Builds one composition with kit/compose and with the workbench Grammar, for as long as both exist, and compares what
// they give. Lines aside: the two are written at different places. No test lives here.
import assert from "node:assert/strict";
import { compose, page as composePage, stack, tabs, split } from "../../compose/index.js";
import { defineUI } from "../../define/index.js";
import { register } from "../../define/registry.js";
import { workbench, page, composedOf } from "../index.js";

export { stack, tabs, split };

/** The two ways to write one composition: `edge` is compose's `.frame`, and `old` says compose, whose tree is calls. */
const WAYS = {
  compose: { old: true, start: (name) => compose(name), edge: (c, a, b, e) => c.frame(a, b, e), page: composePage },
  workbench: { start: (name) => workbench(name), edge: (c, a, b, e) => c.edge(a, b, e), page },
};

// lines, and `hits` on a stacked view leaf, which compose's record has not
const noLines = (v) => JSON.parse(JSON.stringify(v, (k, x) => (k === "line" || k === "hits" ? undefined : typeof x === "string" ? x.replace(/line \d+/g, "line <n>") : x)));

/**
 * One composition written both ways and built; asserts the composed records and the plans are the same, and gives them.
 * `parts()` makes the parts afresh and says what the host knows of them; `write(c, parts, way)` states the rest.
 * @param {string} name
 * @param {() => { parts: any[], versions?: Array<[any, string]>, uis?: any[], runtimes?: any[] } & Record<string, any>} make
 * @param {(c: any, made: any, way: any) => any} write
 */
export function both(name, make, write) {
  const results = {};
  for (const [way, w] of Object.entries(WAYS)) {
    const made = make();
    for (const [grammar, version] of made.versions ?? []) register(grammar.lower, { version });
    let c = w.start(name);
    for (const p of made.parts) c = c.part(p);
    c = write(c, made, w);
    if (way === "compose") {
      const options = { packages: [...(made.versions ?? []).map(([g, version]) => ({ name: g.dialect.name, version, dialect: g.dialect })), ...(made.uis ?? []).map((ui) => ({ name: String(ui.package), ui }))], runtimes: made.runtimes };
      // one entry per package, as a host's loaded packages are
      const byName = new Map();
      for (const p of options.packages) byName.set(p.name, { ...byName.get(p.name), ...p });
      options.packages = [...byName.values()];
      results[way] = { composed: c.build(options), plan: c.plan(options), warnings: c.check(options).map((d) => d.code).sort() };
    } else {
      const warnings = c.check().map((d) => d.code).sort();
      results[way] = { ...composedOf(c.build()), warnings };
    }
  }
  assert.deepEqual(noLines(results.workbench.composed), noLines(results.compose.composed));
  assert.deepEqual(noLines(results.workbench.plan), noLines(results.compose.plan));
  assert.deepEqual(results.workbench.warnings, results.compose.warnings);
  return results.workbench;
}

export { defineUI };
