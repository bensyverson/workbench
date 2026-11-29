import { defineGrammar, name, ref, data, enumOf, listOf } from "kit/define";
import { sheetDialect } from "./client.dialect.js";

const HOLDS = ["story", "across", "down", "rule", "spacer"];
const WEIGHTS = ["light", "regular", "medium", "semibold", "bold", "black"];
const WRITE_ONE = 'story: "<story name>", across: [<boxes>], down: [<boxes>], rule: <thickness in mm> or spacer: true';

// The checks a shape cannot say: a box holds exactly one thing, and a row or column holds something.
function checkBoxes(call, ctx) {
  for (const node of ctx.nodes()) {
    const box = node.value;
    const top = node.shape === "page";
    const held = HOLDS.filter((k) => box[k] !== undefined);
    if (held.length === 0) {
      ctx.error("T001", top ? "the sheet's top box holds no boxes." : "this box holds nothing.", {
        at: node.at,
        tip: top ? "add across: [<boxes>] or down: [<boxes>]" : `add one of ${WRITE_ONE}`,
      });
    } else if (held.length > 1) {
      const mixed = held.includes("story") && (held.includes("across") || held.includes("down"));
      ctx.error("T002", mixed ? "this box holds both a story and boxes." : `this box holds ${held.join(" and ")}, and a box holds one of them.`, {
        at: node.at,
        tip: mixed
          ? 'move the story into a box of its own among the others, as { share: 1, story: "<story name>" }'
          : `keep one of ${held.join(", ")} and give each other one a box of its own inside an across or a down`,
      });
    }
    for (const way of ["across", "down"]) {
      if (box[way] !== undefined && box[way].length === 0) {
        ctx.error("T003", `this ${way} holds nothing.`, {
          at: node.at,
          tip: top ? "put at least one box in it, as { share: 1, spacer: true }" : "put at least one box in it, or write spacer: true in its place",
        });
      }
    }
    if (box.spacer === false) {
      ctx.error("T004", "spacer: false says nothing.", { at: node.at, tip: "write spacer: true, or remove the key and say what the box holds" });
    }
  }
}

export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    page: {
      "margin?": data("number", { min: 0 }),
      "across?": listOf("box"),
      "down?": listOf("box"),
    },
    box: {
      share: data("number", { above: 0 }),
      "margin?": data("number", { min: 0 }),
      "story?": ref("story", { use: "once" }),
      "across?": listOf("box"),
      "down?": listOf("box"),
      "rule?": data("number", { above: 0 }),
      "spacer?": "boolean",
    },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        size: { kind: "decl", args: [data({ width: data("number", { above: 0 }), height: data("number", { above: 0 }) })], once: true, required: true },
        style: {
          kind: "decl",
          args: [name("style"), data({ family: "string", size: data("number", { above: 0 }), weight: enumOf(WEIGHTS) })],
          check(call, ctx) {
            if (call.args[1].family.trim() === "")
              ctx.error("T005", "this style's family is empty.", { arg: 1, tip: 'name a typeface family, as family: "Garamond"' });
          },
        },
        story: {
          kind: "decl",
          args: [name("story"), ref("style"), data("string")],
          check(call, ctx) {
            if (call.args[2].trim() === "")
              ctx.error("T006", "this story has no text.", { arg: 2, tip: "write its text, or remove the story and put spacer: true in its box" });
          },
        },
        fill: { kind: "decl", args: [data("page")], once: true, required: true, check: checkBoxes },
      },
      check(record, ctx) {
        const m = record.fill?.margin;
        const s = record.size;
        if (typeof m === "number" && s && 2 * m >= Math.min(s.width, s.height))
          ctx.error("T007", `a margin of ${m} mm leaves no room on a ${s.width} by ${s.height} mm sheet.`, {
            at: { slot: "fill" },
            tip: `write a margin below ${Math.min(s.width, s.height) / 2}`,
          });
      },
    },
  },
});
