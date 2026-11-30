import { defineUI, split } from "kit/define";
import { dots } from "./dots.grammar.js";

// Two web views of one part: the field (an SVG in the field's frame, with a handle per Grip) and a table. What either
// shows that is worth testing is a read; the elements only map the snapshot to the page and gestures to events.
export const dotsUI = defineUI(dots, {
  views: {
    field: {
      element: "dots-field", module: "./dots-field.js", label: "Field", frame: "u",
      // its dots are dragged and none is a marked element: stacked under another view, it takes every hit it is given
      hits: "all",
      reads: { count: (s) => s.dots.length, widest: (s) => { let w = 0; for (let i = 0; i < s.dots.length; i++) { const d = s.dots[i]; if (d != null) w = Math.max(w, d.r); } return w; } },
    },
    table: {
      element: "dots-table", module: "./dots-table.js", label: "Table",
      reads: { rows: (s) => s.dots, total: (s) => ({ dots: s.dots.length, poked: s.poked }) },
    },
  },
  layout: split("row", [2, 1], "field", "table"),
  controls: { poke: { kind: "number", min: 0, max: 10, value: 0, label: "Poke" } },
  grips: { move: { each: "dots", kind: "translate", at: (d) => [d.x, d.y], to: (d) => d.at, label: "position" } },
});
