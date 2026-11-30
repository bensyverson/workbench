import { test } from "node:test";
import assert from "node:assert/strict";
import { dialectError, RESERVED_LETTERS } from "../../define/codes.js";
import { PANEL_CODES } from "../codes.js";

test("the panel codes' letter is the kit's, so a Dialect's own check cannot take it", () => {
  for (const code of Object.keys(PANEL_CODES)) assert.ok(RESERVED_LETTERS.includes(code[0]), code);
  assert.throws(() => dialectError("check", "G001", "<message>", {}, []), /must be the Dialect's own letter/);
});
