// Reads a view's markup (the same text from `wb run`'s `print` and the page's DOM) into lines, matches bracketed.

/**
 * `wb run`'s printed rows joined back into one markup string. A row is two spaces a level of nesting and then a tag or a
 * text node, so only that indent is removed: a text node keeps the spaces it starts and ends with.
 * @param {string[]} rows
 */
export function joinRows(rows) {
  let depth = 0;
  return rows
    .map((row) => {
      if (/^\s*<\//.test(row)) depth--;
      const out = row.slice(2 * depth);
      const opens = /^<([a-z][a-z0-9-]*)(\s[^>]*)?>$/.exec(out);
      if (opens) depth++;
      return out;
    })
    .join("");
}

/** @param {string} html */
export function unescapeHtml(html) {
  return html.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&quot;", '"').replaceAll("&#39;", "'").replaceAll("&amp;", "&");
}

/**
 * The inner text of an element, the tags named in `marks` drawn as brackets and every other tag dropped.
 * @param {string} inner
 */
export function textOf(inner, marks = ["b", "mark"]) {
  let out = inner;
  for (const tag of marks) {
    out = out.replace(new RegExp(`<${tag}(\\s[^>]*)?>`, "g"), "[").replaceAll(`</${tag}>`, "]");
  }
  return unescapeHtml(out.replace(/<[^>]*>/g, ""));
}

/**
 * Every `<tag ...>inner</tag>` of `html`, the inner markup only (the tag does not nest in itself).
 * @param {string} html
 * @param {string} tag
 */
export function elements(html, tag) {
  return [...html.matchAll(new RegExp(`<${tag}(?:\\s[^>]*)?>([\\s\\S]*?)</${tag}>`, "g"))].map((m) => m[1]);
}
