// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// What a param holds after an edited text: a build is handed only the values the run holds as set, and the rest take
// what the new text declares, wherever the Program declares them (a param may be added, moved, widened or narrowed by
// `$`, which a text's default declarations do not show). On the lens bench's package (examples/lens).
import { test } from "node:test";
import assert from "node:assert/strict";
import { reloadText, loadWorkbench } from "../../../core/load.js";
import { replay } from "../../../run/index.js";
import { env, preset, mount, lensPackage, errors } from "./examples-fixture.js";

const lensBench = (body) => `import { lens } from "../lens.grammar.js";\nexport default ($) => {\n${body}\n};\n`;

/** The text running, with `sets` made by hand in order. */
async function start(body, sets = []) {
  const loaded = await reloadText(await preset("lens", "examples/bench.js"), lensBench(body), env);
  const { s, f } = mount(loaded);
  s.start(); f.tick(0); f.tick(16); f.tick(600);
  for (const [name, value] of sets) assert.deepEqual(s.setParam("bench", name, value), []);
  f.tick(1200);
  const params = () => s.page.run.params("bench");
  const set = () => s.page.run.setParams("bench");
  const radius = () => s.recordOf("bench").lens[0].radius;
  const apply = async (next) => s.install(await reloadText(loaded, lensBench(next), env));
  /** A replay of the session's log reaches the same state at every instant, and the same params. */
  const replays = () => {
    const options = { runtimes: loaded.runtimes, packages: loaded.packages.map((p) => p.loaded), build: loaded.rebuild };
    const r = replay(loaded.composed, options, JSON.parse(JSON.stringify(s.page.run.record())));
    assert.deepEqual(r.diagnostics, []);
    assert.deepEqual(r.run.params("bench"), params());
    assert.deepEqual(r.run.setParams("bench"), set());
  };
  return { s, f, params, set, radius, apply, replays };
}

/** `extra` is there only while `mode` is above 0, and the first radius reads it. */
const conditional = (extra = "value: 3, min: 1, max: 20", other = "12") => `const c = lens("bench").param("mode", { value: 0, min: 0, max: 1 });
  return $.mode > 0 ? c.param("extra", { ${extra} }).lens({ radius: 4 + $.extra, at: [30, 40] }) : c.lens({ radius: ${other}, at: [30, 40] });`;
const gone = `const c = lens("bench").param("mode", { value: 0, min: 0, max: 1 });
  return $.mode > 0 ? c.lens({ radius: 5, at: [30, 40] }) : c.lens({ radius: 12, at: [30, 40] });`;

for (const [what, next, params, radius] of [
  ["changes the declared value of", conditional("value: 6, min: 1, max: 20"), { mode: 1, extra: 6 }, 10],
  ["narrows", conditional("value: 2, min: 1, max: 2"), { mode: 1, extra: 2 }, 6],
  ["removes", gone, { mode: 1 }, 5],
]) {
  test(`an Apply that ${what} a never-set param another param adds takes what the new text declares`, async () => {
    const b = await start(conditional(), [["mode", 1]]);
    assert.deepEqual(await b.apply(next), { ok: true });
    assert.deepEqual(b.params(), params);
    assert.equal(b.radius(), radius);
    assert.deepEqual(b.set(), { mode: 1 });
    b.f.tick(1800);
    b.replays();
  });
}

/** `extra` always there, until an edit moves it under `mode`. */
const flat = `return lens("bench").param("mode", { value: 0, min: 0, max: 1 }).param("extra", { value: 3, min: 1, max: 20 })
    .lens({ radius: 4 + $.extra + $.mode, at: [30, 40] });`;

for (const [what, from, to, radius] of [
  ["under another param's value", flat, conditional(), 13],
  ["out from under another param's value", conditional(), flat, 14],
]) {
  test(`a set value survives an Apply that moves its param ${what}`, async () => {
    const b = await start(from, [["mode", 1], ["extra", 9]]);
    assert.deepEqual(await b.apply(to), { ok: true });
    assert.deepEqual(b.params(), { mode: 1, extra: 9 });
    assert.deepEqual(b.set(), { mode: 1, extra: 9 });
    assert.equal(b.radius(), radius);
    assert.equal(b.s.recordOf("bench").params.extra.value, 9);
    b.replays();
  });
}

test("a hidden param's set value is kept when the text changes its declared value", async () => {
  const b = await start(conditional(), [["mode", 1], ["extra", 9]]);
  assert.deepEqual(await b.apply(conditional("value: 6, min: 1, max: 20")), { ok: true });
  assert.deepEqual(b.params(), { mode: 1, extra: 9 });
  assert.equal(b.radius(), 13);
});

