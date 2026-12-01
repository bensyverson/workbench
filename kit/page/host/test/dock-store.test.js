// @ts-nocheck: stand-in storages, which TypeScript cannot follow here.
// The dock's storage (dock-store.js): a layout kept and read back, and every way a frame can refuse storage survived.
import { test } from "node:test";
import assert from "node:assert/strict";
import { safeStorage, readStored, writeStored, clearStored, loadLayout } from "../dock-store.js";
import { layoutOf, tile, split, normalize, tilesOf } from "../dock-model.js";

const KNOWN = ["a", "b", "c"];
const memory = () => { const m = new Map(); return { m, getItem: (k) => m.get(k) ?? null, setItem: (k, v) => { m.set(k, String(v)); }, removeItem: (k) => { m.delete(k); } }; };
const refusing = () => { const boom = () => { throw new DOMException("denied", "SecurityError"); }; return { getItem: boom, setItem: boom, removeItem: boom }; };
const fallback = normalize(layoutOf(split("row", [tile(["a"]), tile(["b", "c"])], [0.5, 0.5])), KNOWN);

test("a layout written is the layout read back", () => {
  const s = memory();
  const mine = normalize(layoutOf(tile(["c", "a"]), ["b"]), KNOWN);
  assert.equal(writeStored(s, "k", mine), true);
  assert.deepEqual(loadLayout(s, "k", KNOWN, fallback), mine);
});

test("nothing stored, or garbage stored, gives the fallback", () => {
  const s = memory();
  assert.deepEqual(tilesOf(loadLayout(s, "k", KNOWN, fallback)).map((t) => t.views.join("+")), ["a", "b+c"]);
  s.setItem("k", "{not json");
  assert.deepEqual(tilesOf(loadLayout(s, "k", KNOWN, fallback)).map((t) => t.views.join("+")), ["a", "b+c"]);
});

test("a storage that throws at every call is survived: nothing is kept, nothing is read", () => {
  const s = refusing();
  assert.equal(writeStored(s, "k", fallback), false);
  assert.equal(readStored(s, "k"), null);
  assert.doesNotThrow(() => clearStored(s, "k"));
  assert.deepEqual(loadLayout(s, "k", KNOWN, fallback), fallback);
});

test("no storage at all is survived", () => {
  assert.equal(writeStored(null, "k", fallback), false);
  assert.equal(readStored(null, "k"), null);
  assert.doesNotThrow(() => clearStored(null, "k"));
});

test("a storage that is full (setItem throws a QuotaExceededError) is survived", () => {
  const s = memory();
  s.setItem = () => { throw new DOMException("full", "QuotaExceededError"); };
  assert.equal(writeStored(s, "k", fallback), false);
});

test("clearStored removes the arrangement", () => {
  const s = memory();
  writeStored(s, "k", fallback);
  clearStored(s, "k");
  assert.equal(s.getItem("k"), null);
});

test("safeStorage is the scope's localStorage; null where the access throws or there is none", () => {
  const s = memory();
  assert.equal(safeStorage({ localStorage: s }), s);
  assert.equal(safeStorage({}), null);
  assert.equal(safeStorage({ localStorage: null }), null);
  assert.equal(safeStorage({ get localStorage() { throw new DOMException("denied", "SecurityError"); } }), null);
});
