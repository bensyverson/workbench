// A design change sent to a play (`--input`): a param, a Control with `to`, an argument. On a kiln's firing schedule,
// which is not a game; the gallery's type face and lens bench are in prerelease/edits.prerelease.js.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, show, formatShow, exitOf, format, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { kiln, GLUE } from "../../../scripts/wb/test/kiln-fixture.js";

/** @param {Parameters<typeof play>[1]} options @param {Parameters<typeof kiln>[0]} [change] */
const fire = async (options, change) => play(await open(await kiln(change), ENV), { seconds: 1, ...options }, ENV);

/** @param {Awaited<ReturnType<typeof play>>} r @returns {any} */
const stateOf = (r) => /** @type {any} */ (r.read?.state?.[0]).state;
/** @param {Promise<unknown>} playing @param {RegExp} message @param {RegExp} remedy @returns {Promise<string>} the remedy */
async function refused(playing, message, remedy) {
  let said = "";
  await assert.rejects(playing, (/** @type {any} */ e) => {
    assert.ok(e instanceof BadRequest, String(e));
    assert.match(e.message, message);
    assert.match(e.remedy, remedy);
    said = e.remedy;
    return true;
  });
  return said;
}

/** The flag a remedy writes out, to follow it literally. @param {string} remedy */
const flagIn = (remedy) => /** @type {RegExpExecArray} */ (/--input '([^']+)'/.exec(remedy))[1];

test("a param is set at its stamp, and every kind of value", async () => {
  const inputs = ["1/2:k.param.ramp=6", '1/2:k.param.fuel="wood"', "1/2:k.param.vent=true"];
  const before = stateOf(await fire({ state: true, inputs, at: "1/4" }));
  assert.deepEqual([before.ramp, before.fuel, before.vent], [2, "gas", false]);
  const r = await fire({ state: true, inputs });
  const after = stateOf(r);
  assert.deepEqual([after.ramp, after.fuel, after.vent], [6, "wood", true]);
  assert.equal(r.played?.inputs, 3);
  assert.equal(exitOf(r), 0, format(r));
});

