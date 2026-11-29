// @ts-nocheck: the definitions here are minimal and cast loosely.
// A package's image files (the package format draft's ruling of 2026-11-26, leaf hca0YM): loadPackage checks each image
// the Dialect names (K018 not a PNG, K019 a PNG whose size is not the image's), reading a PNG's width and height from
// its IHDR chunk. An image is the older picture path's (a Dialect's `images`), so this file goes with it; the rest of
// the data files are data.test.js's, on a Dialect that draws nothing.

import { test } from "node:test";
import assert from "node:assert/strict";
import { runInNewContext } from "node:vm";
import { defineDialect } from "../../define/index.js";
import { mazeGrammar } from "../../define/fixtures/seams-dialects.js";
import { drawnMazeDecl } from "../../draw/fixtures/draw-dialects.js";
import { DATA, files, load, codes } from "./data-helpers.js";
import { pngHeader } from "../fixtures/png.js";

/** The drawn maze with a sheet file, as one package's definitions. */
function defs() {
  const d = drawnMazeDecl();
  d.images.sheet.file = "art/sheet.png";
  d.files = { orders: { kind: "csv", path: "data/orders.csv", note: "one order a row" }, cfg: { kind: "json", path: "data/cfg.json", note: "the settings" } };
  const dialect = defineDialect(d);
  return { dialect, grammar: mazeGrammar(dialect) };
}
const PNG = { ...DATA, "art/sheet.png": pngHeader(16, 8) };

test("a package's image file loads by path as bytes with its size", async () => {
  const r = await load(await files({ data: PNG }), defs());
  assert.deepEqual(r.diagnostics, []);
  const img = r.data["art/sheet.png"];
  assert.equal(img.kind, "image");
  assert.equal(img.from, "images.sheet");
  assert.equal(img.width, 16);
  assert.equal(img.height, 8);
  assert.ok(img.bytes instanceof Uint8Array);
});

test("K018: an image file that is not a PNG", async () => {
  const one = async (/** @type {any} */ content) => load(await files({ data: { ...PNG, "art/sheet.png": content } }), defs());
  const notPng = await one("not a picture");
  assert.deepEqual(codes(notPng), ["K018"]);
  assert.match(notPng.diagnostics[0].message, /images\.sheet's file art\/sheet\.png is not a PNG/);
  assert.deepEqual(codes(await one(new Uint8Array([1, 2, 3]))), ["K018"]);
});

test("K019: a PNG whose pixel size is not the image's declared size", async () => {
  const r = await load(await files({ data: { ...PNG, "art/sheet.png": pngHeader(16, 16) } }), defs());
  assert.deepEqual(codes(r), ["K019"]);
  assert.match(r.diagnostics[0].message, /art\/sheet\.png is 16 by 16 pixels; images\.sheet declares size \[16, 8\] \(cells of 8 by 8\)/);
  assert.equal(r.diagnostics[0].file, "art/sheet.png");
});

test("a PNG held as bytes from another realm loads", async () => {
  const foreign = runInNewContext("new Uint8Array(33)");
  foreign.set(pngHeader(16, 8));
  const r = await load(await files({ data: { ...PNG, "art/sheet.png": foreign } }), defs());
  assert.deepEqual(r.diagnostics, []);
  assert.equal(r.data["art/sheet.png"].width, 16);
});
