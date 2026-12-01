// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { exprlang } from "exprlang";

// The Program: the `run` lambda is yours to write. It takes the source text and returns
// { parsed, ok, value, line, column, message } (see task.md); this stub never parses anything.
export default () => {
  const lang = exprlang("sandbox")
    .run((src) => ({ parsed: false, ok: false, value: 0, line: 0, column: 0, message: "not written yet" }));
  return workbench("playground").part(lang)
    .wire(page.out.source, lang.in.source)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [lang.view.result] } },
    ] });
};
