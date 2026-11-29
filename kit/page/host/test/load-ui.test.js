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
import { createSession } from "../session.js";
import { fakeContext, frames } from "../../fixtures/bench.js";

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

test("a Grip whose axis does not lower for the Program is drawn disabled (H011): no view loses its snapshot for it", async () => {
  // found in review (leaf CGrcbD): the Grip's `axis` was read outside the try that makes a failed `at` or `to` a disabled
  // Grip, so page.grips() threw, and with it every framed view's snapshot, the other package's included
  const from = 'grips: { move: { each: "dots", kind: "translate", at: (d) => [d.x, d.y], to: (d) => d.at, label: "position" } },';
  const to = 'grips: { move: { each: "dots", kind: "length", at: (d) => [d.x, d.y], axis: (d, s, $) => [$.gain, 0], to: (d) => d.radius, label: "radius" } },';
  const loaded = await loadWorkbench(fixture(from, to), env);
  assert.ok(loaded.composed);
  const f = frames();
  const session = createSession(loaded, { context: fakeContext(), requestFrame: f.requestFrame });
  session.start(); f.tick(0); f.tick(16);
  const grips = session.page.grips();
  assert.equal(grips.length, 2);
  for (const g of grips) { assert.equal(g.disabled?.code, "H011"); assert.match(g.disabled.message, /L002/); }
  assert.deepEqual(session.viewSnapshot("plot", "field").grips.map((g) => [g.id, g.index, g.disabled]), [["move", 0, true], ["move", 1, true]]);
  assert.ok(session.viewSnapshot("note", "label"), "another part's view is untouched");
  assert.deepEqual(session.viewEvent("plot", "wb-grip", { grip: "move", index: 0, at: [1, 1] }).map((d) => d.code), ["H011"]);
  // what must still work: the fixture's own Grip is enabled
  const fine = createSession(await loadWorkbench(fixture(), env), { context: fakeContext(), requestFrame: frames().requestFrame });
  assert.deepEqual(fine.page.grips().map((g) => g.disabled), [null, null]);
});

test("a UI that declares no view is not compiled at load: a workbench with no views loads as it did before views", () => {
  // found in review (leaf CGrcbD): uiDiagnostics compiled every part's UI to find its views' reads, so a viewless
  // workbench paid a second compile on every build, and one whose compile threw gained a LOAD error it never had
  let compiles = 0;
  const viewless = { views: {}, compile() { compiles += 1; throw new Error("not this UI's business at load"); } };
  const loaded = { packages: [{ name: "plain", label: "plain", files: {}, loaded: { ui: viewless } }], composed: { parts: [{ name: "p", dialect: "plain", record: {} }] } };
  assert.deepEqual(uiDiagnostics(loaded), []);
  assert.equal(compiles, 0);
  // what must still be listed: a UI with a view is compiled, and its throw is said
  const viewed = { ...viewless, views: { v: { element: "plain-v", module: "./v.js" } } };
  const found = uiDiagnostics({ ...loaded, packages: [{ ...loaded.packages[0], loaded: { ui: viewed } }] });
  assert.deepEqual(found.map((d) => d.code), ["LOAD"]);
  assert.equal(compiles, 1);
});
