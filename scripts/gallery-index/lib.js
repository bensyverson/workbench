// The gallery's index page: text in, text out. build.js does the reading and writing.

/**
 * One gallery entry: a Bench workbench published as its own artifact.
 * @typedef {{ name: string, title: string, about: string, path: string, artifact: string }} Entry
 */

/** @param {string} s */
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/**
 * The manifest's rules: a name is ASCII letters, digits and hyphens and unique (it names the entry's picture file),
 * and `artifact` is the https URL of the entry's published artifact.
 * @param {Entry[]} entries
 */
export function checkEntries(entries) {
  if (!Array.isArray(entries) || entries.length === 0) throw new Error("the gallery manifest is empty: no entry to show");
  const seen = new Set();
  for (const e of entries) {
    if (typeof e?.name !== "string" || !/^[A-Za-z0-9-]+$/.test(e.name)) throw new Error(`gallery name ${JSON.stringify(e?.name)}: only ASCII letters, digits and hyphens`);
    if (seen.has(e.name)) throw new Error(`gallery name "${e.name}" is listed twice`);
    seen.add(e.name);
    for (const key of /** @type {const} */ (["title", "about"])) if (typeof e[key] !== "string" || !e[key]) throw new Error(`gallery entry "${e.name}" has no ${key}`);
    if (typeof e.artifact !== "string" || !e.artifact) throw new Error(`gallery entry "${e.name}" has no artifact URL: publish it and put its URL in the manifest`);
    if (!e.artifact.startsWith("https://")) throw new Error(`gallery entry "${e.name}": the artifact URL must be https`);
  }
}

/**
 * The artifact host's search summary (its page rules: plain sentences under 600 characters): what the page is and
 * which workbenches it opens, by title.
 * @param {Entry[]} entries
 */
function searchSummary(entries) {
  const lead = "A gallery of Bench workbenches: small languages with an editor, pictures and controls in one page. Screenshot cards open ";
  let titles = entries.map((e) => e.title).join(", ");
  if (lead.length + titles.length + 1 > 590) titles = `${titles.slice(0, 590 - lead.length - 4)}...`;
  return `${lead}${titles}.`;
}

/**
 * The index page's body content (the publisher wraps it in its own document): a card per entry with its picture.
 * @param {string} title
 * @param {Entry[]} entries
 */
export function renderIndex(title, entries) {
  const cards = entries
    .map(
      (e) => `    <article>
      <a href="${esc(e.artifact)}" target="_blank" rel="noopener"><img src="shots/${esc(e.name)}.png" alt="${esc(e.title)}" loading="lazy"></a>
      <h2><a href="${esc(e.artifact)}" target="_blank" rel="noopener">${esc(e.title)}</a></h2>
      <p>${esc(e.about)}</p>
    </article>`,
    )
    .join("\n");
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)}</title>
<meta name="claude:search" content="${esc(searchSummary(entries))}">
<style>
  body { font: 16px/1.5 system-ui, sans-serif; margin: 0; padding: 2rem; background: #f6f6f3; color: #222; }
  h1 { margin: 0 0 .25rem; }
  .lede { margin: 0 0 1.5rem; color: #555; }
  main { display: grid; grid-template-columns: repeat(auto-fill, minmax(20rem, 1fr)); gap: 1.5rem; }
  article { background: #fff; border: 1px solid #ddd; border-radius: 8px; overflow: hidden; }
  article img { display: block; width: 100%; aspect-ratio: 16 / 10; object-fit: cover; object-position: top left; border-bottom: 1px solid #ddd; }
  article h2 { font-size: 1.1rem; margin: .75rem 1rem 0; }
  article p { margin: .25rem 1rem 1rem; color: #444; font-size: .95rem; }
  a { color: #1a4fc4; text-decoration: none; }
  a:hover { text-decoration: underline; }
</style>
</head>
<body>
<h1>${esc(title)}</h1>
<p class="lede">Each one is a Bench workbench: a small language, its editor, its pictures and its controls, in one page. Open one, change the text, and the pictures follow.</p>
<main>
${cards}
</main>
</body>
</html>
`;
}
