import { elements, textOf } from "../../markup.js";

/** @type {import("../../types.js").LegConfig} */
export default {
  // The leg left only its page: the source is what check.sh recovered from it.
  program: "../logs-haiku.run/recovered/analyzer.bench",
  page: "page.html",
  script: (file, query) => [`pick input=source path=${file}`, ...(query ? [`control name=typed value=${JSON.stringify(query)}`] : []), "print pane=page"],
  type: async (b, type, query) => {
    if (query) await type(b, "input[placeholder^='words']", query);
  },
  read: `[...document.querySelectorAll(".wb-view-pane .wb-view")].find((e) => e.getBoundingClientRect().width > 0).innerHTML`,
  canonical(html) {
    const paragraphs = elements(html, "p").map((p) => textOf(p));
    const items = elements(html, "li").map((li) => textOf(li));
    const rows = [...html.matchAll(/<div[^>]*>([^<]*)<\/div>/g)].map((m) => textOf(m[1]));
    return [paragraphs[0], paragraphs[2], ...items, ...rows].filter((line) => line !== "").join("\n");
  },
};
