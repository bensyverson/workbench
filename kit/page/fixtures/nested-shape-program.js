// A Grammar whose one slot takes a tree under a named shape (kit/define's `shapes`), so a Program text can write the
// tree as a nested literal and write-back can be shown to reach a number inside it. Its language is a shelf of
// crates, not a workbench's. Beside test/, since every file under a test/ folder runs as a test.

import { defineDialect, defineGrammar, name, ref, data, listOf } from "../../define/index.js";

/** `.label(<name>, { text })` declares a label; `.stock(<crate>)` takes the tree, a crate holding crates. */
export const g = defineGrammar(defineDialect({ name: "shelf" }), {
  root: "shelf",
  shapes: { crate: { weight: data("number", { min: 0, max: 500 }), "label?": ref("label"), "holds?": listOf("crate") } },
  constructs: { shelf: { opens: [name()], slots: {
    label: { kind: "decl", args: [name("label"), data({ text: "string" })] },
    stock: { kind: "decl", args: [data("crate")], once: true },
  } } },
});

/** This module's URL, for a Program text's first line. */
export const HERE = import.meta.url;
