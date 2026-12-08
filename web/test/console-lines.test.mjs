// web/relay.js (tellConsole) prints a finding's line (made by the editor core) to the browser console by severity: an error
// as console.error, a warning as console.warn and a note, which is information, as console.info.
import { test } from "node:test";
import assert from "node:assert/strict";
import { SEVERITY } from "../abi.js";
import { tellConsole } from "../relay.js";

function fake() {
  const log = [];
  return {
    log,
    error: (l) => log.push(["error", l]),
    warn: (l) => log.push(["warn", l]),
    info: (l) => log.push(["info", l]),
    log_: null,
  };
}

test("each severity goes to its console method, the line passed as it came", () => {
  const c = fake();
  tellConsole(SEVERITY.ERROR, "a.bench 1:1 E005 error: x", c);
  tellConsole(SEVERITY.WARNING, "a.bench 2:1 W001 warning: y", c);
  tellConsole(SEVERITY.NOTE, "a.bench 3:1 WB007 note: z", c);
  assert.deepEqual(c.log, [
    ["error", "a.bench 1:1 E005 error: x"],
    ["warn", "a.bench 2:1 W001 warning: y"],
    ["info", "a.bench 3:1 WB007 note: z"],
  ]);
});

test("a severity the page does not know is information, not an error", () => {
  const c = fake();
  tellConsole(99, "line", c);
  assert.deepEqual(c.log, [["info", "line"]]);
});
