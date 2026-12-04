// Issue Fh4vro: a long text in a dock tile grew the whole page. A utility class `.row` of the sheet wrapped, and a split in a
// row is classed `row`; a wrapping flex line is as tall as its content, so its cells grew past the split instead of
// scrolling inside it. A browser lays this out; here the cascade of `flex-wrap` is read from the sheet.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const CSS = readFileSync(new URL("../host.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "").replace(/@media[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, "");
const RULES = [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].flatMap(([, selectors, body], order) => {
  const wrap = /(?:^|;)\s*flex-wrap:\s*([\w-]+)/.exec(body)?.[1];
  return wrap ? selectors.split(",").map((s) => ({ selector: s.trim(), wrap, order })) : [];
});

/** `flex-wrap` of an element with these classes, from the rules whose selector is classes alone. @param {string[]} classes */
function wrapOf(classes) {
  const won = RULES.filter((r) => /^(\.[\w-]+)+$/.test(r.selector) && r.selector.slice(1).split(".").every((c) => classes.includes(c)))
    .sort((a, b) => b.selector.split(".").length - a.selector.split(".").length || b.order - a.order)[0];
  return won?.wrap ?? "nowrap";
}

test("a split of the dock in a row does not wrap, so its tiles are its height and a long text scrolls inside one", () => {
  assert.equal(wrapOf(["dock-split", "row"]), "nowrap");
});

test("a split of a workbench's layout in a row does not wrap, so a cell scrolls what does not fit it", () => {
  assert.equal(wrapOf(["view-split", "row"]), "nowrap");
});

test("the rows that are meant to wrap still do: the header bar, a tab bar and the controls", () => {
  for (const name of ["bar", "view-tabbar", "controls"]) assert.equal(wrapOf([name]), "wrap", name);
});

test("no rule styles every element classed `row`: a split in a row, and a package's own element, take nothing from the sheet by that name", () => {
  assert.doesNotMatch(CSS, /(^|[{},])\s*\.row\s*[,{]/);
});

/** The declarations of the rules with exactly this selector. @param {string} selector */
const of = (selector) => [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, s]) => s.split(",").some((x) => x.trim() === selector)).map(([, , body]) => body).join(";");

test("the Program's textarea covers its whole text however far the box scrolls: the row is the text's, the box's at least", () => {
  // a textarea of height 100% is the box's height, not its row's (headless WebKit), so a long text scrolled to blank
  assert.doesNotMatch(of(".editor-text"), /(^|;)\s*height:\s*100%/);
  assert.match(of(".editor-text"), /align-self:\s*stretch/);
  assert.match(of(".editor"), /grid-template-rows:\s*minmax\(max-content, 1fr\)/);
});
