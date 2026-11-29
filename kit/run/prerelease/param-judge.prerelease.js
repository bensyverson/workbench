// @ts-nocheck: the fixture Grammars are built at run time, so their builder chains are untyped.
// The long form of test/param-judge-sweep.test.js's sweep (issue 8hm9AK): 600 seeded walks of 24 calls on each of a
// tick clock, display frames and a composition with no param wire. Each build-time edit the run refuses as it is
// logged is checked against a run restarted from the log with the edit in it, and after every call the log replays
// to the same hashes, build events, diagnostics, params and state.
import { test } from "node:test";
import assert from "node:assert/strict";
import { walk } from "../test/param-judge-walk.js";

for (const clock of ["tick", "frame", "alone"]) {
  test(`a build-time edit is judged when it is logged only when the log would apply it under what stands then: 600 walks, ${clock}`, () => {
    const counts = { refused: 0, taken: 0 };
    for (let seed = 1001; seed <= 1600; seed++) { const c = walk(clock, seed, 24); counts.refused += c.refused; counts.taken += c.taken; }
    assert.ok(counts.refused > 500 && counts.taken > 2000, JSON.stringify(counts));
  });
}
