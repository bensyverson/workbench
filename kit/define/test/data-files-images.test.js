// A Dialect's image files (the package format draft's ruling of 2026-11-26, leaf hca0YM): an image's `file` is a file of
// kind image (J003), and `dataFiles(dialect)` lists it beside the `files`. An image is the older picture path's (a
// Dialect's `images`), so this file goes with it; the rest of the data files are data-files.test.js's.

import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, dataFiles, DefinitionError } from "../index.js";
import { drawnMazeDecl } from "../../draw/fixtures/draw-dialects.js";

/** @param {(d: Record<string, any>) => void} change */
function make(change) {
  const d = drawnMazeDecl();
  change(d);
  return defineDialect(/** @type {any} */ (d));
}
/** @param {(d: Record<string, any>) => void} change */
function refused(change) {
  try { make(change); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics.map((d) => ({ code: d.code, path: d.path.join("."), message: d.message, tip: d.tip }));
  }
}

test("a Dialect's data files include its images' files, each with its kind", () => {
  const dialect = make((d) => {
    d.files = { orders: { kind: "csv", path: "data/orders.csv", note: "one order a row" } };
    d.images.sheet.file = "art/sheet.png";
  });
  assert.deepEqual(dataFiles(dialect), [
    { path: "data/orders.csv", kind: "csv", from: "files.orders" },
    { path: "art/sheet.png", kind: "image", from: "images.sheet" },
  ]);
  // an image without a file is still a box with no pixels
  assert.deepEqual(dataFiles(make(() => {})), []);
});

test("J003: an image's file is a path to a PNG that is not a module", () => {
  const one = (/** @type {unknown} */ file) => refused((d) => { d.images.sheet.file = file; });
  assert.deepEqual(one(3).map((d) => d.code), ["J003"]);
  assert.deepEqual(one("art/sheet.js").map((d) => d.code), ["J003"]);
  assert.deepEqual(one("").map((d) => d.code), ["J003"]);
  // a file both a data file and an image's is declared twice
  assert.deepEqual(refused((d) => { d.images.sheet.file = "art/sheet.png"; d.files = { s: { kind: "text", path: "art/sheet.png", note: "n" } }; }).map((d) => d.code), ["D034"]);
});
