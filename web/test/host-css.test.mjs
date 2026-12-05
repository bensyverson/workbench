// The editor's two layers must lay out every line alike, or the caret and selection drift from
// the painted text further down the file. No browser here: this pins the rules that keep the
// layers' fonts the same. Measured in WebKit (sleepy), a <code> left to the UA's bare
// `monospace` made each highlighted line about 20.4px tall against the textarea's 20px.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../host.css", import.meta.url), "utf8");

test("the highlight layer's code element inherits the layer's font, not the UA's monospace", () => {
  const rule = css.match(/\.wb-hl code\s*\{([^}]*)\}/);
  assert.ok(rule, "host.css has a .wb-hl code rule");
  assert.match(rule[1], /font:\s*inherit/);
});