test("a set value of a hidden param that the new text no longer takes needs a new run, saying why", async () => {
  const b = await start(conditional(), [["mode", 1], ["extra", 9]]);
  const got = await b.apply(conditional("value: 3, min: 1, max: 8"));
  assert.equal(got.ok, false);
  assert.match(got.why, /'extra' takes a value inside 1\.\.8, not 9/);
  assert.equal(b.radius(), 13);
});

/** `b`'s range is `a`'s value. */
const wide = (b = "value: 1, min: 0", c = "value: 1, min: 0, max: 10", a = "value: 5, min: 0, max: 10") => `return lens("bench").param("a", { ${a} }).param("b", { ${b}, max: $.a }).param("c", { ${c} })
    .lens({ radius: 4 + $.b + $.c, at: [30, 40] });`;
const sets = [["a", 10], ["b", 8], ["c", 9]];

test("a set value survives an edit of its own declaration that still takes it, though the default declarations would not", async () => {
  const b = await start(wide(), sets);
  assert.deepEqual(await b.apply(wide("value: 1, min: 1")), { ok: true });
  assert.deepEqual(b.params(), { a: 10, b: 8, c: 9 });
  assert.equal(b.s.recordOf("bench").params.b.value, 8);
  assert.equal(b.radius(), 21);
  b.replays();
});

test("a set value below the new minimum takes the declared one, and the others stay", async () => {
  const b = await start(wide("value: 3, min: 0"), [["a", 10], ["b", 2], ["c", 9]]);
  assert.deepEqual(await b.apply(wide("value: 3, min: 3")), { ok: true });
  assert.deepEqual(b.params(), { a: 10, b: 3, c: 9 });
  assert.deepEqual(b.set(), { a: 10, c: 9 });
  assert.equal(b.s.recordOf("bench").params.b.value, 3);
  assert.equal(b.radius(), 16);
  b.replays();
});

test("dropping a value the new text refuses keeps another that only the default declarations would refuse", async () => {
  const b = await start(wide(), sets);
  assert.deepEqual(await b.apply(wide(undefined, "value: 1, min: 0, max: 5")), { ok: true });
  assert.deepEqual(b.params(), { a: 10, b: 8, c: 1 });
  assert.deepEqual(b.set(), { a: 10, b: 8 });
  assert.equal(b.radius(), 13);
  b.replays();
});

test("a value refused only because another's declared value changed is dropped with it", async () => {
  const b = await start(wide(), sets);
  assert.deepEqual(await b.apply(wide(undefined, undefined, "value: 6, min: 0, max: 10")), { ok: true });
  assert.deepEqual(b.params(), { a: 6, b: 1, c: 9 });
  assert.deepEqual(b.set(), { c: 9 });
  assert.equal(b.radius(), 14);
  b.replays();
});

test("a param whose declared value an Apply changed is not set, and follows the next text", async () => {
  const text = (value) => `return lens("bench").param("focus", { value: ${value}, min: 0, max: 10 }).lens({ radius: 4 + $.focus, at: [30, 40] });`;
  const b = await start(text(5), [["focus", 8]]);
  assert.deepEqual(await b.apply(text(7)), { ok: true });
  assert.deepEqual(b.set(), {});
  assert.deepEqual(b.params(), { focus: 7 });
  assert.equal(b.radius(), 11);
  b.f.tick(1800);
  const T = b.s.page.run.seconds;
  b.f.tick(2400);
  assert.deepEqual(await b.apply(text(2)), { ok: true });
  assert.deepEqual(b.params(), { focus: 2 });
  assert.equal(b.radius(), 6);
  b.replays();
  b.s.page.run.rewind(T);
  assert.deepEqual(b.params(), { focus: 7 });
  assert.equal(b.radius(), 11);
});

test("a workbench file's part: an Apply that narrows a set param's range takes the declared value", async () => {
  const glue = (max) => `import { workbench } from "kit/workbench";\nimport { lens } from "lens";\nexport default ($) => {\n  const bench = lens("bench").param("focus", { value: 5, min: 0, max: ${max} }).lens({ radius: 12, at: [30, 40] });\n  return workbench("w").part(bench).show(bench);\n};\n`;
  const loaded = await loadWorkbench({ packages: { lens: lensPackage() }, glue: { path: "workbench.js", text: glue(10) } }, env);
  assert.deepEqual(errors(loaded), []);
  const { s, f } = mount(loaded);
  s.start(); f.tick(0); f.tick(16); f.tick(600);
  assert.deepEqual(s.setParam("bench", "focus", 8), []);
  assert.deepEqual(s.install(await reloadText(loaded, glue(9), env)), { ok: true });
  assert.deepEqual(s.page.run.params("bench"), { focus: 8 });
  assert.deepEqual(s.install(await reloadText(loaded, glue(6), env)), { ok: true });
  assert.deepEqual(s.page.run.params("bench"), { focus: 5 });
  assert.deepEqual(s.page.run.setParams("bench"), {});
});
