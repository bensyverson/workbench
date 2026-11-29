import { defineGrammar, data, handle, listOf, name, program, ref } from "kit/define";
import { sheetDialect } from "./lang.dialect.js";

// A box is a size, an optional margin in mm, and exactly one of:
//   text:  { face, points, words }   a held face, a size in points, the words
//   view:  a view of a held face     (its specimen, or its glyphs)
//   across / down: a list of boxes, laid across or down
// The shape allows every key; the page's check refuses mixing, empty boxes and empty lists.
export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    box: {
      size: { width: data("number", { above: 0 }), height: data("number", { above: 0 }) },
      "margin?": data("number", { min: 0 }),
      "text?": { face: ref("typeface"), points: data("number", { above: 0 }), words: "string" },
      "view?": handle("view", { of: "typeface" }),
      "across?": listOf("box"),
      "down?": listOf("box"),
    },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        face: { kind: "decl", args: [program("typeface")], required: true },
        page: {
          kind: "decl",
          args: [data("box")],
          once: true,
          required: true,
          check(call, ctx) {
            const boxes = (box, where) => {
              const has = (key) => box[key] !== undefined;
              const leaf = has("text") || has("view");
              const lists = has("across") || has("down");
              if (leaf && lists) {
                ctx.error("M002", `${where} holds both text and boxes. A box holds one or the other.`, {
                  arg: 0,
                  tip: "put the text in a box of its own inside this box, or move the boxes into a box of their own",
                });
              }
              if (has("across") && has("down")) {
                ctx.error("M002", `${where} lays boxes both across and down. A box lays its boxes one way.`, {
                  arg: 0,
                  tip: "keep either across or down, and nest the other inside a box",
                });
              }
              if (!leaf && !lists) {
                ctx.error("M003", `${where} holds nothing. Give it text, a view of a face, or boxes.`, {
                  arg: 0,
                  tip: "add text, a view, or across or down with at least one box",
                });
              }
              for (const key of ["across", "down"]) {
                if (has(key) && box[key].length === 0) {
                  ctx.error("M003", `${where}.${key} is an empty list. A box of boxes needs at least one box.`, {
                    arg: 0,
                    tip: "add a box to the list, or take the list out and give this box text",
                  });
                }
              }
              if (has("text")) {
                const [smallest, largest] = ctx.programs[box.text.face].record.sizes;
                if (box.text.points < smallest || box.text.points > largest) {
                  ctx.error("M001", `${where} sets ${box.text.points} pt, outside the sizes face '${box.text.face}' declares (${smallest} to ${largest} pt).`, {
                    arg: 0,
                    tip: `set the text at a size from ${smallest} to ${largest} pt`,
                  });
                }
              }
              for (const key of ["across", "down"]) {
                if (has(key)) box[key].forEach((child, i) => boxes(child, `${where}.${key}[${i}]`));
              }
            };
            boxes(call.args[0], "page");
          },
        },
      },
    },
  },
});
