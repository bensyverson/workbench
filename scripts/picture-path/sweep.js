#!/usr/bin/env node
// What is left of the kit's older picture path (a Dialect's Draw output, the glue's layers, the host's canvas stage):
// the files that retire whole and still exist, and every other file that still names the path. README.md has the
// usage; the lists below are the deletion plan's (project/2026-11-29-view-is-the-web-deletion-plan.md) as data.

import { readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { WHOLE } from "./lists.js";

const ROOT = process.cwd();

/** What names the path, by group. Tuned on the tree at aac1c0c; README.md lists the known false positives. */
const REFS = {
  draw: /Draw<|[Dd]raw lists?\b|Draw (output|input|port|seam|stage|point|builder|wire)s?\b|kind:? ?(===)? ?"draw"|"draw" in|\bdraw: "|\/draw\/|draw-lower|draw-ports|draw-dialects|\b(drawCanvas|runDraw|drawMax|declareDraw|checkDraw|pageView|drawAfter|drawReader|convertDraw|imagesOf|lowerDraws|withDrawMaxes|shownDraw|drawTypes|carryList|hitTest|hitsAt|drawHelpers|drawOutput|drawInput|declarePaint|checkPaint|looksDraw|drawStage|PEN_OBJECT|PEN_EFFECT)\b|\.draws\b|\bdraws[:,]|\{ draws\b|\b(o|c|st|s|stage)\.draw\b/,
  layers: /\blayer\(|\b(makeLayer|layerOf|registerLayers|planLayers|layerHandleProblem|isLayerEntry|makeLayers|layerList|producersUnder|LayerInput)\b|\.layer\b|\/layers?\.js/,
  profile: /\b(GAMEBOY|PROFILES|kindProblems|shadeOf)\b|\bS40[1-4]\b|\bJ0[0-4]\d\b|renderer profile|[a-z]\.profile\b|[{,] profile\b|"profile"|\bprofile\?:|id="profile"/,
  "canvas stage": /stage-wiring|stage-scale|viewport\.js|\b(createNavigator|toStage|fromStage|setView|stageBacking|fakeContext|textStage|wireStage)\b|\bcontext: |id="stage"|\$\("stage"\)|\bH00[123]\b|\bH010\b/,
  pointer: /\b(pointerSeam|pointerRecord|pointerOf|checkedPointer|hitsOf|edgeInto|PHASES)\b|kind: "pointer"|"pointer"|\.pointer\(|\b(inputs|cp|p|e|w|c|st|stage)\.pointer\b/,
  "UI stage": /\bstage: *[{"(]|\bstage\?\.|[a-z]\.stage\b|\bU014\b|\bdrawStage\b/,
  "tile layout": /\bplace: *\{ *(split|tabWith)|\b(splitRight|splitLeft|splitAbove|splitBelow|tabWith)\b|kind: "(row|col|view)"|\blayoutOf\b/,
};

/** Point-in-time records, and the trial harnesses the plan froze (each README.md top block): never rewritten, so never counted. */
const RECORD = /^(project\/|scripts\/[^/]+\/(runs|massaged)\/|scripts\/picture-path\/|scripts\/(draw-trial|m4-trial|ui-trial|controls-dogfood)\/|scripts\/lens-trial\/fixtures\/leg\/|scripts\/m0-probe[^/]*\/|node_modules\/|kit\/vendor\/|\.git\/|\.jobs\/|local\/)/;
/** Folders that use the same words for their own things (DMG's draw slot, a random draw, the IR's place, the CPU tier's profile): read 2026-11-29. */
const UNRELATED = /^(kit\/dialects\/(dmg|data)\/|kit\/(lower|emit|interp|ir|parse|debugger)\/|scripts\/(dmg-[^/]+|um-survey|particles|define-trial|api-pilot|h3-[^/]+)\/)/;
const TEXT = /\.(js|ts|md|html|css|json)$/;

/** @param {string} dir @returns {string[]} */
function walk(dir) {
  if (!existsSync(dir)) return [];
  if (statSync(dir).isFile()) return [dir];
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));
}
/** @param {string} file */
const lines = (file) => { const t = readFileSync(file, "utf8"); return t === "" ? 0 : t.split("\n").length - (t.endsWith("\n") ? 1 : 0); };
const isTest = (/** @type {string} */ f) => /(^|\/)test\//.test(f);

const args = process.argv.slice(2);
const known = ["--refs", "--check", "--help"];
const bad = args.find((a) => !known.includes(a));
if (bad || args.includes("--help")) {
  console.log("usage: node scripts/picture-path/sweep.js [--refs] [--check]\n  (no flag)  the files that retire whole and still exist, by group, with line counts; then the reference totals\n  --refs     also every other file that names the path, with its hits per group\n  --check    exit 1 when anything is left (a whole file, or a reference outside the records)");
  process.exit(bad ? 2 : 0);
}

let left = 0;
const whole = new Set();
console.log("Retire whole (files, lines): code / tests");
for (const [group, g] of Object.entries(WHOLE)) {
  const code = g.code.flatMap(walk).map((f) => relative(ROOT, f)).filter((f) => !isTest(f) && TEXT.test(f) && !f.endsWith(".md"));
  const tests = g.tests.flatMap(walk).map((f) => relative(ROOT, f)).filter((f) => f.endsWith(".js"));
  for (const f of [...code, ...tests, ...g.code.flatMap(walk).map((f) => relative(ROOT, f))]) whole.add(f);
  const sum = (/** @type {string[]} */ fs) => fs.reduce((n, f) => n + lines(f), 0);
  left += code.length + tests.length;
  console.log(`  ${group}: ${code.length} files, ${sum(code)} lines / ${tests.length} files, ${sum(tests)} lines`);
}

console.log("\nNamed elsewhere (files, matching lines): code / tests / docs");
/** @type {Map<string, Record<string, number>>} */
const hits = new Map();
for (const top of ["kit", "examples", "scripts", "test", "README.md", "AGENTS.md"]) {
  for (const abs of walk(join(ROOT, top))) {
    const f = relative(ROOT, abs);
    if (RECORD.test(f) || UNRELATED.test(f) || whole.has(f) || !TEXT.test(f)) continue;
    const text = readFileSync(abs, "utf8").split("\n");
    for (const [group, re] of Object.entries(REFS)) {
      const n = text.filter((l) => re.test(l)).length;
      if (n) hits.set(f, { ...(hits.get(f) ?? {}), [group]: n });
    }
  }
}
const kindOf = (/** @type {string} */ f) => (f.endsWith(".md") ? "docs" : isTest(f) ? "tests" : "code");
for (const group of Object.keys(REFS)) {
  const row = { code: [0, 0], tests: [0, 0], docs: [0, 0] };
  for (const [f, h] of hits) if (h[group]) { row[kindOf(f)][0] += 1; row[kindOf(f)][1] += h[group]; }
  left += row.code[0] + row.tests[0] + row.docs[0];
  console.log(`  ${group}: ${row.code.join(", ")} / ${row.tests.join(", ")} / ${row.docs.join(", ")}`);
}
if (args.includes("--refs")) {
  console.log("\nEach file");
  for (const [f, h] of [...hits].sort(([a], [b]) => a.localeCompare(b))) console.log(`  ${f}\t${Object.entries(h).map(([g, n]) => `${g} ${n}`).join(", ")}`);
}
if (args.includes("--check")) process.exit(left ? 1 : 0);
