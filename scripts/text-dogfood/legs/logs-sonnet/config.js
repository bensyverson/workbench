import { elements, textOf } from "../../markup.js";

// A query is "w:<words>", "p:<pattern, ignoring capitals>" or "P:<pattern>".
const parts = (/** @type {string} */ query) => ({ mode: query[0] === "w" ? "words" : "pattern", nocase: query[0] === "p", q: query.slice(2) });

const press = (/** @type {import("../../types.js").Browser} */ b, /** @type {string} */ label) =>
  b.ev(`[...document.querySelectorAll(".wb-view-pane .wb-view button")].find((e) => e.getBoundingClientRect().width > 0 && e.textContent.endsWith(${JSON.stringify(label)})).click()`);

/** @type {import("../../types.js").LegConfig} */
export default {
  program: "src/program.bench",
  page: "page.html",
  script: (file, query) => {
    const { mode, nocase, q } = parts(query);
    return [
      `pick input=source path=${file}`,
      "wait for=2",
      ...(mode === "pattern" ? ["control name=mode value=.pattern"] : []),
      ...(nocase ? ["control name=nocase value=true"] : []),
      ...(q ? [`control name=query value=${JSON.stringify(q)}`] : []),
      "wait for=10",
      "print pane=analyzer",
    ];
  },
  type: async (b, type, query) => {
    const { mode, nocase, q } = parts(query);
    if (mode === "pattern") await press(b, "Pattern");
    await b.sleep(200);
    if (nocase) await press(b, "Capitals matter");
    if (q) await type(b, ".wb-view-pane .wb-view input", q);
  },
  read: `[...document.querySelectorAll(".wb-view-pane .wb-view")].find((e) => e.getBoundingClientRect().width > 0).innerHTML`,
  canonical(html) {
    const heading = textOf(elements(html, "h2")[0] ?? "");
    const paragraphs = elements(html, "p").map((p) => textOf(p));
    const cells = elements(html, "td").map((td) => textOf(td));
    const spans = elements(html, "span").map((span) => textOf(span));
    return [heading, ...paragraphs, ...cells, ...spans].filter((line) => line !== "").join("\n");
  },
};
