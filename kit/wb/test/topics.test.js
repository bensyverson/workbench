import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { helpFor } from "../topics.js";
import { PARSE_CODES } from "../../parse/codes.js";

test("an S number two modules use says both meanings", () => {
  const text = String(helpFor("S102"));
  assert.match(text, /said by kit\/parse/);
  assert.match(text, /said by kit\/workbench/);
});

test("the parser's codes are those its README lists, and each has help", () => {
  const listed = [...readFileSync(new URL("../../parse/README.md", import.meta.url), "utf8").matchAll(/^\| ([PS]\d{3}) \|/gm)].map((m) => m[1]);
  assert.deepEqual(Object.keys(PARSE_CODES), listed);
  for (const code of listed) assert.ok(helpFor(code)?.includes(code), code);
});

test("S301, which kit/define says of any Program that holds Programs, has help", () => {
  assert.match(String(helpFor("S301")), /handle read as a value/i);
});
