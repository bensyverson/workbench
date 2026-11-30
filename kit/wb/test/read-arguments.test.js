// A bad `--tap` or `--at` is a BadRequest, never a fault of wb's own: names every object has are no outputs, and an
// instant is one a run can take.

import { test } from "node:test";
import assert from "node:assert/strict";
import { open, play, BadRequest } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { duo } from "../../../scripts/wb/test/fixture.js";

/** @param {Parameters<typeof play>[1]} options */
const duoRead = async (options) => play(await open(await duo(), ENV), options, ENV);

for (const [name, options, message] of /** @type {Array<[string, Parameters<typeof play>[1], RegExp]>} */ ([
  ["--tap of constructor", { taps: ["seq.out.constructor"] }, /Event outputs are/],
  ["--tap of __proto__", { taps: ["seq.out.__proto__"] }, /Event outputs are/],
  ["--at with a padded denominator", { state: true, at: "1/04" }, /--at takes/],
  ["--at with a numerator past any number", { state: true, at: `${"9".repeat(400)}/1` }, /--at takes/],
  ["--at with a denominator past any number", { state: true, at: `1/${"9".repeat(400)}` }, /--at takes/],
  ["--at of seconds past any number", { state: true, at: "9".repeat(400) }, /--at takes/],
])) {
  test(`${name} is a BadRequest`, async () => {
    // the guard ends a play that was wrongly begun
    let frames = 0;
    await assert.rejects(duoRead({ ...options, expired: () => ++frames > 30 }), (e) => e instanceof BadRequest && message.test(e.message));
  });
}
