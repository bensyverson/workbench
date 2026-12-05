// A diagnostic's code word carries its letter, so a warning (W001) is not read as an error (A001).
import { test } from "node:test";
import assert from "node:assert/strict";
import { codeText } from "../abi.js";

const word = (letter, n) => (letter.charCodeAt(0) << 24) | n;

test("the code word reads back as the code was written", () => {
  assert.equal(codeText(word("W", 1)), "W001");
  assert.equal(codeText(word("A", 1)), "A001");
  assert.equal(codeText(word("E", 12)), "E012");
  assert.equal(codeText(0), "");
});
