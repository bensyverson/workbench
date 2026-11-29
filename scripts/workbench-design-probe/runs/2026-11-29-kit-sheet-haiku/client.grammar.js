import { defineGrammar, name, data, ref, listOf } from "kit/define";
import { sheetDialect } from "./client.dialect.js";

export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",

  // A box holds boxes laid across or down, or one story, or one rule, or nothing (a spacer).
  // The keys are all optional so that a box holding two kinds can be refused by a check
  // with a message of our own, rather than by a generic "fits none of its forms".
  shapes: {
    box: {
      "share?": data("number", { above: 0 }),
      "margin?": data("number", { min: 0 }),
      "across?": listOf("box"),
      "down?": listOf("box"),
      "story?": ref("story", { use: "once" }),
      "rule?": data("number", { above: 0 }),
    },
  },

  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        size: {
          kind: "decl",
          args: [data({ width: data("number", { above: 0 }), height: data("number", { above: 0 }) })],
          once: true,
          required: true,
        },
        style: {
          kind: "decl",
          args: [name("style"), data({ family: "string", size: data("number", { above: 0 }), weight: "string" })],
        },
        story: {
          kind: "decl",
          args: [name("story"), data({ style: ref("style"), text: "string" })],
        },
        page: {
          kind: "decl",
          args: [data("box")],
          once: true,
          required: true,
        },
      },
      check(record, ctx) {
        for (const node of ctx.nodes("page")) {
          const v = node.value;
          const holds = ["across", "down", "story", "rule"].filter((k) => v[k] !== undefined);
          if (holds.length > 1) {
            ctx.error("X001", `a box holds ${holds.join(" and ")} together; a box holds boxes, or one story, or one rule, or nothing`, {
              at: node.at,
              tip: "move each story or rule into a box of its own inside this one",
            });
          }
          if ((v.across !== undefined && v.across.length === 0) || (v.down !== undefined && v.down.length === 0)) {
            ctx.error("X002", "a row or column holds nothing", {
              at: node.at,
              tip: "write a box in it, or leave the key out for a spacer",
            });
          }
          if (node.parent !== null && v.share === undefined) {
            ctx.error("X003", "a box inside another box has no share of its parent's room", {
              at: node.at,
              tip: "add share: 1 (or any number above zero) to this box",
            });
          }
        }
      },
    },
  },
});
