// What a play is sent: timed records on a part's Event input or a wired page Control (`--input`), judged before the play.
// On a notepad with no clock (text and keyed Controls) and a step sequencer playing a synth voice (neither a game).

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, format, exitOf, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo, GLUE } from "../../../scripts/wb/test/fixture.js";
import { desk } from "../../../scripts/wb/test/input-fixture.js";

/** @param {Parameters<typeof play>[1]} options @param {Parameters<typeof desk>[0]} [change] */
const onDesk = async (options, change) => play(await open(await desk(change), ENV), options, ENV);
/** @param {Parameters<typeof play>[1]} options @param {Parameters<typeof duo>[0]} [change] */
const onDuo = async (options, change) => play(await open(await duo(change), ENV), options, ENV);

/** @param {Awaited<ReturnType<typeof play>>} r @param {string} part @returns {any} */
const stateOf = (r, part) => /** @type {any} */ (r.read?.state?.find((s) => s.part === part)).state;

/** @param {Promise<unknown>} playing @param {RegExp} message @param {RegExp} remedy */
const refused = (playing, message, remedy) => assert.rejects(playing, (/** @type {any} */ e) => {
  assert.ok(e instanceof BadRequest, String(e));
  assert.match(e.message, message);
  assert.match(e.remedy, remedy);
  return true;
});

