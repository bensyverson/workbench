// What a run did, read at an instant: states and text views, the records an Event output pushed and a value output's
// value. On a step sequencer playing a synth voice (parts at two tick rates) and a holder with a `to` family.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, format, exitOf, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo, edit, GLUE, SECOND_PUSH } from "../../../scripts/wb/test/fixture.js";
import { chime } from "../../../scripts/wb/test/family-fixture.js";

/** @param {Parameters<typeof play>[1]} options @param {Parameters<typeof duo>[0]} [faults] */
const duoRead = async (options, faults) => play(await open(await duo(faults), ENV), options, ENV);
/** @param {Parameters<typeof play>[1]} options */
const chimeRead = async (options) => play(await open(await chime(), ENV), options, ENV);

/** @param {Awaited<ReturnType<typeof play>>} r @param {string} part */
const stateOf = (r, part) => /** @type {any} */ (r.read?.state?.find((s) => s.part === part));

test("a play that asked for nothing reads nothing", async () => {
  const r = await duoRead({ seconds: 0.5 });
  assert.equal(r.read, undefined);
});

test("state is every part's at the instant asked, while the report still covers the whole play", async () => {
  const r = await duoRead({ state: true, at: "1/2" }, { keys: [SECOND_PUSH] });
  assert.equal(r.read?.at, "1/2");
  assert.deepEqual(r.read?.state?.map((s) => s.part), ["lead", "seq"]);
  assert.equal(stateOf(r, "seq").state.beat, 3);
  assert.equal(stateOf(r, "seq").state.at, 2);
  assert.equal(stateOf(r, "lead").state.notes, 3);
  assert.equal(stateOf(r, "seq").stopped, null);
  // the fault comes later, and is still reported
  assert.equal(r.played?.seconds, 4);
  assert.deepEqual(r.diagnostics.map((d) => d.code), ["N002"]);
  assert.deepEqual(r.parts[1], { name: "seq", state: "stopped", at: "5/4", code: "N002" });
  assert.equal(exitOf(r), 1);
});

test("state rows are one per field under the path a test reads, then the part's text view", async () => {
  const r = await duoRead({ state: "seq", at: "1/2" });
  assert.deepEqual(r.read?.state?.map((s) => s.part), ["seq"]);
  const rows = format(r);
  assert.match(rows, /^read {6}at T=1\/2: every instant at or before it$/m);
  assert.match(rows, /^seq\.beat +3$/m);
  assert.match(rows, /^seq\.steps\[0\]\.key +60$/m);
  assert.match(rows, /^seq\.steps\[3\]\.velocity +0\.5$/m);
  assert.doesNotMatch(rows, /^lead\./m);
  const text = String(stateOf(r, "seq").text);
  assert.ok(text.length > 0);
  assert.ok(rows.includes(`text      seq\n${text.split("\n").map((l) => `  | ${l}`).join("\n")}\n`), rows);
  assert.match(rows.split("\n").at(-2) ?? "", /^played 4 s/);
});

test("with no instant asked, state is read where the play ended, and a stopped part says this is its last state", async () => {
  const r = await duoRead({ state: true }, { keys: [SECOND_PUSH] });
  assert.equal(r.read?.at, "4");
  assert.deepEqual(stateOf(r, "seq").stopped, { at: "5/4", code: "N002" });
  assert.equal(stateOf(r, "seq").state.beat, 5);
  assert.match(format(r), /^stopped {3}seq at T=5\/4: this is its last state$/m);
});

test("a part whose init failed has no state, and says so", async () => {
  const r = await duoRead({ state: "seq", seconds: 0.5 }, { keys: [["keys.runtime.js", "init: (record) => ({ beat: 0,", "init: (record) => ({ beat: record.none.at,"]] });
  assert.equal(stateOf(r, "seq").state, null);
  assert.match(format(r), /^seq +no state: its init failed$/m);
});

test("a tap is each record an Event output pushed up to the instant, with its producer's instant", async () => {
  const r = await duoRead({ taps: ["seq.out.played"], at: 0.5 });
  assert.deepEqual(r.read?.taps, [{ address: "seq.out.played", kind: "event", records: [
    { T: "0", record: { key: 60, velocity: 0.9 } },
    { T: "1/4", record: { key: 64, velocity: 0.6 } },
    { T: "1/2", record: { key: 67, velocity: 0.8 } },
  ] }]);
  assert.equal(r.read?.state, undefined);
  const rows = format(r);
  assert.match(rows, /^tap {7}seq\.out\.played: 3 records by T=1\/2$/m);
  assert.match(rows, /^seq\.out\.played {2}T=1\/4 {2}\{"key":64,"velocity":0\.6\}$/m);
});

test("a tap of a value output is its value at the instant", async () => {
  const r = await chimeRead({ taps: ["low.out.pitch"], at: "1/4" });
  assert.deepEqual(r.read?.taps, [{ address: "low.out.pitch", kind: "value", value: 67 }]);
  assert.match(format(r), /^low\.out\.pitch {2}67$/m);
});

