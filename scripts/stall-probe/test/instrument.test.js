import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { PATCHES, patched } from "../instrument.js";
import { parseModule } from "../../../kit/parse/module.js";

const repo = new URL("../../../", import.meta.url);

test("every patch finds its one place in the kit as it stands", async () => {
  const paths = [...new Set(PATCHES.map((p) => p.file))];
  for (const path of paths) {
    const text = await readFile(new URL(path, repo), "utf8");
    assert.notEqual(patched(path, text), text, path);
  }
});

test("a patched module still parses", async () => {
  for (const path of new Set(PATCHES.map((p) => p.file))) {
    const text = patched(path, await readFile(new URL(path, repo), "utf8"));
    assert.doesNotThrow(() => parseModule(text), path);
  }
});

test("a patch whose place is gone, or is there twice, is refused", () => {
  const patch = { file: "a.js", find: "x();", with: "y();" };
  assert.throws(() => patched("a.js", "z();", [patch]), /a\.js.*0 times/);
  assert.throws(() => patched("a.js", "x();\nx();", [patch]), /a\.js.*2 times/);
  assert.equal(patched("a.js", "x();", [patch]), "y();");
});

test("a line patch wraps the whole line that holds the text", () => {
  const patch = { file: "a.js", line: "run(", span: "s" };
  assert.equal(patched("a.js", "one\n  if (a) run(b);\ntwo", [patch]), 'one\n  globalThis.__stall.span("s", () => { if (a) run(b); });\ntwo');
});

test("a line patch with a switch lets a counterfactual run leave the line out", () => {
  const patch = { file: "a.js", line: "run(", span: "s", off: "traces" };
  assert.equal(patched("a.js", "run();", [patch]), 'if (!globalThis.__stall.off("traces")) globalThis.__stall.span("s", () => { run(); });');
});

test("a file no patch names is left alone", () => {
  assert.equal(patched("b.js", "x();", [{ file: "a.js", find: "x();", with: "" }]), "x();");
});
