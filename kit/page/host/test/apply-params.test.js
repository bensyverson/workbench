// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// An Apply that renames or removes a param is put in force on the running session: a value of a param the new text no
// longer declares is dropped, neither handed to the build (which refuses it) nor kept in `$` (issue 09sxTq). On the
// lens bench (examples/lens), whose one param build-time code does not read.
import { test } from "node:test";
import assert from "node:assert/strict";
import { reloadText, replayBuild } from "../../../core/load.js";
import { replay } from "../../../run/index.js";
import { createEditor, rebuildWith } from "../../../core/editor.js";
import { textFileOf } from "../../../core/text-file.js";
import { env, preset, mount } from "./examples-fixture.js";

/**
 * The lens bench running, with the editor the page would hold: its focus set to 8 unless `set` is null, its text first
 * passed through `start`.
 * @param {{ set?: number | null, start?: (t: string) => string }} [o]
 */
async function bench({ set = 8, start = (t) => t } = {}) {
  const base = await preset("lens", "examples/bench.js");
  const loaded = start(base.source) === base.source ? base : await reloadText(base, start(base.source), env);
  const current = { loaded, session: null };
  const { s, f } = mount(loaded);
  current.session = s;
  const remounts = [];
  const editor = createEditor({
    text: loaded.source,
    textFile: textFileOf(loaded),
    recordOf: (part) => s.recordOf(part),
    inForce: () => s.textInForce(),
    rebuild: rebuildWith({ reload: (t) => reloadText(current.loaded, t, env), current: () => current, remount: (next, why) => remounts.push(why) }),
  });
  s.start(); f.tick(0); f.tick(16); f.tick(600);
  if (set !== null) assert.deepEqual(s.setParam("bench", "focus", set), []);
  f.tick(1200);
  const params = () => s.page.run.params("bench");
  const apply = async (text) => {
    assert.notEqual(text, editor.text);
    const { step: _, prior: __, ...said } = await editor.apply(text);
    assert.deepEqual(said, { ok: true, text, changed: true });
    assert.deepEqual(remounts, []);
    assert.ok(s.textInForce());
  };
  return { s, f, editor, remounts, params, apply, loaded, source: loaded.source };
}
const renamed = (t) => t.replace('"focus"', '"zoom"');
const removed = (t) => t.replace(/\n\s*\.param\("focus"[^\n]*/, "");

for (const [what, change, params] of [["renames", renamed, { zoom: 5 }], ["removes", removed, {}]]) {
  test(`an Apply that ${what} a param is put in force, and the old param's value is dropped`, async () => {
    const b = await bench();
    const text = change(b.source);
    assert.notEqual(text, b.source);
    const { step: _, prior: __, ...said } = await b.editor.apply(text);
    assert.deepEqual(said, { ok: true, text, changed: true });
    assert.deepEqual(b.remounts, []);
    assert.deepEqual(b.s.page.run.params("bench"), params);
    assert.ok(b.s.textInForce());
    b.f.tick(1800);
    assert.deepEqual(b.s.viewSnapshot("bench", "bench").params, params);

    // a scrub back past the Apply reaches that moment's text, record and param (changed 2026-12-02: the text applied
    // was put in force again there), and the head the applied one
    const head = b.s.snapshot().head;
    b.s.scrub(0.05);
    assert.deepEqual(b.s.page.run.params("bench"), { focus: 5 });
    assert.equal(b.s.texts.bench, b.source);
    b.s.scrub(head);
    assert.deepEqual(b.s.page.run.params("bench"), params);
    assert.equal(b.s.texts.bench, text);
    assert.ok(b.s.textInForce());

    // the Undo declares the param again: its declared value, not the one dropped
    assert.equal((await b.editor.undo()).ok, true);
    assert.deepEqual(b.s.page.run.params("bench"), { focus: 5 });
  });
}

const decl = (t, to) => t.replace("value: 5, min: 0, max: 10", to);
/** The lens whose first radius build-time code reads from focus. */
const built = (t) => t.replace("radius: 12,", "radius: 4 + $.focus,");
/** A replay of the session's log reaches the same state at every instant, its texts built again for their params. */
async function replays(b) {
  const record = b.s.page.run.record();
  const options = { runtimes: b.loaded.runtimes, packages: b.loaded.packages.map((p) => p.loaded), build: await replayBuild(b.loaded, record.log, env) };
  assert.deepEqual(replay(b.loaded.composed, options, record).diagnostics, []);
}

for (const set of [null, 8]) {
  test(`a declared value the text changes wins over the run's (${set === null ? "never set" : "set by hand"})`, async () => {
    const b = await bench({ set });
    await b.apply(decl(b.source, "value: 7, min: 0, max: 10"));
    assert.deepEqual(b.params(), { focus: 7 });
    assert.equal(b.s.recordOf("bench").params.focus.value, 7);
    b.f.tick(1800);
    assert.deepEqual(b.params(), { focus: 7 });
    await replays(b);
    assert.equal((await b.editor.undo()).ok, true);
    assert.deepEqual(b.params(), { focus: 5 });
    await replays(b);
  });
}

test("a run's value of an unchanged declared value is kept while the new declaration takes it, else dropped to it", async () => {
  const kept = await bench();
  await kept.apply(decl(kept.source, "value: 5, min: 0, max: 9"));
  assert.deepEqual(kept.params(), { focus: 8 });

  const out = await bench();
  await out.apply(decl(out.source, "value: 5, min: 0, max: 6"));
  assert.deepEqual(out.params(), { focus: 5 });
  out.f.tick(1800);
  replays(out);
});

test("a declared value and a range changed together install the new declared value", async () => {
  const b = await bench({ set: null });
  await b.apply(decl(b.source, "value: 2, min: 0, max: 3"));
  assert.deepEqual(b.params(), { focus: 2 });
});

/** A bench whose focus is set by hand and then played through an Apply, with what it showed on the way. */
async function played(start, declared) {
  const b = await bench({ set: null, start });
  const at = () => ({ params: b.params(), state: b.s.page.run.state("bench"), radius: b.s.recordOf("bench").lens[0].radius });
  const now = () => ({ T: b.s.page.run.seconds, was: at() });
  const first = now();
  b.f.tick(1500);
  assert.deepEqual(b.s.setParam("bench", "focus", 8), []);
  b.f.tick(1800); b.f.tick(2400);
  const set = now();
  b.f.tick(3000);
  await b.apply(decl(b.source, declared));
  b.f.tick(3600); b.f.tick(4200);
  return { b, at, first, set };
}

for (const [what, declared, want] of [
  ["a changed declared value", "value: 7, min: 0, max: 10", 7],
  ["a narrowed range", "value: 5, min: 0, max: 6", 5],
  ["a widened range", "value: 5, min: 0, max: 20", 8],
]) {
  for (const [kind, start] of [["a run-time", (t) => t], ["a build-time", built]]) {
    // Changed with the timeline holding the Program (2026-12-02): the page's scrub used to put the applied text in
    // force at the moment reached; it now shows that moment as it played, text included, as the run's rewind does
    test(`scrubbing back across ${what} of ${kind} param shows what played, its text included, and forward the applied one`, async () => {
      // the run alone, rewound across the Apply: what played
      const alone = await played(start, declared);
      assert.equal(alone.b.params().focus, want);
      if (kind === "a build-time") assert.equal(alone.at().radius, 4 + want);
      for (const { T, was } of [alone.set, alone.first]) {
        alone.b.s.page.run.rewind(T);
        assert.deepEqual(alone.at(), was, `the rewind to ${T}`);
      }

      const { b, at, set, first } = await played(start, declared);
      const applied = at(), text = b.s.texts.bench, head = b.s.snapshot().head;
      for (const { T, was } of [set, first]) {
        b.s.scrub(T);
        assert.deepEqual(at(), was, `the scrub to ${T}`);
        assert.equal(b.s.texts.bench, b.loaded.source);
        assert.ok(b.s.textInForce());
      }
      b.s.scrub(head);
      assert.deepEqual(at(), applied);
      assert.equal(b.s.texts.bench, text);
      assert.deepEqual(b.s.page.run.diagnostics.filter((d) => d.severity === "error"), []);
      await replays(b);
    });
  }
}

// changed with the timeline holding the Program (2026-12-02): the text's record is put back by a restore, no longer a scrub
test("with no Apply, a rebuild and a restore drop no set value; an Apply's rebuild names the values it does not take", async () => {
  const b = await bench();
  const rebuilds = () => b.s.page.run.log.inputs.filter((e) => e.kind === "rebuild");
  // a record with no params, as a build can give: not an edited text's, nor is the scrub's rebuild of the text after it
  b.s.page.run.inputNow({ kind: "rebuild", part: "bench", record: { ...b.s.recordOf("bench"), params: {} } });
  assert.deepEqual(b.params(), { focus: 8 });
  b.s.scrub(b.s.page.run.seconds);
  assert.equal(rebuilds().length, 1, "a scrub logs nothing");
  b.s.restore();
  assert.ok(b.s.textInForce());
  assert.equal(rebuilds().length, 2);
  assert.deepEqual(b.params(), { focus: 8 });
  assert.deepEqual(rebuilds().map((e) => e.unset), [undefined, undefined]);

  await b.apply(decl(b.source, "value: 5, min: 0, max: 6"));
  assert.deepEqual(rebuilds().at(-1).unset, ["focus"]);
  assert.deepEqual(b.params(), { focus: 5 });
  b.f.tick(1800);
  await replays(b);
});

// A param the declared values do not show (one another build-time param adds, or whose range it widens) is built with
// all the same: only a value carried across texts is judged by a text's declarations.
const lensBench = (body) => `import { lens } from "../lens.grammar.js";\nexport default ($) => {\n${body}\n};\n`;
for (const [what, body, first, second, radius] of [
  ["one another param adds", `const c = lens("bench").param("mode", { value: 0, min: 0, max: 1 });
  return $.mode > 0
    ? c.param("extra", { value: 3, min: 1, max: 20 }).lens({ radius: 4 + $.extra, at: [30, 40] })
    : c.lens({ radius: 12, at: [30, 40] });`, ["mode", 1], ["extra", 9], 13],
  ["one whose range another param widens", `return lens("bench").param("a", { value: 5, min: 0, max: 10 }).param("b", { value: 1, min: 0, max: $.a })
    .lens({ radius: 4 + $.b, at: [30, 40] });`, ["a", 10], ["b", 8], 12],
]) {
  test(`with no Apply, a build-time param's rebuild is built with ${what}`, async () => {
    const loaded = await reloadText(await preset("lens", "examples/bench.js"), lensBench(body), env);
    const { s, f } = mount(loaded);
    s.start(); f.tick(0); f.tick(16); f.tick(600);
    assert.deepEqual(s.setParam("bench", ...first), []);
    assert.deepEqual(s.setParam("bench", ...second), []);
    assert.equal(s.page.run.params("bench")[second[0]], second[1]);
    assert.equal(s.recordOf("bench").lens[0].radius, radius);
  });

  test(`an Apply of an unrelated edit builds with the set value of ${what}`, async () => {
    const loaded = await reloadText(await preset("lens", "examples/bench.js"), lensBench(body), env);
    const { s, f } = mount(loaded);
    s.start(); f.tick(0); f.tick(16); f.tick(600);
    s.setParam("bench", ...first); s.setParam("bench", ...second);
    assert.deepEqual(s.install(await reloadText(loaded, lensBench(body).replaceAll("at: [30, 40] })", "at: [31, 40] })"), env)), { ok: true });
    assert.equal(s.page.run.params("bench")[second[0]], second[1]);
    assert.equal(s.recordOf("bench").lens[0].radius, radius);
  });
}

test("an Apply that removes a conditional param the run holds is not taken as an edit: it needs a new run", async () => {
  const conditional = (then) => lensBench(`const c = lens("bench").param("mode", { value: 0, min: 0, max: 1 });
  return $.mode > 0 ? ${then} : c.lens({ radius: 12, at: [30, 40] });`);
  const before = conditional(`c.param("extra", { value: 3, min: 1, max: 20 }).lens({ radius: 4 + $.extra, at: [30, 40] })`);
  const loaded = await reloadText(await preset("lens", "examples/bench.js"), before, env);
  const { s, f } = mount(loaded);
  s.start(); f.tick(0); f.tick(16); f.tick(600);
  s.setParam("bench", "mode", 1); s.setParam("bench", "extra", 9);
  const got = s.install(await reloadText(loaded, conditional(`c.lens({ radius: 5, at: [30, 40] })`), env));
  assert.equal(got.ok, false);
  assert.match(got.why, /declares no param 'extra'/);
  assert.equal(s.recordOf("bench").lens[0].radius, 13);
});