test("records sent to an Event input all arrive, in stamp order, those at one stamp in the order given", async () => {
  const r = await onDesk({ state: true, inputs: ['1/2:notes.in.poke={"by":4}', '0:notes.in.poke={"by":2}', '0:notes.in.poke={"by":3}'] });
  assert.equal(stateOf(r, "notes").pokes, 234);
  assert.equal(r.read?.at, "1/2");
  assert.equal(r.played?.inputs, 3);
  assert.equal(exitOf(r), 0);
  assert.match(format(r), /\nplayed the instants at 0 and the inputs' stamps \(the clock is "none"\), seed 0, 3 inputs: 0 errors\n$/);
});

test("a page Control's record reaches the input it is wired to, and what follows from it can be read", async () => {
  const r = await onDesk({ state: true, taps: ["notes.out.said"], inputs: ['0:page.out.notes.say={"value":"hi"}'] });
  assert.equal(stateOf(r, "notes").said, "hi");
  assert.deepEqual(r.read?.taps, [{ address: "notes.out.said", kind: "value", value: "hi" }]);
  assert.match(format(r), /, 1 input: /);
});

test("--at reads between the inputs of a workbench with no clock, and not past the last", async () => {
  const inputs = ['0:notes.in.poke={"by":1}', '2:notes.in.poke={"by":5}'];
  assert.equal(stateOf(await onDesk({ state: true, inputs, at: "1" }), "notes").pokes, 1);
  assert.equal(stateOf(await onDesk({ state: true, inputs, at: 2 }), "notes").pokes, 15);
  await refused(onDesk({ state: true, inputs, at: 3 }), /--at 3/, /--at/);
  await refused(onDesk({ state: true, at: 3 }), /clock is "none", so the instant at 0 is the only one/, /--at/);
  await refused(onDesk({ state: true, at: 3, inputs: ['0:notes.in.poke={"by":1}'] }), /--at 3 is after the last input/, /--at/);
});

test("a keyed Control takes a record for one of its instances, inside that instance's range", async () => {
  const r = await onDesk({ state: true, inputs: ['0:page.out.notes.ratio={"key":"a","value":3}'] });
  assert.equal(stateOf(r, "notes").ratio, 3);
  await refused(onDesk({ inputs: ['0:page.out.notes.ratio={"key":"z","value":1}'] }), /page\.out\.notes\.ratio.*no instance 'z': its keys are a, b/, /./);
  await refused(onDesk({ inputs: ['0:page.out.notes.ratio={"key":"b","value":3}'] }), /above the maximum 2/, /./);
});

test("on a clocked workbench an input takes effect at its stamp", async () => {
  const inputs = ['1/2:page.out.lead.depth={"value":7}'];
  const before = await onDuo({ state: "lead", inputs, at: "1/4" });
  const after = await onDuo({ state: "lead", inputs, at: 1 });
  assert.notEqual(stateOf(before, "lead").depth, 7);
  assert.equal(stateOf(after, "lead").depth, 7);
  assert.equal(after.played?.inputs, 1);
  assert.equal(after.played?.seconds, 4);
});

test("a record sent straight to an Event input no wire feeds reaches it", async () => {
  const glue = GLUE.replace(/\n {4}\.wire\(seq\.out\.played[^\n]*/, "");
  assert.notEqual(glue, GLUE);
  const r = await onDuo({ state: "lead", seconds: 1, inputs: ['1/4:lead.in.note={"pitch":72,"level":1}'] }, { glue });
  assert.equal(stateOf(r, "lead").pitch, 72);
  assert.equal(stateOf(r, "lead").notes, 1);
});

test("an input past the default length is played to, and one past a given --for is refused", async () => {
  const inputs = ['5:page.out.lead.depth={"value":7}'];
  const r = await onDuo({ state: "lead", inputs });
  assert.equal(r.played?.seconds, 5);
  assert.equal(stateOf(r, "lead").depth, 7);
  await refused(onDuo({ seconds: 2, inputs }), /5.*after the 2 s played/, /--for/);
});

for (const [spec, message, remedy] of /** @type {Array<[string, RegExp, RegExp]>} */ ([
  ['notes.in.poke={"by":1}', /--input takes <T>:/, /--input/],
  ['soon:notes.in.poke={"by":1}', /"soon" is not a stamp/, /seconds/],
  ['-1:notes.in.poke={"by":1}', /"-1" is not a stamp/, /seconds/],
  ["0:notes.in.poke", /no record/, /=<json>/],
  ["0:notes.in.poke={by:1}", /not JSON/, /single quotes/],
  ["0:notes.in.poke=3", /does not fit the input's seam/, /Event<\{ by: f64 \}>/],
  ['0:notes.in.poke={"by":"x"}', /does not fit the input's seam/, /Event<\{ by: f64 \}>/],
  ['0:note.in.poke={"by":1}', /no part "note".*Did you mean 'notes'\?/, /notes/],
  ['0:notes.in.pok={"by":1}', /no input "pok".*Did you mean 'poke'\?/, /poke/],
  ['0:notes.in.level={"value":1}', /value input.*Event inputs: say, poke, ratio, flag/, /Event input/],
  ['0:notes.out.said={"value":"a"}', /is an output/, /--tap notes\.out\.said/],
  ['0:notes.poke={"by":1}', /<part>\.in\.<input>, <part>\.param\.<name>, <part>\.arg\.<address> or page\.out\.<control>.*Did you mean 'notes\.in\.poke'\?/, /--input/],
  ['0:notes.in.say={"value":"a"}', /a wire feeds notes\.in\.say.*page\.out\.notes\.say/, /0:page\.out\.notes\.say=/],
  ['0:page.out.sy={"value":"a"}', /no page Control "sy".*Did you mean 'say'\?/, /say/],
  ['0:page.out.ratio={"key":"a","value":1}', /no page Control "ratio"/, /page\.out\.notes\.ratio/],
  ['0:page.out.flag={"value":true}', /no wire takes/, /\.hide\(notes\.in\.flag\)/],
  ['0:page.in.say={"value":"a"}', /a page Control is page\.out\.<control>/, /page\.out\.say/],
  ['0:page.out.notes.say={"value":3}', /page\.out\.notes\.say.*seam/, /./],
  ['0:page.out.notes.say={"value":"far too long"}', /more than the maximum of 8/, /./],
  ["0:page.out.notes.ratio={\"key\":\"a\",\"value\":9}", /above the maximum 4/, /./],
])) {
  test(`--input ${spec} is refused with what is wrong and how to fix it`, async () => {
    await refused(onDesk({ inputs: [spec] }), message, remedy);
  });
}

test("an input fed by another part is refused", async () => {
  await refused(onDuo({ inputs: ['0:lead.in.note={"pitch":1,"level":1}'] }), /a wire feeds lead\.in\.note.*seq\.out\.played/, /./);
  await refused(onDuo({ inputs: ['0:lead.in.depth={"value":1}'] }), /page\.out\.lead\.depth/, /0:page\.out\.lead\.depth=/);
});

test("a Control that only writes back to a param is played", async () => {
  const r = await onDuo({ seconds: 0.5, inputs: ['0:page.out.lead.cutoff={"value":100}'] });
  assert.equal(r.played?.inputs, 1);
  assert.equal(exitOf(r), 0, format(r));
});

test("a part with no inputs says so", async () => {
  await refused(onDuo({ inputs: ["0:seq.in.note={}"] }), /no input "note".*its inputs: none/, /./);
});

test("state may be asked of several parts", async () => {
  const r = await onDuo({ seconds: 0.5, state: ["seq", "lead"] });
  assert.deepEqual(r.read?.state?.map((s) => s.part), ["lead", "seq"]);
  await refused(onDuo({ seconds: 0.5, state: ["seq", "nobody"] }), /no part "nobody"/, /./);
});
