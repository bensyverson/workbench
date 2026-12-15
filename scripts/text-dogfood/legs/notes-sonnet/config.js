import { elements, textOf } from "../../markup.js";

/** @type {import("../../types.js").LegConfig} */
export default {
  program: "src/notes.bench",
  page: "page.html",
  // `print pane=notes` answers with the Program's text hook, which C prints too; the page's view is read into it.
  fromText: true,
  script: (file, query) => [`pick input=source path=${file}`, ...(query ? [`control name=query value=${JSON.stringify(query)}`] : []), "wait for=10", "print pane=notes"],
  type: async (b, type, query) => {
    if (query) await type(b, ".wb-view-pane .wb-view input", query);
  },
  read: `[...document.querySelectorAll(".wb-view-pane .wb-view")].find((e) => e.getBoundingClientRect().width > 0).innerHTML`,
  canonical(html) {
    const status = textOf(elements(html, "p")[1] ?? "");
    const rows = elements(html, "tr").map((tr) => {
      const [line, body] = elements(tr, "td");
      const parts = [...body.matchAll(/<span([^>]*)>([\s\S]*?)<\/span>/g)].map(([, attrs, inner]) => (attrs.includes("background") ? `[${textOf(inner)}]` : textOf(inner)));
      return `${textOf(line)}: ${parts.join("")}`;
    });
    return [status, ...rows].join("\n");
  },
};
