// The custom element rules (U008): what a tag may look like, and whether a module's code defines it.

import { blank } from "../../parse/module.js";

/**
 * A custom element tag under the package prefix: lowercase, with a hyphen, a non-empty name after `<package>-`
 * (ui-draft.md, "Custom elements"). HTML's valid-custom-element-name also allows `.` and `_` after the first
 * letter, and the draft does not narrow that, so neither does this. Non-ASCII name characters are not allowed.
 * @param {unknown} tag @param {string} prefix  the package name, lowercased, with its hyphen
 * @returns {tag is string}
 */
export function tagOk(tag, prefix) {
  return typeof tag === "string" && tag.startsWith(prefix) && tag.length > prefix.length && /^[a-z][-._0-9a-z]*$/.test(tag);
}

/**
 * How a package shows a picture, as a refusal's tip writes it: each declaration that once put a picture in the
 * Dialect or on the stage is refused with it, since frozen records still show those declarations.
 */
export const VIEW_TIP = 'views: { <view>: { render: "./<file>.js" } }';

/**
 * The kit's one shell element, which a view that declares `render` is mounted in (kit/view). A package's own tags
 * start with its name and a hyphen (U008), so no package's tag is this unless the package is named `wb`.
 */
export const SHELL_TAG = "wb-view";

/** How a framed view takes its cell of the layout: fitted whole (the default), or its width, scrolling what is taller. */
export const VIEW_FITS = Object.freeze(["cell", "width"]);

/** What a view takes of the pointer in a stack of views: its marked elements (the default), its whole box, or nothing. */
export const VIEW_HITS = Object.freeze(["marked", "all", "none"]);

/**
 * Whether `text` is a module that exports the function `name` (a view's `render`, a panel's `layout`): `export
 * function <name>`, `export const <name>` (or let, var, async function), or the name in an `export { … }` list. A
 * lexical read, as `definesTag` is: a comment or a string that holds the words does not count, and a re-export from
 * another file (`export * from`) is not found.
 * @param {string} text @param {"render" | "layout"} name
 */
export function exportsFunction(text, name) {
  const code = blank(text);
  if (new RegExp(`(?<![\\w$.])export\\s+(?:async\\s+)?(?:function\\s*\\*?|const|let|var)\\s+${name}(?![\\w$])`).test(code)) return true;
  const listed = new RegExp(`^\\s*(?:[\\w$]+\\s+as\\s+)?${name}\\s*$`);
  for (const m of code.matchAll(/(?<![\w$.])export\s*\{([^}]*)\}/g)) {
    if (m[1].split(",").some((part) => listed.test(part))) return true;
  }
  return false;
}

/** A string literal's opening quote, as `blank` leaves it in code. */
const QUOTES = "\"'`";

/** The text of a string literal starting at `at` in `text` (a quote of `"`, `'` or `` ` ``; no escapes), or null. @param {string} text @param {number} at */
function literalAt(text, at) {
  const q = text[at];
  if (q !== '"' && q !== "'" && q !== "`") return null;
  const end = text.indexOf(q, at + 1);
  return end < 0 ? null : text.slice(at + 1, end);
}

/**
 * Whether `text` is code that calls `customElements.define(<tag>, …)`: a comment or a string that merely holds the
 * call does not count, and the name may be a top-level `const` bound to the tag string. This is a lexical read
 * (kit/parse's `blank` hides comments, strings and regexes), not an evaluation: an element defined through a
 * computed name, a loop or a helper function is not found, and the tag is then reported as not defined.
 * @param {string} text @param {string} tag
 */
export function definesTag(text, tag) {
  const code = blank(text);
  /** The brace depth of each offset is counted lazily, only for the consts a call names. */
  const depthAt = (/** @type {number} */ pos) => {
    let d = 0;
    for (let i = 0; i < pos; i++) if (code[i] === "{" || code[i] === "(" || code[i] === "[") d++; else if (code[i] === "}" || code[i] === ")" || code[i] === "]") d--;
    return d;
  };
  for (const m of code.matchAll(/(?<![\w$])customElements\s*\.\s*define\s*\(\s*/g)) {
    const arg = m.index + m[0].length;
    if (literalAt(text, arg) === tag && QUOTES.includes(code[arg])) return true;
    const id = /^[A-Za-z_$][\w$]*/.exec(code.slice(arg));
    if (!id || !/^\s*,/.test(code.slice(arg + id[0].length))) continue;
    const decl = new RegExp(`(?<![\\w$.])const\\s+${id[0].replace(/\$/g, "\\$")}\\s*=\\s*`, "g");
    for (const d of code.matchAll(decl)) {
      const at = d.index + d[0].length;
      if (depthAt(d.index) === 0 && literalAt(text, at) === tag && QUOTES.includes(code[at])) return true;
    }
  }
  return false;
}
