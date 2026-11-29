// @ts-nocheck: the loaded packages are generated values TypeScript cannot follow here.
// A view's read that does not lower is listed when the workbench loads (leaf twJXv2): until then a view's read that
// failed was quiet until a snapshot was built (H016), and a blind author's checker saw nothing. On copies of the
// view-contract fixture (examples/views: dots and badge, neither a founding example) with one lambda broken each.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../../../../scripts/pkg/dir.js";
import { loadWorkbench, loadPreset, reloadText, uiDiagnostics } from "../load.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const FIXTURE = fileURLToPath(new URL("../../../../examples/views", import.meta.url));
const HASH = fileURLToPath(new URL("../../../../scripts/pkg/hash.js", import.meta.url));

/** The fixture's packages and glue, from a copy with `from` replaced by `to` in dots/dots.ui.js (rehashed). */
function fixture(from, to) {
  const dir = mkdtempSync(join(tmpdir(), "load-ui-"));
  try {
    cpSync(FIXTURE, dir, { recursive: true });
    if (from !== undefined) {
      const p = join(dir, "dots/dots.ui.js");
      const text = readFileSync(p, "utf8");
      assert.ok(text.includes(from), `dots.ui.js holds ${from}`);
      writeFileSync(p, text.replace(from, to));
      execFileSync(process.execPath, [HASH, join(dir, "dots")]);
    }
    return { packages: { dots: readPackageDir(join(dir, "dots")), badge: readPackageDir(join(dir, "badge")) }, glue: { path: "workbench.js", text: readFileSync(join(dir, "workbench.js"), "utf8") } };
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
/** A read that gives a number on one path and a string on the other: defineUI passes it, lowering against a Program refuses it (U023). */
const MIXED = ["reads: { count: (s) => s.dots.length,", "reads: { radii: (s) => (s.poked > 1 ? \"many\" : s.poked), count: (s) => s.dots.length,"];
const ui = (loaded) => loaded.diagnostics.filter((d) => d.source === "package dots" && /^part \S+: views\./.test(d.message));

test("the fixture as it is lists no UI diagnostic at load: every read and lambda lowers", async () => {
  const loaded = await loadWorkbench(fixture(), env);
  assert.deepEqual(loaded.diagnostics, []);
  assert.deepEqual(uiDiagnostics(loaded), []);
});

test("a read that does not lower is listed when a glue loads: its part, its place in the UI, the lowering's code, in the UI module", async () => {
  const loaded = await loadWorkbench(fixture(...MIXED), env);
  const found = ui(loaded);
  assert.ok(found.length >= 1, JSON.stringify(loaded.diagnostics));
  const d = found[0];
  assert.equal(d.severity, "error");
  assert.equal(d.code, "U023");
  assert.match(d.message, /^part plot: views\.field\.reads\.radii: /);
  assert.equal(d.file, "dots.ui.js");
  assert.ok(found.every((x) => /views\.field\.reads\.radii/.test(x.message)), "only the broken read is listed");
  // the workbench still built: the page runs, and the read is { error } in its view's snapshot as before
  assert.ok(loaded.composed);
});

test("it is listed when a package's example loads alone, and again when its text is rebuilt", async () => {
  const f = fixture(...MIXED);
  const loaded = await loadPreset({ packages: { dots: f.packages.dots }, package: "dots", example: "examples/two.js" }, env);
  assert.equal(ui(loaded).length >= 1, true, JSON.stringify(loaded.diagnostics));
  assert.match(ui(loaded)[0].message, /^part \S+: views\.field\.reads\.radii: /);
  const again = await reloadText(loaded, loaded.source, env);
  assert.equal(ui(again).length, ui(loaded).length);
});

test("only a view's reads are listed: a tile's value that does not lower for this Program is shown on its tile, as before", async () => {
  // a param the Program does not declare: defineUI cannot know, lowering against the record does
  const loaded = await loadWorkbench(fixture("  controls: { poke:", "  tiles: { t: { title: \"T\", place: { splitLeft: \"stage\", size: 0.3 }, body: [{ kind: \"stat\", label: \"n\", value: (s, $) => $.speed }] } },\n  controls: { poke:"), env);
  assert.deepEqual(loaded.diagnostics, []);
  const part = loaded.composed.parts.find((p) => p.name === "plot");
  const compiled = loaded.packages.find((p) => p.name === "dots").loaded.ui.compile(part.record);
  assert.deepEqual(compiled.diagnostics.map((d) => d.id), ["tiles.t.body[0].value"], "the lowering did refuse it");
});

test("a UI diagnostic at a part of a package loaded twice is listed once per part", async () => {
  const f = fixture(...MIXED);
  f.glue.text = f.glue.text.replace("const note = badge(\"note\");", "const note = badge(\"note\");\n  const more = dots(\"more\").dot({ r: 2, at: [10, 10] });").replace(".part(plot).part(note)", ".part(plot).part(note).part(more)");
  const loaded = await loadWorkbench(f, env);
  const parts = new Set(ui(loaded).map((d) => /^part (\S+):/.exec(d.message)?.[1]));
  assert.deepEqual([...parts].sort(), ["more", "plot"], JSON.stringify(loaded.diagnostics));
});
