// checkTests and port families: a test names a member as `<port>.<member>`. Which members there are is the example's
// Program's, so checkTests judges the family and the record, and the run the member.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkTests } from "../index.js";
import { rack, sender } from "../../define/fixtures/families.js";

/** @param {Record<string, any>} more @param {any} [dialect] */
const check = (more, dialect = rack().dialect) => checkTests({ name: "rack", dialect, tests: [{ name: "t", example: "e.js", inputs: [], expect: [], ...more }], diagnostics: [] });

test("a member of a family is <port>.<member> in an in input and in an events expectation", () => {
  assert.deepEqual(check({ inputs: [{ T: 1, in: "cue.kick", value: {} }, { T: 2, in: "cue.any", value: { gain: 2 } }], expect: [{ events: "peak.kick", count: 0 }] }), []);
  // a `to` member is named by the input it goes to
  assert.deepEqual(check({ expect: [{ events: "send.low.ring", count: 0 }] }, sender().dialect), []);
});

test("a member's record is held to the family's seam (K021)", () => {
  const ds = check({ inputs: [{ T: 1, in: "cue.kick", value: { gain: "loud" } }] });
  assert.deepEqual(ds.map((d) => d.code), ["K021"]);
  assert.match(ds[0].message, /cue\.kick.*gain/);
});

test("a family without a member, a value family and a name that is no family are K020, and the message names the families", () => {
  for (const [more, re] of /** @type {Array<[Record<string, any>, RegExp]>} */ ([
    [{ expect: [{ events: "peak", count: 0 }] }, /its Event outputs: peak\.<member>/],
    [{ expect: [{ events: "nope.kick", count: 0 }] }, /its Event outputs: peak\.<member>/],
    [{ inputs: [{ T: 1, in: "level.kick", value: {} }] }, /its Event inputs: cue\.<member>/],
    [{ inputs: [{ T: 1, in: "cue", value: {} }] }, /its Event inputs: cue\.<member>/],
  ])) {
    const ds = check(more);
    assert.deepEqual(ds.map((d) => d.code), ["K020"], JSON.stringify(more));
    assert.match(ds[0].message, re);
  }
});