for (const [spec, message, remedy] of /** @type {Array<[string, RegExp, RegExp]>} */ ([
  ["0:k.param.ramps=3", /part k has no param "ramps" \(its params: ramp, fuel, vent\).*Did you mean 'ramp'\?/, /name one of k\.param\.ramp/],
  ["0:k.param.ramp=9", /inside 1\.\.8, not 9/, /from 1 to 8.*0:k\.param\.ramp=8/],
  ["0:k.param.ramp=0", /inside 1\.\.8, not 0/, /0:k\.param\.ramp=1'/],
  ['0:k.param.ramp="fast"', /is a number param, not a string/, /0:k\.param\.ramp=2/],
  ['0:k.param.ramp={"value":3}', /is a number param, not an object/, /the value itself.*0:k\.param\.ramp=3/],
  ['0:k.param.fuel="oil"', /takes one of "gas", "wood", not "oil"/, /"gas", "wood".*0:k\.param\.fuel="gas"/],
  ["0:k.param.vent=1", /is a boolean param, not a number/, /true or false/],
  ["0:k.param.ramp=fast", /not JSON/, /0:k\.param\.ramp=<value>/],
  ["0:k.ramp=3", /Did you mean 'k\.in\.ramp' or 'k\.param\.ramp'\?/, /k\.param\.<name>/],
  ["0:k.fuel=3", /Did you mean 'k\.param\.fuel'\?/, /k\.param\.<name>/],
  ["0:kil.param.ramp=3", /no part "kil".*Did you mean 'k'\?|no part "kil": its parts are k/, /name one of k/],
  ["0:page.param.ramp=3", /a page Control is page\.out\.<control>/, /page\.out/],
])) {
  test(`--input ${spec} is refused with what is wrong and how to fix it`, async () => {
    await refused(fire({ inputs: [spec] }), message, remedy);
  });
}

test("what a param refusal writes out can be sent", async () => {
  for (const spec of ["0:k.param.ramp=9", '0:k.param.ramp="fast"', '0:k.param.fuel="oil"']) {
    const remedy = await refused(fire({ inputs: [spec] }), /./, /--input/);
    assert.equal(exitOf(await fire({ inputs: [flagIn(remedy)] })), 0, remedy);
  }
});

test("a param a wire sets is refused, and without the wire it is set", async () => {
  const glue = `import { workbench } from "kit/workbench";
import { kiln } from "kiln";

export default () => {
  const k = kiln("k").param("ramp", { value: 2, min: 1, max: 8 }).stage({ deg: 3 });
  const j = kiln("j").stage({ deg: 4 });
  return workbench("firing").part(k).part(j).wire(j.out.hot, k.param.ramp).show(k);
};
`;
  await refused(fire({ inputs: ["0:k.param.ramp=3"] }, { glue }), /a wire sets k\.param\.ramp \(from j\.out\.hot\)/, /\.wire\(j\.out\.hot, k\.param\.ramp\)/);
  const free = glue.replace(".wire(j.out.hot, k.param.ramp)", "");
  assert.equal(stateOf(await fire({ state: "k", inputs: ["0:k.param.ramp=3"] }, { glue: free })).ramp, 3);
});

test("a Control with `to` and no input sets its param, rounded to its step, as its release does", async () => {
  const r = await fire({ state: true, inputs: ['0:page.out.k.rate={"value":3.3}'] });
  assert.equal(stateOf(r).ramp, 3.5);
  assert.equal(r.played?.inputs, 1);
});

test("a Control with `to` that has an input plays the input and sets the param", async () => {
  const state = stateOf(await fire({ state: true, inputs: ['0:page.out.k.ramp={"value":5}'] }));
  assert.deepEqual([state.heard, state.ramp], [5, 5]);
});

test("a Control's record its param does not take is refused, naming the param's range", async () => {
  await refused(fire({ inputs: ['0:page.out.k.rate={"value":9}'] }), /writes param\.ramp.*inside 1\.\.8, not 9/, /0:page\.out\.k\.rate=\{"value":8\}/);
  await refused(fire({ inputs: ['0:page.out.k.ramp={"value":9}'] }), /inside 1\.\.8, not 9/, /0:page\.out\.k\.ramp=\{"value":8\}/);
  await refused(fire({ inputs: ['0:page.out.k.rate={"value":11}'] }), /above the maximum 10/, /seam/);
  await refused(fire({ inputs: ["0:page.out.k.rate=3"] }), /page\.out\.k\.rate/, /0:page\.out\.k\.rate=\{"value":3\}/);
});

test("a Control with `to` named without its part says its whole name", async () => {
  await refused(fire({ inputs: ['0:page.out.rate={"value":3}'] }), /no page Control "rate"/, /page\.out\.k\.rate/);
});

test("an argument is edited at its stamp, edits of one part adding up, by address or by a Control", async () => {
  const inputs = ["1/4:k.arg.k.stage#0:0.deg=500", "1/2:k.arg.k.stage#1:0.deg=600"];
  assert.equal(stateOf(await fire({ state: true, inputs, at: "1/8" })).total, 300);
  assert.equal(stateOf(await fire({ state: true, inputs, at: "3/8" })).total, 700);
  const r = await fire({ state: true, inputs });
  assert.equal(stateOf(r).total, 1100);
  assert.equal(r.played?.inputs, 2);
  assert.equal(exitOf(r), 0, format(r));
  // given out of order, they still add up in stamp order
  assert.equal(stateOf(await fire({ state: true, inputs: [...inputs].reverse(), at: "3/8" })).total, 700);
  assert.equal(stateOf(await fire({ state: true, inputs: ['0:page.out.k.first={"value":900}'] })).total, 1100);
});

test("an argument edit and a param set in one play both hold", async () => {
  const state = stateOf(await fire({ state: true, inputs: ["1/4:k.param.ramp=3", "1/2:k.arg.k.stage#0:0.deg=50"] }));
  assert.deepEqual([state.ramp, state.total], [3, 250]);
});

for (const [spec, message, remedy] of /** @type {Array<[string, RegExp, RegExp]>} */ ([
  ["0:k.arg.k.stage#5:0.deg=5", /no call of part k's Program is at arg\.k\.stage#5:0\.deg/, /k\.arg\.<tag>\.<slot>#<n>:<i>\.<path>/],
  ["0:k.arg.stage.deg=5", /no call of part k's Program/, /k\.arg\.<tag>/],
  ['0:k.arg.k.stage#0:0.deg="hot"', /is a number, and the value "hot" is not/, /0:k\.arg\.k\.stage#0:0\.deg=100/],
  ["0:k.arg.k.stage#0:0.deg=2000", /2000 is above the maximum 1300/, /0:k\.arg\.k\.stage#0:0\.deg=1300/],
  ["0:k.arg.k.stage#0:0.deg=-1", /-1 is below the minimum 0/, /0:k\.arg\.k\.stage#0:0\.deg=0'/],
  ["0:k.arg.k.stage#0:0.deg=1.5", /1\.5 is not a whole number/, /0:k\.arg\.k\.stage#0:0\.deg=2'/],
  ["0:k.arg.k.stage#0:0=5", /is `\{ deg: 100 \}`|a literal/, /./],
])) {
  test(`--input ${spec} is refused with what is wrong and how to fix it`, async () => {
    await refused(fire({ inputs: [spec] }), message, remedy);
  });
}

test("an argument edit that changes a param's declaration wins over a value set before, as the page's write does", async () => {
  const ramp = async (/** @type {string[]} */ inputs) => stateOf(await fire({ state: true, inputs })).ramp;
  // the declared value changed: it is what holds
  assert.equal(await ramp(["1/4:k.param.ramp=6", "1/2:k.arg.k.param#0:1.value=3"]), 3);
  // the declared range no longer takes the value set: the declared value holds
  assert.equal(await ramp(["1/4:k.param.ramp=6", "1/2:k.arg.k.param#0:1.max=3"]), 2);
  // written in another order, the stamps still say which came first
  assert.equal(await ramp(["1/2:k.arg.k.param#0:1.value=3", "1/4:k.param.ramp=6"]), 3);
  // a set value the declaration still takes stays, through an edit elsewhere or of its range; one set after the edit holds
  assert.equal(await ramp(["1/4:k.param.ramp=6", "1/2:k.arg.k.stage#0:0.deg=50"]), 6);
  assert.equal(await ramp(["1/4:k.param.ramp=6", "1/2:k.arg.k.param#0:1.max=7"]), 6);
  assert.equal(await ramp(["1/4:k.arg.k.param#0:1.value=3", "1/2:k.param.ramp=6"]), 6);
});

test("a remedy never writes out a flag a shell or the run cannot take", async () => {
  const open = GLUE.replace("value: 2, min: 1, max: 8", "value: 2, min: 1").replace('value: "gas", options: ["gas", "wood"]', 'value: "o\'wood", options: ["o\'wood"]');
  for (const spec of ["0:k.param.ramp=1e999", "0:k.param.fuel=3"]) {
    const remedy = await refused(fire({ inputs: [spec] }, { glue: open }), /./, /--input '[^']+'$/);
    assert.equal(exitOf(await fire({ inputs: [flagIn(remedy)] }, { glue: open })), 0, remedy);
  }
  const bare = await refused(fire({ inputs: ["0:page.out.k.rate=null"] }), /page\.out\.k\.rate/, /seam/);
  assert.doesNotMatch(bare, /"value":null/);
});

test("an argument edit is judged under the params in force at its stamp", async () => {
  const hot = GLUE.replace('value: 2, min: 1', "value: 5, min: 1");
  await refused(fire({ inputs: ["0:k.arg.k.stage#0:0.deg=1200"] }, { glue: hot }), /does not start/, /./);
  const cooled = await fire({ state: true, inputs: ["1/4:k.param.ramp=2", "1/2:k.arg.k.stage#0:0.deg=1200"] }, { glue: hot });
  assert.deepEqual([stateOf(cooled).total, exitOf(cooled)], [1400, 0], format(cooled));
  await refused(fire({ inputs: ["1/4:k.param.ramp=6", "1/2:k.arg.k.stage#0:0.deg=1200"] }), /does not start/, /./);
  // the stamps, not the order of the flags, say what came before
  await refused(fire({ inputs: ["1/2:k.arg.k.stage#0:0.deg=1200", "1/4:k.param.ramp=6"] }), /does not start/, /./);
});

test("a param is judged under the declaration in force at its stamp", async () => {
  const wider = await fire({ state: true, inputs: ["1/4:k.arg.k.param#0:1.max=20", "1/2:k.param.ramp=15"] });
  assert.deepEqual([stateOf(wider).ramp, exitOf(wider)], [15, 0], format(wider));
  const narrower = "1/4:k.arg.k.param#0:1.max=3";
  const remedy = await refused(fire({ inputs: [narrower, "1/2:k.param.ramp=6"] }), /inside 1\.\.3, not 6/, /from 1 to 3.*1\/2:k\.param\.ramp=3/);
  assert.equal(exitOf(await fire({ inputs: [narrower, flagIn(remedy)] })), 0, remedy);
  await refused(fire({ inputs: [narrower, '1/2:page.out.k.rate={"value":6}'] }), /inside 1\.\.3, not 6/, /./);
  // before the edit, the declaration is the file's own
  await refused(fire({ inputs: ["1/8:k.param.ramp=15", "1/4:k.arg.k.param#0:1.max=20"] }), /inside 1\.\.8, not 15/, /./);
});

test("an address an earlier argument edit makes can be edited, and one it removes cannot", async () => {
  const glue = GLUE.replace(".stage({ deg: 200 })", ".stage({ deg: 200 }).curve([1, 2])");
  const longer = ["1/4:k.arg.k.curve#0:0=[1,2,3]", "1/2:k.arg.k.curve#0:0[2]=9"];
  const r = await fire({ state: true, inputs: longer }, { glue });
  assert.deepEqual([stateOf(r).total, exitOf(r)], [312, 0], format(r));
  await refused(fire({ inputs: ["1/4:k.arg.k.curve#0:0=[7]", "1/2:k.arg.k.curve#0:0[1]=9"] }, { glue }), /no call of part k's Program is at arg\.k\.curve#0:0\[1\]/, /./);
  // the whole list written again replaces what was written inside it
  assert.equal(stateOf(await fire({ state: true, inputs: [...longer, "3/4:k.arg.k.curve#0:0=[7]"] }, { glue })).total, 307);
  await refused(fire({ inputs: ["1/4:k.arg.k.curve#0:0=[1,2,3]", '1/2:k.arg.k.curve#0:0[2]="x"'] }, { glue }), /./, /./);
});

test("a param a wire has set by then is what an argument edit is judged under", async () => {
  const glue = `import { workbench } from "kit/workbench";
import { kiln } from "kiln";

export default () => {
  const k = kiln("k").param("ramp", { value: 2, min: 1, max: 8 }).stage({ deg: 3 });
  const j = kiln("j").stage({ deg: 6 });
  return workbench("firing").part(k).part(j).wire(j.out.hot, k.param.ramp).show(k);
};
`;
  await refused(fire({ inputs: ["1/2:k.arg.k.stage#0:0.deg=1200"] }, { glue }), /does not start/, /./);
  const cooled = await fire({ state: "k", inputs: ["1/4:j.arg.j.stage#0:0.deg=3", "1/2:k.arg.k.stage#0:0.deg=1200"] }, { glue });
  assert.deepEqual([stateOf(cooled).total, exitOf(cooled)], [1200, 0], format(cooled));
});

test("an argument the page cannot write is refused, by address and by its Control", async () => {
  const glue = `import { workbench } from "kit/workbench";
import { kiln } from "kiln";

export default () => {
  let k = kiln("k").param("ramp", { value: 2, min: 1, max: 8 });
  for (const deg of [1, 2]) k = k.stage({ deg });
  return workbench("firing").part(k).show(k);
};
`;
  await refused(fire({ inputs: ["0:k.arg.k.stage#0:0.deg=5"] }, { glue }), /runs 2 times/, /literal/);
  await refused(fire({ inputs: ['0:page.out.k.first={"value":5}'] }, { glue }), /cannot write.*arg\.k\.stage#0:0\.deg.*runs 2 times/, /literal/);
});

test("show gives the address of a Control with `to`, and what it writes", async () => {
  const text = formatShow(await show(await kiln(), ENV));
  assert.match(text, /^control +page\.out\.k\.rate +number, k's rate, writes k\.param\.ramp$/m);
  assert.match(text, /^control +page\.out\.k\.ramp +number, k's ramp, writes k\.param\.ramp$/m);
  assert.match(text, /^control +page\.out\.k\.first +number, k's first, writes k\.arg\.k\.stage#0:0\.deg$/m);
});

const DIALS = `    dial: { kind: "number", min: 0, max: 1300, value: 100, each: (record) => record.stage.map((_, i) => ({ key: "s" + i, to: "arg.k.stage#" + i + ":0.deg" })) },
    mark: { kind: "number", min: 0, max: 1, value: 0, each: () => [{ key: "a" }, { key: "b" }] },
`;

test("show gives each key of a keyed Control, and what the key's release writes", async () => {
  const text = formatShow(await show(await kiln({ controls: DIALS }), ENV));
  assert.match(text, /^control +page\.out\.k\.dial +number, k's dial, keyed\n +key +"s0" +writes k\.arg\.k\.stage#0:0\.deg\n +key +"s1" +writes k\.arg\.k\.stage#1:0\.deg$/m);
  assert.equal(stateOf(await fire({ state: true, inputs: ['0:page.out.k.dial={"key":"s1","value":5}'] }, { controls: DIALS })).total, 105);
});

test("a wall guard that fires while the judging run is taken to a stamp says so, and refuses nothing for what had not happened yet", async () => {
  const glue = `import { workbench } from "kit/workbench";
import { kiln } from "kiln";

export default () => {
  const k = kiln("k").param("ramp", { value: 5, min: 1, max: 8 }).stage({ deg: 3 });
  const j = kiln("j").stage({ deg: 3 });
  return workbench("firing").part(k).part(j).wire(j.out.hot, k.param.ramp).show(k);
};
`;
  // the wire cools the ramp from 5 to 3 before the stamp, so the edit is one the page takes
  const inputs = ["1/2:k.arg.k.stage#0:0.deg=1200"];
  assert.equal(stateOf(await fire({ state: "k", inputs }, { glue })).total, 1200);
  await refused(fire({ inputs, expired: () => true }, { glue }), /wall guard.*not judged/, /earlier <T>.*--wall-guard/);
});

test("a whole object argument refused says which field to write, and the flag it writes out is taken", async () => {
  const remedy = await refused(fire({ inputs: ['1/4:k.arg.k.stage#0:0={"deg":5}'] }), /stage#0:0/, /one field.*k\.arg\.k\.stage#0:0\.deg/);
  assert.equal(flagIn(remedy), "1/4:k.arg.k.stage#0:0.deg=5");
  assert.equal(stateOf(await fire({ state: true, inputs: [flagIn(remedy)] })).total, 205);
});
