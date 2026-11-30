import { defineUI } from "kit/define";
import { shelf } from "./shelf.grammar.js";

// One render view with no frame: HTML columns. The Control's record is the input's own.
export const shelfUI = defineUI(shelf, {
  views: { list: { render: "./shelf-list.js", label: "Shelves" } },
  controls: { move: { kind: "record", label: "Move a book" } },
});
