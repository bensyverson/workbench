// What scripts/theme-contrast measures, and how its run ends: a composition that could not be measured fails it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { compositions, exitCode } from "../compositions.js";

const listed = [
  { name: "ledger", path: "examples/ledger" },
  { name: "ledger-year", path: "examples/ledger", preset: "ledger/examples/year.js" },
  { name: "atlas-city", path: "examples/gallery/atlas/atlas", preset: "atlas/examples/city.js" },
];

test("one composition per folder of views: the gallery's entries, then each other gallery folder with a workbench file", () => {
  const found = compositions(listed, ["atlas", "rail", "notes"], (path) => path !== "examples/gallery/notes");
  assert.deepEqual(found, [
    { name: "ledger", query: "?workbench=/examples/ledger/workbench.js" },
    { name: "atlas-city", query: "?packages=/examples/gallery/atlas/atlas/&preset=atlas/examples/city.js" },
    { name: "rail", query: "?workbench=/examples/gallery/rail/workbench.js" },
  ], "atlas's package is shown alone by an entry, so its folder is not measured again");
});

test("a folder only named like the start of a listed one is its own", () => {
  const found = compositions(listed, ["atl"], () => true);
  assert.equal(found.at(-1)?.name, "atl");
});

test("a run in which a composition could not be measured fails; findings alone do not", () => {
  assert.equal(exitCode([{ name: "a", theme: "dark", views: 3, host: 1 }]), 0);
  assert.equal(exitCode([{ name: "a", theme: "dark", views: 0, host: 0 }, { name: "b", theme: "dark", error: "no page" }]), 1);
  assert.equal(exitCode([]), 1, "nothing measured is no measurement");
});
