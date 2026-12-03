// A locked page takes no input, so over a layout of views the one gesture covers the whole layout: a small button in
// the middle read as part of a panel, and every click elsewhere did nothing.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../host.css", import.meta.url), "utf8");

test("over a layout, Click to start covers all of it, above the views", () => {
  const rule = /\n\.viewcol \.lock \{([^}]*)\}/.exec(css)?.[1] ?? "";
  assert.match(rule, /width: 100%/);
  assert.match(rule, /height: 100%/);
  assert.match(rule, /z-index: \d+/);
  assert.match(rule, /background: color-mix/);
});

