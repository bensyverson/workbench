// A part's own copy of a shared Control through `wb`: `show` lists it, and `--input` sends to it. Two notepads of one
// package, the second with its own copy of the text Control.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, show, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { desk } from "../../../scripts/wb/test/input-fixture.js";

/** @param {string[]} wires */
const glue = (wires) => `import { workbench, page } from "kit/workbench";
import { pad } from "pad";

export default () => {
  const notes = pad("notes");
  const memo = pad("memo");
  return workbench("desk").part(notes).part(memo)
${wires.map((w) => `    ${w}`).join("\n")}
    .clock("none").show(notes);
};
`;
const COPIES = ['.wire(page.out.say, notes.in.say)', '.wire(page.out["memo.say"], memo.in.say)'];

/** @param {string[]} wires @param {Parameters<typeof play>[1]} options */
const run = async (wires, options) => play(await open(await desk({ glue: glue(wires) }), ENV), options, ENV);
/** @param {Awaited<ReturnType<typeof play>>} r @param {string} part @returns {any} */
const stateOf = (r, part) => /** @type {any} */ (r.read?.state?.find((s) => s.part === part)).state;

/** @param {Promise<unknown>} playing @param {RegExp} message @param {RegExp} remedy */
const refused = (playing, message, remedy) => assert.rejects(playing, (/** @type {any} */ e) => {
  assert.ok(e instanceof BadRequest, String(e));
  assert.match(e.message, message);
  assert.match(e.remedy, remedy);
  return true;
});

test("wb show lists each copy's page address", async () => {
  const s = await show(await desk({ glue: glue(COPIES) }), ENV);
  assert.deepEqual(s.controls.filter((c) => c.name === "say").map((c) => [c.part, c.address]), [["notes", "page.out.say"], ["memo", "page.out.memo.say"]]);
});

test("--input sends two texts, one to the shared Control and one to the copy", async () => {
  const r = await run(COPIES, { state: true, inputs: ['0:page.out.say={"value":"one"}', '0:page.out.memo.say={"value":"two"}'] });
  assert.deepEqual([stateOf(r, "notes").said, stateOf(r, "memo").said], ["one", "two"]);
});

test("--input to a part's name for a shared Control it shares says the shared name, and how to give it its own", async () => {
  await refused(run([".wire(page.out.say, notes.in.say)", ".wire(page.out.say, memo.in.say)"], { inputs: ['0:page.out.memo.say={"value":"a"}'] }), /memo shares the Control say/, /0:page\.out\.say=.*deleting its wire from page\.out\.say/);
});

test("--input to the shared name when every part has its own names each part's", async () => {
  await refused(run([], { inputs: ['0:page.out.say={"value":"a"}'] }), /no page Control "say"/, /page\.out\.notes\.say or page\.out\.memo\.say/);
});

test("--input to a Control whose input is hidden says so, and names the input to send to", async () => {
  await refused(run([".hide(memo.in.say)"], { inputs: ['0:page.out.memo.say={"value":"a"}'] }), /page\.out\.memo\.say is not on the page/, /memo\.in\.say is hidden.*--input '0:memo\.in\.say=/);
});
