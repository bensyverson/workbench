import { defineGrammar, name, data, program, ref, listOf } from "kit/define";
import { sheetDialect } from "./lang.dialect.js";

const TEXT_KEYS = ["face", "size", "weight"];

export const sheet = defineGrammar(sheetDialect, {
  root: "sheet",
  shapes: {
    // Every key is optional here so that the check below can say, in this language's words, what to write.
    box: {
      "margin?": data("number", { min: 0 }),                       // mm, on all four sides
      "text?": "string",
      "face?": ref("face"),
      "size?": data("number", { above: 0 }),                       // points
      "weight?": data("number", { min: 100, max: 900, whole: true }),
      "across?": listOf("box"),                                    // side by side, equal widths
      "down?": listOf("box"),                                      // one under another
    },
  },
  constructs: {
    sheet: {
      opens: [name()],
      slots: {
        face:  { kind: "decl", args: [program("face", { dialect: "face" })], required: true },
        paper: { kind: "decl", args: [data({ width: data("number", { above: 0 }), height: data("number", { above: 0 }) })], once: true, required: true },
        box:   { kind: "decl", args: [data("box")], once: true, required: true },
      },
      check(record, ctx) {
        const faces = record.face ?? {};
        for (const node of ctx.nodes("box")) {
          const box = node.value;
          const hasText = box.text !== undefined;
          const hasBoxes = box.across !== undefined || box.down !== undefined;
          const at = { at: node.at };

          if (hasText && hasBoxes) {
            ctx.error("T001", "This box holds both text and boxes.", {
              ...at, tip: "keep the text or the boxes; to have both, write { down: [{ text, face, size, weight }, …the other boxes] }" });
            continue;
          }
          if (box.across !== undefined && box.down !== undefined) {
            ctx.error("T002", "This box has both 'across' and 'down'.", {
              ...at, tip: "keep one; put the other in a box of its own inside it" });
            continue;
          }
          if (!hasText && !hasBoxes) {
            ctx.error("T003", "This box holds nothing.", {
              ...at, tip: "write text, face, size and weight, or across: [ … ], or down: [ … ]" });
            continue;
          }
          if (!hasText) {
            const stray = TEXT_KEYS.filter((k) => box[k] !== undefined);
            if (stray.length > 0)
              ctx.error("T004", `This box holds boxes, so it takes no ${stray.join(", ")}.`, {
                ...at, tip: "write face, size and weight on each box that has text" });
            continue;
          }
          const missing = TEXT_KEYS.filter((k) => box[k] === undefined);
          if (missing.length > 0) {
            ctx.error("T005", `This text box lacks ${missing.join(", ")}.`, {
              ...at, tip: "write { text: \"…\", face: <one of the sheet's faces>, size: <points>, weight: <100 to 900> }" });
            continue;
          }
          // A face the sheet does not name is already B003; ask ctx.programs only about held ones.
          if (!Object.keys(faces).includes(box.face)) continue;
          const weights = ctx.programs[box.face].out.weights.value;
          if (!weights.includes(box.weight)) {
            const has = weights.length > 0 ? `write weight: ${weights.join(" or ")}` : "it has no weights yet";
            ctx.error("T006", `Face '${box.face}' has no weight ${box.weight}.`, {
              ...at, tip: `${has}, or add .cut({ weight: ${box.weight}, slant: false }) to the face '${box.face}'` });
          }
        }
      },
    },
  },
});
