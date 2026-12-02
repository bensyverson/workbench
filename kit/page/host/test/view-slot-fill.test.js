// Leaf I60Amu: an unframed view has its whole cell (kit/API.md, "The host sizes a view"). The slot is the cell's height,
// but <wb-view> is `display: block` with no height of its own, so a root with `height: 100%` collapsed (playground
// report G3). The page's stylesheet gives the element in any view's slot the slot's whole size, framed or not; a
// generated view's slot keeps its own padding and height. A browser lays this out; here the rule is read from the sheet.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const CSS = readFileSync(new URL("../host.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const RULES = [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selectors, body]) => ({ selectors: selectors.split(",").map((s) => s.trim()), body }));
/** The rules that size the element in a view slot to the slot (width and height 100%). */
const fills = RULES.filter((r) => /display:\s*block/.test(r.body) && /width:\s*100%/.test(r.body) && /height:\s*100%/.test(r.body));

test("the element in an unframed view's slot fills the slot, so a root with height: 100% has its cell's height", () => {
  assert.ok(fills.some((r) => r.selectors.includes(".view-slot:not(.framed):not(.generated) > :not(pre)")), "unframed slot's child");
});

test("a framed view's element and a stacked layer's still fill their slots, and a generated view's slot is not forced", () => {
  assert.ok(fills.some((r) => r.selectors.includes(".view-slot.framed > :not(pre)")), "framed slot's child");
  assert.ok(fills.some((r) => r.selectors.includes(".view-layer > .view-slot > :not(pre)")), "a stack layer's child");
  assert.ok(!fills.some((r) => r.selectors.some((s) => /generated\s*>/.test(s) && !/:not\(\.generated\)/.test(s))), "no rule fills a generated slot's child");
});
