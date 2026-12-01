// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { wordlay } from "wordlay";

// The Program: the `layout` lambda is yours to write. It takes the text, the advance table and the fallback advance and
// returns { total, words } (see task.md); this stub finds no words.
export default () => {
  const doc = wordlay("sandbox")
    .layout((text, advances, fallback) => ({ total: 0, words: [] }));
  return workbench("layout").part(doc)
    .wire(page.out.text, doc.in.text)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [doc.view.words] } },
    ] });
};
