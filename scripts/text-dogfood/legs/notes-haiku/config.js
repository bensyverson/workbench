import { elements, textOf } from "../../markup.js";

/** @type {import("../../types.js").LegConfig} */
export default {
  program: "src/notes.bench",
  page: "page.html",
  script: (file, query) => [`pick input=notesFile path=${file}`, `control name=typed value=${JSON.stringify(query)}`, "wait for=20", "print pane=finder"],
  type: (b, type, query) => type(b, "input[placeholder='Type a word']", query),
  read: `[...document.querySelectorAll(".wb-view-pane .wb-view")].find((e) => e.getBoundingClientRect().width > 0).innerHTML`,
  canonical(html) {
    const said = textOf(elements(html, "p")[0] ?? "");
    const counts = said.match(/^(\d+) match(?:es)? in (\d+) notes? \(of (\d+)\)\.$/);
    const notes = elements(html, "li").map((li) => textOf(elements(li, "div")[0]));
    const head = counts ? `${counts[1]} ${counts[2]} ${counts[3]}` : /^No note in | is empty: /.test(said) ? "no matches" : said;
    return [head, ...notes].join("\n");
  },
};
