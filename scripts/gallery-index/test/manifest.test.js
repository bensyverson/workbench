// The real manifest, `examples/gallery/gallery.json`: every entry points at files that exist, and the README lists it.
// (The artifact URL is not checked here: an entry is added before its page is published, and `build.js` refuses it until then.)
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../..");
/** @type {{name: string, title: string, about: string, path: string, artifact: string}[]} */
const entries = JSON.parse(readFileSync(join(root, "examples/gallery/gallery.json"), "utf8"));
const readme = readFileSync(join(root, "examples/gallery/README.md"), "utf8");

test("every gallery entry names a Bench file and a headless screenshot that exist", () => {
  for (const e of entries) {
    assert.ok(existsSync(join(root, e.path)), `${e.name}: ${e.path}`);
    assert.ok(existsSync(join(root, "examples/gallery/shots", `${e.name}.png`)), `${e.name}: shots/${e.name}.png`);
  }
});

test("the README table has a row for every gallery entry", () => {
  for (const e of entries) assert.ok(readme.includes(`| \`${e.name}\` |`), `${e.name} has no row in examples/gallery/README.md`);
});

test("the photo filter is in the gallery: a non-game entry over a person's own picture", () => {
  const e = entries.find((x) => x.name === "photo-filter");
  assert.ok(e, "no photo-filter entry");
  assert.equal(e.path, "examples/photo-filter/photo.bench");
});

test("the survey and the two cameras are gallery entries over their Bench workbench files", () => {
  for (const [name, path] of [
    ["survey", "examples/survey/survey.bench"],
    ["virtual-camera", "examples/virtual-camera/virtual-camera.bench"],
    ["designed-camera", "examples/designed-camera/designed-camera.bench"],
  ]) {
    assert.equal(entries.find((e) => e.name === name)?.path, path, name);
  }
});