test("a family member is tapped by its address, and the records arrive in the held part's state", async () => {
  const r = await chimeRead({ state: "low", taps: ["peal.out.play.low.note"], at: "1/2" });
  assert.deepEqual(r.diagnostics, []);
  const [tap] = /** @type {any} */ (r.read?.taps);
  assert.deepEqual(tap.records.map((/** @type {any} */ x) => [x.T, x.record.pitch]), [["0", 60], ["1/4", 67], ["1/2", 60]]);
  assert.equal(stateOf(r, "low").state.notes, 3);
  assert.match(format(r), /^text {6}low\n {2}\| pitch 60\n {2}\| notes 3$/m);
});

test("an output that pushed nothing says so", async () => {
  const r = await duoRead({ taps: ["seq.out.played"], seconds: 0.5 }, { keys: [["keys.runtime.js", "events.played.push", "void"]] });
  assert.match(format(r), /^tap {7}seq\.out\.played: no records by T=1\/2$/m);
});

test("many records and long lists are cut in the rows, which say how many, and are whole in the data", async () => {
  const r = await duoRead({ taps: ["seq.out.played"], seconds: 60 });
  const [tap] = /** @type {any} */ (r.read?.taps);
  assert.equal(tap.records.length, 241);
  const rows = format(r);
  assert.equal(rows.split("\n").filter((l) => l.startsWith("seq.out.played  T=")).length, 200);
  assert.match(rows, /^seq\.out\.played {2}… 41 records between are not printed: --json has all, and --at <T> ends sooner$/m);
});

test("an instant past 4 s is played to when no length is given", async () => {
  const r = await duoRead({ state: "seq", at: 6 });
  assert.equal(r.played?.of, 6);
  assert.equal(r.read?.at, "6");
  assert.equal(stateOf(r, "seq").state.beat, 25);
});

test("what cannot be read is a BadRequest that lists what there is", async () => {
  /** @param {Parameters<typeof play>[1]} options @param {RegExp} message */
  const refused = (options, message) => assert.rejects(duoRead(options), (e) => e instanceof BadRequest && message.test(e.message) && e.remedy.length > 0, JSON.stringify(options));
  await refused({ state: "nobody" }, /no part "nobody": its parts are lead, seq/);
  await refused({ taps: ["nobody.out.played"] }, /no part "nobody": its parts are lead, seq/);
  await refused({ taps: ["seq.played"] }, /<part>\.out\.<output>/);
  await refused({ taps: ["seq.out.nothing"] }, /Event outputs are .*seq\.out\.played.*value outputs/);
  await refused({ taps: ["seq.out.played"], at: "x" }, /--at takes/);
  await refused({ taps: ["seq.out.played"], at: "1/0" }, /--at takes/);
  await refused({ state: true, at: 3, seconds: 2 }, /--at 3 is after the 2 s played/);
  await assert.rejects(chimeRead({ taps: ["peal.out.play"] }), (e) => e instanceof BadRequest && e.message.includes("peal.out.play.low.note"));
  await assert.rejects(chimeRead({ taps: ["peal.out.play.low.nothing"] }), (e) => e instanceof BadRequest && e.message.includes("peal.out.play.low.note"));
});

test("a composition with no clock is read at its instant at 0, and has no other", async () => {
  const source = await duo({ glue: GLUE.replace('workbench("duo")', 'workbench("duo").clock("none")') });
  for (const [name, path, from] of /** @type {const} */ ([["keys", "keys.runtime.js", "clock: () => ({ tick: 1 / 4 }),"], ["voice", "voice.runtime.js", "clock: () => ({ tick: 1 / 30 }),"]])) {
    source.packages[name] = await edit(source.packages[name], [[path, from, "clock: () => ({ demand: true }),"]]);
  }
  const opened = await open(source, ENV);
  const r = await play(opened, { state: "seq", taps: ["seq.out.played"] }, ENV);
  assert.equal(r.read?.at, "0");
  assert.equal(stateOf(r, "seq").state.beat, 1);
  assert.equal(/** @type {any} */ (r.read?.taps?.[0]).records.length, 1);
  await assert.rejects(play(opened, { state: true, at: 1 }, ENV), (e) => e instanceof BadRequest && /clock is "none"/.test(e.message));
});

test("a play cut by the guard is read where it stands, not run on to the instant asked", async () => {
  let frames = 0;
  const r = await duoRead({ state: "seq", at: 3, expired: () => ++frames > 30 });
  assert.equal(r.played?.cut, "wall_guard");
  assert.ok(r.read && r.read.at !== "3");
  assert.equal(r.read?.asked, "3");
  assert.match(format(r), /^read {6}at T=[\d/]+: every instant at or before it \(the play was cut before --at 3\)$/m);
});

test("a workbench that does not build is not read", async () => {
  const r = await duoRead({ state: true }, { glue: GLUE.replace("lead.in.note", "lead.in.nothing") });
  assert.equal(r.read, undefined);
  assert.equal(exitOf(r), 4);
});
