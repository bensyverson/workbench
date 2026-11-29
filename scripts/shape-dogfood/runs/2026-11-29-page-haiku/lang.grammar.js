import { defineGrammar, name, data, ref, oneOf, listOf, enumOf } from "kit/define";
import { screenLayout } from "./lang.dialect.js";

export const page = defineGrammar(screenLayout, {
  root: "screen",
  shapes: {
    // a panel placed where it is written: show("editor")
    show: data({ panel: ref("panel") }, { call: ["panel"] }),
    // arrangements: row(sized(1, …), sized(2, …)), and so on
    row: data({ row: listOf("sized") }, { call: ["...row"] }),
    column: data({ column: listOf("sized") }, { call: ["...column"] }),
    tabs: data({ tabs: listOf("sized") }, { call: ["...tabs"] }),
    // what can sit in a place: a panel, or an arrangement of places
    place: oneOf("show", "row", "column", "tabs"),
    // every thing in an arrangement has a share above zero: sized(2, show("editor"))
    sized: data({ share: data("number", { above: 0 }), what: "place" }, { call: ["share", "what"] }),
  },
  constructs: {
    screen: {
      opens: [name()],
      slots: {
        panel: {
          kind: "decl",
          args: [name("panel"), data({ kind: enumOf(["editor", "picture", "problems", "log", "dial"]), title: "string" })],
        },
        layout: { kind: "decl", args: [data("place")], once: true, required: true },
      },
      check(record, ctx) {
        const declared = Object.keys(record.panel ?? {});
        const count = new Map();
        const walk = (place, where) => {
          if ("panel" in place) {
            count.set(place.panel, (count.get(place.panel) ?? 0) + 1);
            return;
          }
          for (const kind of ["row", "column", "tabs"]) {
            if (!(kind in place)) continue;
            if (place[kind].length === 0) {
              ctx.error("A001", `${where}${kind}() holds nothing`, {
                at: { slot: "layout", index: 0 },
                tip: "give it at least one sized(<share>, <place>), or take it out",
              });
            }
            place[kind].forEach((s, i) => walk(s.what, `${where}${kind}[${i}] > `));
          }
        };
        if (record.layout) walk(record.layout, "layout > ");
        for (const n of declared) {
          const times = count.get(n) ?? 0;
          if (times === 0) {
            ctx.error("A002", `panel "${n}" is placed nowhere`, {
              at: { slot: "panel", name: n },
              tip: `put show("${n}") in the layout, inside a sized(<share>, …)`,
            });
          } else if (times > 1) {
            ctx.error("A003", `panel "${n}" is placed ${times} times`, {
              at: { slot: "panel", name: n },
              tip: `keep one show("${n}") and take the others out`,
            });
          }
        }
      },
    },
  },
});

export const { show, row, column, tabs, sized } = page.shapes;
