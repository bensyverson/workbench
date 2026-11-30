import { test } from "node:test";
import assert from "node:assert/strict";
import { readRows } from "../read-rows.js";

test("a list of plain items is one field when it fits a row, and is walked by index when it does not", () => {
  const rows = readRows({ at: "0", state: [{ part: "p", state: { few: [1, 2], many: ["x".repeat(150), "y".repeat(150)], long: "z".repeat(300) }, text: null, stopped: null }] });
  const found = rows.join("\n");
  assert.match(found, /^p\.few +\[1,2\]$/m);
  assert.match(found, /^p\.many\[1\] +"y{150}"$/m);
  assert.match(found, /^p\.long +"z+… \(302 characters: --json has all\)$/m);
});
