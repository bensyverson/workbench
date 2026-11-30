import { defineGrammar, name, data, ref, program, listOf } from "kit/define";
import { sheetDialect } from "./sheet.dialect.js";

// sheet("<name>").width(<mm>).faces(<face Program>)....page({ <box> }): a box holds text, or across or down boxes (not both).
export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    box: {
      "margin?": data("number", { min: 0 }),
      "face?": ref("face"),
      "size?": data("number", { above: 0 }),
      "weight?": data("number", { min: 100, max: 900 }),
      "text?": "string",
      "across?": listOf("box"),
      "down?": listOf("box"),
    },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        width: { kind: "decl", args: [data("number", { above: 0 })], once: true, required: true },
        faces: { kind: "decl", args: [program("face", { dialect: "face" })] },
        page: { kind: "decl", args: [data("box")], once: true, required: true },
      },
      check(record, ctx) {
        for (const node of ctx.nodes("page")) {
          const b = node.value;
          const hasText = b.text !== undefined;
          const hasBoxes = b.across !== undefined || b.down !== undefined;
          if (hasText && hasBoxes) {
            ctx.error("G001", "a box holds text or boxes, not both", {
              at: node.at,
              tip: "move the text into a box of its own, inside this one, under across or down",
            });
          }
          if (hasText && (b.face === undefined || b.size === undefined || b.weight === undefined)) {
            ctx.error("G002", "text is set in a face, at a size in points and a weight: this box lacks one of them", {
              at: node.at,
              tip: "write face, size and weight with the text",
            });
          }
          if (hasText && b.face !== undefined && b.weight !== undefined && b.face in ctx.programs) {
            const have = ctx.programs[b.face].out.weights.value.split(" ").filter((w) => w !== "").map(Number);
            if (!have.includes(b.weight)) {
              ctx.error("G003", `face ${b.face} has no weight ${b.weight}; it has ${have.join(", ")}`, {
                at: node.at,
                tip: `write one of ${have.join(", ")}, or give the face a cut of weight ${b.weight}`,
              });
            }
          }
        }
      },
    },
  },
});
