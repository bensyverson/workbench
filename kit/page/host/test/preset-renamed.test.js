// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A preset whose Program's name no part may have plays on the page as the part with a safe name: the session reads it
// by that name, and a view's edit of a literal is still written into the call the record names by the Program's own.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, reloadText } from "../../../core/load.js";
import { createSession } from "../session.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { textFileOf } from "../../../core/text-file.js";
import { frames } from "../../fixtures/bench.js";
import { env, errors } from "./examples-fixture.js";
import { routerPackage, ROUTER_EXAMPLE } from "./holders-fixture.js";

const NAMED = ROUTER_EXAMPLE.replace('router("desk")', 'router("text")');

test("a renamed preset mounts, runs, and a view's edit of the Program's own literal is written back", async () => {
  assert.notEqual(NAMED, ROUTER_EXAMPLE);
  const loaded = await loadPreset({ packages: { router: await routerPackage(NAMED) }, package: "router", example: "examples/two.js" }, env);
  assert.deepEqual(errors(loaded), []);
  const opening = NAMED.split("\n").findIndex((l) => l.includes('router("text")')) + 1;
  const warned = loaded.diagnostics.find((d) => d.code === "H017");
  assert.equal(warned.line, opening);
  assert.match(warned.text, /examples\/two\.js:\d+: H017 [\s\S]*fix: rename the Program: router\("text_part"\)/);
  assert.deepEqual(loaded.composed.parts.map((p) => p.name), ["text_part"]);

  const f = frames();
  const writes = [], said = [], current = { loaded, session: null };
  let editor = null;
  current.session = createSession(loaded, { requestFrame: f.requestFrame, onCommit: (c) => writes.push(editor.write(c).then((r) => { if (!r.ok) said.push(...r.diagnostics); })) });
  editor = createEditor({
    text: loaded.source,
    textFile: textFileOf(loaded),
    recordOf: (part) => current.session.recordOf(part),
    inForce: () => current.session.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next) => { current.loaded = next; } }),
  });
  current.session.start(); f.tick(0); f.tick(16); f.tick(600);
  assert.ok(current.session.page.run.state("text_part").ticks > 0);
  assert.deepEqual(current.session.viewEvent("text_part", "wb-edit", { to: "arg.text.rate:0", value: 6, phase: "commit" }), []);
  await Promise.all(writes);
  assert.deepEqual(said, []);
  assert.equal(editor.text, NAMED.replace(".rate(4)", ".rate(6)"));
});
