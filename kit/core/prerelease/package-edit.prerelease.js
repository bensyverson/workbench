// @ts-nocheck: loaded workbenches and sessions are generated, which TypeScript cannot follow here.
// Editing package files on the gallery's Grotesk (../test/package-edit.test.js has the rest; this one is slow, since
// each version's views are checked): an edit of the outline code moves what the run draws, and an edit of a view file
// gives a new render. Grotesk has no custom element, so every module of a new version is a new one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { frames } from "../../page/fixtures/bench.js";
import { blobEnv, ROOT } from "../../page/host/test/examples-fixture.js";
import { readPackageDir } from "../../../scripts/pkg/dir.js";

const GROTESK = `${ROOT}examples/gallery/grotesk`;
const swap = (text, from, to) => { assert.ok(text.includes(from), `the file holds ${from}`); return text.replace(from, to); };

test("Grotesk: a constant of the package's library moves what the run draws, and a view file's edit its render", async () => {
  const env = blobEnv();
  const core = createCore({ env, requestFrame: frames().requestFrame, createSession });
  core.add({ packages: { grotesk: readPackageDir(`${GROTESK}/grotesk`) }, glue: { path: "workbench.js", text: readFileSync(`${GROTESK}/workbench.js`, "utf8") } });
  await core.open();
  const textAt = (path) => core.readPackageFile("grotesk", path).text;
  const fit = () => core.run.page.run.state("regular").fit;
  const was = fit();
  const done = await core.applyFile("grotesk", "consts.js", swap(textAt("consts.js"), "WORD_W = 5600", "WORD_W = 2800"));
  assert.equal(done.ok, true, JSON.stringify(done.diagnostics));
  assert.notEqual(fit(), was);
  const urls = core.loaded.packages[0].urls;
  assert.equal((await core.applyFile("grotesk", "word.view.js", swap(textAt("word.view.js"), '"#1d1d1b"', '"#0a5cad"'))).ok, true);
  const next = core.loaded.packages[0].urls;
  assert.notEqual(next.get("word.view.js"), urls.get("word.view.js"));
  assert.notEqual(next.get("consts.js"), urls.get("consts.js"));
  const { render } = await env.importUrl(next.get("word.view.js"));
  assert.match(render(core.run.viewSnapshot("regular", "word")), /#0a5cad/);
});
