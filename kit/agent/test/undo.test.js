// A request's undo takes back its own history steps and no one else's, however alike their texts are.
import { test } from "node:test";
import assert from "node:assert/strict";
import { opened, toolOn } from "./fixture.js";

const EDIT = `return await wb.edit('"reach", { value: 6', '"reach", { value: 7');`;
const EDIT2 = `return await wb.edit('"speed", { value: 30', '"speed", { value: 31');`;
/** @param {string} text */
const mine = (text) => text.replace('"Survey"', '"Mine"');

/** A request that has made one edit, and the text it left. */
async function edited() {
  const b = await opened();
  const t = toolOn(b);
  await t.run(EDIT);
  return { ...b, t, left: String(b.core.text) };
}
/** @param {Awaited<ReturnType<ReturnType<typeof toolOn>["undoRequest"]>>} done */
const changedSince = (done) => {
  assert.equal(done.ok, false);
  assert.match(String(!done.ok && done.why), /changed since/);
};

test("the person's step to a text equal to the request's is not undone as the request's", async () => {
  const { core, t, left } = await edited();
  await core.apply(mine(left));
  await core.apply(left);
  changedSince(await t.undoRequest());
  assert.equal(core.text, left);
  await core.undo();
  assert.equal(core.text, mine(left), "the person's step was still there");
});

test("a value the person released and released back is their two steps, not the request's", async () => {
  const { core, t, left } = await edited();
  for (const value of [9, 7]) assert.equal((await core.write({ part: "ground", to: "param.reach", value })).ok, true);
  assert.equal(core.text, left);
  changedSince(await t.undoRequest());
  assert.equal(core.text, left);
});

test("the request's step the person undid and redid is still its own to undo", async () => {
  const { core, t, text } = await edited();
  await core.undo();
  await core.redo();
  assert.deepEqual(await t.undoRequest(), { ok: true });
  assert.equal(core.text, text);
});

test("a step the person undid and made again by hand is theirs", async () => {
  const { core, t, text, left } = await edited();
  await core.undo();
  await core.apply(left);
  changedSince(await t.undoRequest());
  assert.equal(core.text, left);
  assert.notEqual(left, text);
});

test("a request the person has undone is not undone further", async () => {
  const { core, t, text } = await edited();
  await core.undo();
  changedSince(await t.undoRequest());
  assert.equal(core.text, text);
  await core.redo();
  assert.deepEqual(await t.undoRequest(), { ok: true });
});

test("the person's steps between two of the request's, ending on the same text, stop the whole undo", async () => {
  const { core, t, left } = await edited();
  await core.apply(mine(left));
  await core.apply(left);
  await t.run(EDIT2);
  const now = core.text;
  changedSince(await t.undoRequest());
  assert.equal(core.text, now, "nothing was undone");
});

test("the person's undo and redo between two of the request's steps leave both its own", async () => {
  const { core, t, text } = await edited();
  await core.undo();
  await core.redo();
  await t.run(EDIT2);
  await core.undo();
  await core.redo();
  assert.deepEqual(await t.undoRequest(), { ok: true });
  assert.equal(core.text, text);
});

test("the person's equal text waiting to apply when the undo is asked is not undone", async () => {
  const { core, t, left } = await edited();
  const away = core.apply(mine(left));
  const back = core.apply(left);
  changedSince(await t.undoRequest());
  await Promise.all([away, back]);
  assert.equal(core.text, left);
});
