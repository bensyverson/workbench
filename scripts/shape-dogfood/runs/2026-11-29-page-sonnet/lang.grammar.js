import { defineGrammar, name, ref, data, enumOf, listOf, oneOf } from "kit/define";
import { screenDialect } from "./lang.dialect.js";

const KINDS = ["editor", "picture", "problems", "log", "dial"];
const ARRANGEMENTS = ["row", "column", "tabs"];
const share = data("number", { above: 0 });   // left out, it is 1

export const screen = defineGrammar(screenDialect, {
  root: "screen",
  shapes: {
    cell: oneOf("leaf", "row", "column", "tabs"),
    leaf: { panel: ref("panel"), "share?": share },
    row: { row: listOf("cell"), "share?": share },         // side by side, left to right
    column: { column: listOf("cell"), "share?": share },   // one above another, top to bottom
    tabs: { tabs: listOf("cell"), "share?": share },       // one place, one shown at a time
  },
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        panel: { kind: "decl", args: [name("panel"), data({ kind: enumOf(KINDS), title: "string" })] },
        layout: { kind: "decl", args: [data("cell")], once: true, required: true },
      },
      check(record, ctx) {
        // Runs even when a value failed its shape, so every step is guarded.
        const declared = Object.keys(record.panel ?? {});
        const placed = new Map();   // panel name -> where it was first placed
        let sound = true;           // false: "placed nowhere" would be a guess
        const at = { slot: "layout" };

        const walk = (node, path, parent) => {
          if (node === null || typeof node !== "object") { sound = false; return; }
          if (node.share !== undefined && (parent === null || parent === "tabs")) {
            ctx.error("R004",
              parent === null
                ? `${path} is the whole screen, so it takes no share: remove its share.`
                : `${path} is one of several tabs, which each fill the whole place, so it takes no share: remove it, or put the share on the tabs.`,
              { at });
          }
          if (typeof node.panel === "string") {
            if (!declared.includes(node.panel)) { sound = false; return; }   // B003 says it
            if (placed.has(node.panel)) {
              ctx.error("R001",
                `Panel '${node.panel}' is placed twice, at ${placed.get(node.panel)} and at ${path}.`,
                { at, tip: `keep one { panel: "${node.panel}" } and remove the other` });
            } else {
              placed.set(node.panel, path);
            }
            return;
          }
          const kind = ARRANGEMENTS.find((k) => Array.isArray(node[k]));
          if (kind === undefined) { sound = false; return; }
          if (node[kind].length === 0) {
            ctx.error("R002",
              `The ${kind} at ${path} holds nothing.`,
              { at, tip: `write at least one thing in it, as { ${kind}: [{ panel: "<name>" }] }, or remove the ${kind}` });
          }
          node[kind].forEach((child, i) => walk(child, `${path}.${kind}[${i}]`, kind));
        };

        if (record.layout === undefined) return;   // B005 or B004 says it
        walk(record.layout, "layout", null);

        if (!sound) return;
        for (const n of declared) {
          if (!placed.has(n)) {
            ctx.error("R003",
              `Panel '${n}' is declared and placed nowhere: add it to a row, column or tabs in .layout, or remove its .panel.`,
              { at: { slot: "panel", name: n }, fix: `{ panel: "${n}" }` });
          }
        }
      },
    },
  },
});
