// Shared by the probes in this folder (leaf DhdhAm, project/2026-11-29-recursive-shape-draft.md).
// A lambda-free Dialect and a Grammar whose `tree` slot takes a box tree UNROLLED BY HAND to three levels:
// what an author can write today, standing in for the recursive shape the draft proposes.
import { defineDialect, defineGrammar, exact, name, ref, data, oneOf, listOf, enumOf } from "../../kit/define/index.js";

export const HERE = import.meta.url;

export const dialect = defineDialect({ name: "boxes", numberType: "f64", spaces: {}, targets: { js: { accepts: "*", compare: exact() } }, slots: {}, text: () => "" });

const size = data("number", { min: 0, max: 100 });
/** A leaf names a declared style; a branch holds a direction and its items. `items` stops at `depth`. */
const leaf = { style: ref("style"), size };
/** @param {number} depth @returns {unknown} */
const level = (depth) => (depth === 0 ? leaf : oneOf(leaf, { dir: enumOf(["row", "column"]), "size?": size, items: listOf(level(depth - 1)) }));

export const g = defineGrammar(dialect, { root: "doc", constructs: { doc: { opens: [name()], slots: {
  style: { kind: "decl", args: [name("style"), data({ ink: "string" })] },
  tree: { kind: "decl", args: [data(level(3))], once: true },
} } } });

// Plain JavaScript helpers that return the literal: the nested-call form, with no kit support.
export const row = (/** @type {unknown[]} */ ...items) => ({ dir: "row", items });
export const column = (/** @type {unknown[]} */ ...items) => ({ dir: "column", items });
export const box = (/** @type {string} */ style, /** @type {number} */ size) => ({ style, size });

// The same tree under a named shape (the Grammar's `shapes`, built by leaf jA3o7s): `node` holds a list of itself, so
// nothing is unrolled. `gd` is the same Grammar with `depth: 3` on the shape.
/** @param {unknown} node */
const named = (node) => defineGrammar(dialect, { root: "doc", shapes: { node }, constructs: { doc: { opens: [name()], slots: {
  style: { kind: "decl", args: [name("style"), data({ ink: "string" })] },
  tree: { kind: "decl", args: [data("node")], once: true },
} } } });
const node = oneOf(leaf, { dir: enumOf(["row", "column"]), "size?": size, items: listOf("node") });
export const gn = named(node);
export const gd = named(data(node, { depth: 3 }));
